// Les routes, sur un PostgreSQL embarqué en mémoire.
import assert from "node:assert/strict";
import { test } from "node:test";
import { openDb } from "../modules/db.ts";
import { receiveReport } from "../modules/ingest.ts";
import { division, leaderboard } from "../modules/boards.ts";
import { approve, deviceCode, deviceToken, sha256 } from "../modules/players.ts";

process.env.MAXXER_ADMIN_SECRET = "secret-de-test-0123456789";
const db = await openDb("");

const post = (body: string, headers: Record<string, string> = {}) =>
  new Request("http://localhost/x", { method: "POST", body, headers });
const approval = (user_code: string, secret: string) =>
  post(new URLSearchParams({ user_code, secret, pseudo: "kevin" }).toString());

async function login(): Promise<string> {
  const demand = { installation_id: "00000000-0000-4000-8000-000000000000", os_fingerprint: "a".repeat(64) };
  const code = await (await deviceCode(db, post(JSON.stringify(demand)))).json();
  const ask = () => deviceToken(db, post(JSON.stringify({ device_code: code.device_code })));
  assert.equal((await (await ask()).json()).error, "authorization_pending");
  assert.equal((await approve(db, approval(code.user_code, "mauvais"))).status, 403);
  assert.equal((await approve(db, approval(code.user_code, process.env.MAXXER_ADMIN_SECRET!))).status, 200);
  const { access_token } = await (await ask()).json();
  assert.equal((await (await ask()).json()).error, "expired_token");
  return access_token;
}

function envoi(seq: number, prev_hash: string | null, tokens: number, day = "2026-11-20"): string {
  const hour = { human_messages: 0, assistant_messages: 0, active_minutes: 0 };
  return JSON.stringify({
    schema_version: 1,
    seq,
    prev_hash,
    client: { cli_version: "0.1.0", os: "linux", arch: "x86_64" },
    releves: [
      {
        day,
        tool: "claude_code",
        tool_versions: ["2.1.335"],
        parser: { version: 1, files_read: 1, lines_parsed: 1, lines_skipped: 0 },
        models: [
          {
            model: "claude-opus-4-5",
            input_tokens: tokens,
            output_tokens: 2,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
            assistant_messages: 1,
          },
        ],
        human_messages: 1,
        assistant_messages: 1,
        subagent_messages: 0,
        hours: Array(24).fill(hour),
        human_gaps: { lt_10s: 0, s10_to_60s: 0, m1_to_5m: 0, m5_to_30m: 0, gt_30m: 0 },
        fingerprints: { algo: "sha256-128", new: [sha256(String(seq)).slice(0, 32)] },
        plan: null,
        rate_limits: null,
      },
    ],
  });
}

test("connexion, chaîne et machine-jour", async () => {
  const token = await login();
  const send = async (body: string, bearer = token) => {
    const r = await receiveReport(db, post(body, { Authorization: `Bearer ${bearer}` }));
    return [r.status, await r.json()] as const;
  };
  const first = envoi(1, null, 10);
  assert.deepEqual(await send(first), [200, { accepted_seq: 1 }]);
  assert.deepEqual(await send(first), [200, { accepted_seq: 1 }], "renvoi idempotent");
  assert.equal((await send(envoi(1, null, 11)))[1].error.code, "chain_mismatch");
  assert.equal((await send(envoi(3, sha256(first), 11)))[1].error.code, "seq_gap");
  assert.equal((await send(envoi(2, "0".repeat(64), 11)))[1].error.code, "chain_mismatch");
  // Un cumul plus bas est gardé mais ne fait pas baisser la machine-jour.
  assert.equal((await send(envoi(2, sha256(first), 3)))[0], 200);
  const { rows } = await db.query("SELECT input_tokens FROM machine_day_models");
  assert.deepEqual(rows.map((r) => Number(r.input_tokens)), [10]);

  assert.equal((await send(first, "inconnu"))[0], 401);
  assert.equal((await send("{}"))[0], 400);
  assert.equal((await send(envoi(3, null, 1, "2026-02-31")))[0], 400);
  assert.equal((await send("x".repeat((1 << 20) + 1)))[0], 413);
});

test("classement : après l'inscription seulement, sans compter deux fois", async () => {
  await db.query("DELETE FROM machines");
  const today = new Date().toISOString().slice(0, 10);
  // Deux connexions de la même installation renvoient les mêmes jours.
  for (let i = 0; i < 2; i++) {
    const token = await login();
    const auth = { Authorization: `Bearer ${token}` };
    const old = envoi(1, null, 1000, "2020-01-01");
    assert.equal((await receiveReport(db, post(old, auth))).status, 200);
    assert.equal((await receiveReport(db, post(envoi(2, sha256(old), 100, today), auth))).status, 200);
  }
  assert.deepEqual(await leaderboard(db), [{ pseudo: "kevin", tokens: 102, messages: 1 }]);
  assert.equal(division(0, 1), "Diamant");
  assert.equal(division(99, 100), "Bronze");
});
