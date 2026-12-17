// Réception des envois v1 : jeton, schéma, chaîne, puis machine-jours (AD-4).
import { Ajv2020 } from "ajv/dist/2020.js";
import schema from "../../contracts/releve.v1.schema.json" with { type: "json" };
import type { Db, Query } from "./db.ts";
import { apiError, readBody } from "./http.ts";
import { sha256 } from "./players.ts";

const validate = new Ajv2020({ strict: false }).compile(schema);
const MAX_PER_HOUR = 60;
const COUNTERS = [
  "input_tokens",
  "output_tokens",
  "cache_read_tokens",
  "cache_write_tokens",
  "reasoning_tokens",
  "assistant_messages",
] as const;

export async function receiveReport(db: Db, request: Request): Promise<Response> {
  const token = request.headers.get("authorization")?.match(/^Bearer (\S+)$/)?.[1];
  const revoked = () => apiError(401, "token_revoked", "jeton inconnu ou révoqué");
  if (!token) return revoked();
  const { rows: known } = await db.query(
    "SELECT id FROM machines WHERE token_hash = $1 AND NOT revoked",
    [sha256(token)],
  );
  if (!known.length) return revoked();

  // Avant de lire le corps : un jeton trop bavard ne coûte presque rien.
  const { rows: recent } = await db.query(
    "SELECT count(*)::int AS n FROM reports WHERE machine_id = $1 AND received_at > now() - interval '1 hour'",
    [known[0].id],
  );
  if (recent[0].n >= MAX_PER_HOUR) {
    return Response.json(
      { error: { code: "rate_limited", message: "trop d'envois" } },
      { status: 429, headers: { "Retry-After": "3600" } },
    );
  }

  const body = await readBody(request);
  if (!body) return apiError(413, "too_large", "envoi de plus de 1 Mio");
  const text = body.toString("utf8");
  let envoi: any;
  try {
    envoi = JSON.parse(text);
  } catch {
    return apiError(400, "schema_invalid", "JSON illisible");
  }
  if (!(validate(envoi) as boolean) || !Number.isSafeInteger(envoi.seq) || !envoi.releves.every(realDay)) {
    return apiError(400, "schema_invalid", "envoi non conforme au contrat v1");
  }
  const hash = sha256(body);

  return db.transaction(async (tx) => {
    // Verrou sur la machine : deux envois simultanés ne cassent pas la chaîne.
    const { rows } = await tx.query(
      "SELECT id, next_seq, last_hash FROM machines WHERE id = $1 FOR UPDATE",
      [known[0].id],
    );
    const machine = rows[0];
    const expected = Number(machine.next_seq);
    const conflict = (code: string) =>
      apiError(409, code, "la chaîne des envois ne suit pas", { expected_seq: expected });
    const accepted = () => Response.json({ accepted_seq: envoi.seq });

    if (envoi.seq < expected) {
      const { rows: same } = await tx.query(
        "SELECT 1 FROM reports WHERE machine_id = $1 AND seq = $2 AND hash = $3",
        [machine.id, envoi.seq, hash],
      );
      return same.length ? accepted() : conflict("chain_mismatch");
    }
    if (envoi.seq > expected) return conflict("seq_gap");
    if (envoi.prev_hash !== machine.last_hash) return conflict("chain_mismatch");

    await tx.query("INSERT INTO reports (machine_id, seq, hash, body) VALUES ($1, $2, $3, $4)", [
      machine.id,
      envoi.seq,
      hash,
      text,
    ]);
    for (const releve of envoi.releves) await store(tx, machine.id, releve);
    await tx.query("UPDATE machines SET next_seq = $2, last_hash = $3 WHERE id = $1", [
      machine.id,
      expected + 1,
      hash,
    ]);
    return accepted();
  });
}

/** Le motif du schéma admet le 31 février ; PostgreSQL non. */
function realDay({ day }: { day: string }): boolean {
  const date = new Date(`${day}T00:00:00Z`);
  return day >= "2000" && !Number.isNaN(date.getTime()) && date.toISOString().startsWith(day);
}

/** Chaque compteur d'une machine-jour vaut le maximum reçu ; une baisse est signalée. */
async function store(tx: Query, machine: number, releve: any): Promise<void> {
  const key = [machine, releve.day, releve.tool];
  await flagFall(tx, key, releve);
  const gaps = Object.values(releve.human_gaps as Record<string, number>);
  const values = {
    human_messages: releve.human_messages,
    assistant_messages: releve.assistant_messages,
    subagent_messages: releve.subagent_messages,
    active_hours: releve.hours.filter((h: any) => h.human_messages + h.assistant_messages > 0).length,
    quick_gaps: releve.human_gaps.lt_10s,
    total_gaps: gaps.reduce((a, b) => a + b, 0),
  };
  const columns = Object.keys(values);
  await tx.query(
    `INSERT INTO machine_days AS m (machine_id, day, tool, ${columns.join(", ")})
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
     ON CONFLICT (machine_id, day, tool) DO UPDATE SET
       ${columns.map((c) => `${c} = greatest(m.${c}, excluded.${c})`).join(", ")}`,
    [...key, ...Object.values(values)],
  );
  const keep = COUNTERS.map((c) => `${c} = greatest(m.${c}, excluded.${c})`).join(", ");
  for (const model of releve.models) {
    await tx.query(
      `INSERT INTO machine_day_models AS m (machine_id, day, tool, model, ${COUNTERS.join(", ")})
       VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
       ON CONFLICT (machine_id, day, tool, model) DO UPDATE SET ${keep}`,
      [...key, model.model, ...COUNTERS.map((c) => model[c])],
    );
  }
  await tx.query(
    `INSERT INTO fingerprints (fingerprint, machine_id)
     SELECT f, $2 FROM unnest($1::text[]) AS f ON CONFLICT DO NOTHING`,
    [releve.fingerprints.new, machine],
  );
}

async function flagFall(tx: Query, key: unknown[], releve: any): Promise<void> {
  const where = "WHERE machine_id = $1 AND day = $2 AND tool = $3";
  const lower = (columns: readonly string[], old: any, now: any) => columns.some((c) => now[c] < Number(old[c]));
  const { rows: totals } = await tx.query(`SELECT * FROM machine_days ${where}`, key);
  const { rows: models } = await tx.query(`SELECT * FROM machine_day_models ${where}`, key);
  const fell =
    totals.some((old) => lower(["human_messages", "assistant_messages", "subagent_messages"], old, releve)) ||
    models.some((old) => {
      const now = releve.models.find((m: any) => m.model === old.model);
      return !now || lower(COUNTERS, old, now);
    });
  if (!fell) return;
  // Un jour d'avant l'inscription n'est pas classé : il ne lève rien (INV-5).
  await tx.query(
    `INSERT INTO signals (player_id, type, day, strong)
     SELECT m.player_id, 'falling_totals', $2, false FROM machines m JOIN players p ON p.id = m.player_id
     WHERE m.id = $1 AND $2::date >= (p.created_at AT TIME ZONE 'UTC')::date
     ON CONFLICT DO NOTHING`,
    [key[0], releve.day],
  );
}
