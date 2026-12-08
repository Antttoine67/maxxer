// Les routes, sur un PostgreSQL embarqué en mémoire.
import assert from "node:assert/strict";
import { test } from "node:test";
import { openDb } from "../modules/db.ts";
import { receiveReport } from "../modules/ingest.ts";
import { activity, division, leaderboard } from "../modules/boards.ts";
import { reviewSignals } from "../modules/admin.ts";
import { openSignals, recompute, type Thresholds } from "../modules/score.ts";
import { approve, deviceCode, deviceToken, sha256 } from "../modules/players.ts";

process.env.MAXXER_ADMIN_SECRET = "secret-de-test-0123456789";
const db = await openDb(process.env.TEST_DATABASE_URL ?? "");
// Base propre, même sur un PostgreSQL déjà utilisé par une exécution précédente.
await db.query("TRUNCATE device_requests, machines, scores, signals RESTART IDENTITY CASCADE");

const post = (body: string, headers: Record<string, string> = {}) =>
  new Request("http://localhost/x", { method: "POST", body, headers });
const approval = (user_code: string, secret: string, pseudo = "kevin") =>
  post(new URLSearchParams({ user_code, secret, pseudo }).toString());

async function login(pseudo = "kevin", os = "a"): Promise<string> {
  const demand = { installation_id: "00000000-0000-4000-8000-000000000000", os_fingerprint: os.repeat(64) };
  const code = await (await deviceCode(db, post(JSON.stringify(demand)))).json();
  const ask = () => deviceToken(db, post(JSON.stringify({ device_code: code.device_code })));
  assert.equal((await (await ask()).json()).error, "authorization_pending");
  assert.equal((await approve(db, approval(code.user_code, process.env.MAXXER_ADMIN_SECRET!, pseudo))).status, 200);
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

const LIMITS: Thresholds = {
  maxDailyTokens: 50_000_000,
  sharedShare: 0.5,
  sharedMinimum: 3,
  restHours: 22,
  restDays: 3,
  quickShare: 0.8,
  quickMinimum: 20,
};
const today = new Date().toISOString().slice(0, 10);

/** Un envoi d'un seul relevé, modifiable avant sérialisation. */
async function play(pseudo: string, change: (releve: any) => void = () => {}, os = "a") {
  const token = await login(pseudo, os);
  const body = JSON.parse(envoi(1, null, 100, today));
  body.releves[0].fingerprints.new = [sha256(pseudo).slice(0, 32)];
  change(body.releves[0]);
  const response = await receiveReport(db, post(JSON.stringify(body), { Authorization: `Bearer ${token}` }));
  assert.equal(response.status, 200);
}

const reset = () => db.query("TRUNCATE machines, scores, signals RESTART IDENTITY CASCADE");
const raised = async () => (await openSignals(db)).map((s) => `${s.player} ${s.type}`);

test("classement : après l'inscription seulement, sans compter deux fois", async () => {
  await reset();
  // Deux connexions de la même installation renvoient les mêmes jours.
  for (let i = 0; i < 2; i++) {
    const token = await login();
    const auth = { Authorization: `Bearer ${token}` };
    const old = envoi(1, null, 1000, "2020-01-01");
    assert.equal((await receiveReport(db, post(old, auth))).status, 200);
    assert.equal((await receiveReport(db, post(envoi(2, sha256(old), 100, today), auth))).status, 200);
  }
  await recompute(db, LIMITS);
  assert.deepEqual(await leaderboard(db), [
    { pseudo: "kevin", tokens: 102, messages: 1, open: false, tools: [{ tool: "claude_code", tokens: 102 }] },
  ]);
  assert.equal(division(0, 1), "Diamant");
  assert.equal(division(99, 100), "Bronze");
});

test("score : l'usage Cursor vu par deux machines compte une fois", async () => {
  await reset();
  for (const os of ["a", "b"]) {
    await play("deux", (r) => (r.tool = "cursor"), os);
    await play("claude", () => {}, os);
  }
  await recompute(db, LIMITS);
  const { rows } = await db.query("SELECT player, tool, raw_tokens FROM scores ORDER BY player");
  assert.deepEqual(
    rows.map((r) => [r.player, r.tool, Number(r.raw_tokens)]),
    [["claude", "claude_code", 204], ["deux", "cursor", 102]],
  );
});

test("classement filtré par outil et par période, et activité du jour", async () => {
  await reset();
  await play("un");
  await play("deux", (r) => (r.tool = "codex"));
  await recompute(db, LIMITS);
  const names = async (filter: { days?: number; tool?: string }) =>
    (await leaderboard(db, filter)).map((p) => p.pseudo);
  assert.deepEqual(await names({ tool: "codex" }), ["deux"]);
  assert.deepEqual((await names({ days: 7 })).sort(), ["deux", "un"]);
  assert.deepEqual(await names({ tool: "cursor" }), []);
  const series = await activity(db, 3, "codex");
  assert.deepEqual([...series], [["deux", [0, 0, 102]]]);
});

test("score : un agent laissé seul rapporte moins", async () => {
  await reset();
  const volume = (messages: number) => (r: any) => {
    r.models[0].input_tokens = 1_999_998;
    r.human_messages = messages;
  };
  await play("pilote", volume(10));
  await play("seul", volume(1));
  await recompute(db, LIMITS);
  assert.deepEqual(
    (await leaderboard(db)).map((p) => [p.pseudo, p.tokens]),
    [["pilote", 2_000_000], ["seul", 380_000]],
  );
});

test("signaux : fort ou deux faibles mènent en Open, un humain peut lever", async () => {
  await reset();
  await play("honnete");
  await play("gonfle", (r) => (r.models[0].input_tokens = 900_000_000));
  await play("copieur", (r) => {
    r.fingerprints.new = ["a", "b", "c"].map((x) => sha256(x).slice(0, 32));
  });
  await play("second", (r) => {
    r.fingerprints.new = ["a", "b", "c"].map((x) => sha256(x).slice(0, 32));
  });
  const quick = (r: any) => (r.human_gaps.lt_10s = 40);
  await play("presse", quick);
  await play("robot", (r) => {
    quick(r);
    r.hours = r.hours.map(() => ({ human_messages: 1, assistant_messages: 1, active_minutes: 60 }));
  });
  await recompute(db, { ...LIMITS, restDays: 1 });
  assert.deepEqual(await raised(), [
    "gonfle impossible_volume",
    "presse machine_rhythm",
    "robot machine_rhythm",
    "robot no_rest",
    "second shared_fingerprints",
  ]);
  const open = (await leaderboard(db)).filter((p) => p.open).map((p) => p.pseudo).sort();
  assert.deepEqual(open, ["gonfle", "robot", "second"]);

  const review = (fields: Record<string, string>) =>
    reviewSignals(db, post(new URLSearchParams(fields).toString()));
  assert.equal((await review({ secret: "faux" })).status, 403);
  const secret = process.env.MAXXER_ADMIN_SECRET!;
  assert.equal((await review({ secret, pseudo: "gonfle", type: "impossible_volume" })).status, 200);
  await recompute(db, LIMITS);
  assert.equal((await leaderboard(db)).find((p) => p.pseudo === "gonfle")!.open, false, "reste levé");
});

test("signaux : un cumul qui baisse est signalé, le maximum est gardé", async () => {
  await reset();
  const token = await login();
  const auth = { Authorization: `Bearer ${token}` };
  const first = envoi(1, null, 500, today);
  await receiveReport(db, post(first, auth));
  await receiveReport(db, post(envoi(2, sha256(first), 5, today), auth));
  assert.deepEqual(await raised(), ["kevin falling_totals"]);
});

test("triche : dates futures, volume absurde, ancienne date", async () => {
  await reset();
  await play("voyageur", (r) => (r.day = "2099-01-01"));
  await play("enorme", (r) => {
    r.models = Array.from({ length: 32 }, (_, i) => ({
      ...r.models[0],
      model: `m${i}`,
      input_tokens: Number.MAX_SAFE_INTEGER,
      output_tokens: Number.MAX_SAFE_INTEGER,
    }));
  });
  await play("honnete");
  await recompute(db, LIMITS);
  assert.deepEqual((await leaderboard(db)).map((p) => [p.pseudo, p.open]), [["enorme", true], ["honnete", false]]);
  const token = await login("vieux");
  const old = envoi(1, null, 1, "0000-01-01");
  assert.equal((await receiveReport(db, post(old, { Authorization: `Bearer ${token}` }))).status, 400);
});

test("signaux : jours consécutifs, levée durable puis nouvelle preuve", async () => {
  await reset();
  const day = (back: number) => new Date(Date.now() - back * 86_400_000).toISOString().slice(0, 10);
  const token = await login("marathon");
  await db.query("UPDATE machines SET created_at = now() - interval '10 days'");
  let previous: string | null = null;
  const send = async (seq: number, back: number) => {
    const body = JSON.parse(envoi(seq, previous, 100 + seq, day(back)));
    body.releves[0].hours = body.releves[0].hours.map(() => ({ human_messages: 1, assistant_messages: 1, active_minutes: 60 }));
    const text = JSON.stringify(body);
    previous = sha256(text);
    assert.equal((await receiveReport(db, post(text, { Authorization: `Bearer ${token}` }))).status, 200);
  };
  await send(1, 4);
  await send(2, 3);
  await recompute(db, LIMITS);
  assert.deepEqual(await raised(), [], "deux jours ne suffisent pas");
  await send(3, 2);
  await recompute(db, LIMITS);
  assert.deepEqual(await raised(), ["marathon no_rest"]);
  await db.query("UPDATE signals SET cleared_at = now()");
  await send(4, 1);
  await recompute(db, LIMITS);
  assert.deepEqual(await raised(), [], "la même série reste levée, et des cumuls en hausse ne signalent rien");

  const copies = ["x", "y", "z"].map((x) => sha256(x).slice(0, 32));
  const share = (r: any) => (r.fingerprints.new = copies);
  await play("auteur", share);
  await play("copieur", share);
  await recompute(db, LIMITS);
  await db.query("UPDATE signals SET cleared_at = now()");
  await recompute(db, LIMITS);
  assert.deepEqual(await raised(), [], "les mêmes copies restent levées");
  const more = ["u", "v", "w", "t"].map((x) => sha256(x).slice(0, 32));
  await play("auteur", (r) => (r.fingerprints.new = more));
  await play("copieur", (r) => (r.fingerprints.new = more));
  await recompute(db, LIMITS);
  assert.deepEqual(await raised(), ["copieur shared_fingerprints"]);
});

// En dernier : il épuise le quota d'essais du processus.
test("secret administrateur : dix échecs puis tout est refusé une minute", async () => {
  const attempt = async (secret: string) => (await approve(db, approval("AAAA-BBBB", secret))).status;
  assert.equal(await attempt(process.env.MAXXER_ADMIN_SECRET!), 404);
  for (let i = 0; i < 10; i++) assert.equal(await attempt("mauvais"), 403);
  assert.equal(await attempt(process.env.MAXXER_ADMIN_SECRET!), 403);
});
