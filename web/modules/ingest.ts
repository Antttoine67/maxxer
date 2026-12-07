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

    const { rows: recent } = await tx.query(
      "SELECT count(*)::int AS n FROM reports WHERE machine_id = $1 AND received_at > now() - interval '1 hour'",
      [machine.id],
    );
    if (recent[0].n >= MAX_PER_HOUR) {
      return Response.json(
        { error: { code: "rate_limited", message: "trop d'envois" } },
        { status: 429, headers: { "Retry-After": "3600" } },
      );
    }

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
  return !Number.isNaN(date.getTime()) && date.toISOString().startsWith(day);
}

/** Chaque compteur d'une machine-jour vaut le maximum reçu. */
async function store(tx: Query, machine: number, releve: any): Promise<void> {
  const key = [machine, releve.day, releve.tool];
  await tx.query(
    `INSERT INTO machine_days AS m VALUES ($1, $2, $3, $4, $5, $6)
     ON CONFLICT (machine_id, day, tool) DO UPDATE SET
       human_messages = greatest(m.human_messages, excluded.human_messages),
       assistant_messages = greatest(m.assistant_messages, excluded.assistant_messages),
       subagent_messages = greatest(m.subagent_messages, excluded.subagent_messages)`,
    [...key, releve.human_messages, releve.assistant_messages, releve.subagent_messages],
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
