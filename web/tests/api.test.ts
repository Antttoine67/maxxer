// Les routes, sur un PostgreSQL embarqué en mémoire.
import assert from "node:assert/strict";
import { test } from "node:test";
import { openDb } from "../modules/db.ts";
import { receiveReport } from "../modules/ingest.ts";
import { Ajv2020 } from "ajv/dist/2020.js";
import histogramSchema from "../../contracts/histogramme.v1.schema.json" with { type: "json" };
import { activity, division, histogramResponse, leaderboard, profile } from "../modules/boards.ts";
import { reviewSignals } from "../modules/admin.ts";
import { FORMULA, openSignals, recompute, type Thresholds } from "../modules/score.ts";
import { callback, logout, startLogin, type Github } from "../modules/auth.ts";
import { approve, deleteAccount, deviceCode, deviceToken, revoke, sha256 } from "../modules/players.ts";

process.env.MAXXER_ADMIN_SECRET = "secret-de-test-0123456789";
process.env.MAXXER_GITHUB_CLIENT_ID = "client-de-test";
delete process.env.MAXXER_PUBLIC_URL;
const db = await openDb(process.env.TEST_DATABASE_URL ?? "");
// Base propre, même sur un PostgreSQL déjà utilisé par une exécution précédente.
await db.query("TRUNCATE players, sessions, device_requests, machines, scores, signals RESTART IDENTITY CASCADE");

const SITE = "http://localhost";
const post = (body: string, headers: Record<string, string> = {}) =>
  new Request(`${SITE}/x`, { method: "POST", body, headers });
/** Un formulaire du site, envoyé avec la session donnée. */
const submit = (fields: Record<string, string>, session?: string, origin: string | null = SITE) =>
  post(new URLSearchParams(fields).toString(), {
    ...(origin ? { Origin: origin } : {}),
    ...(session ? { Cookie: `maxxer_session=${session}` } : {}),
  });

/** Faux GitHub : ou bien un utilisateur, ou bien une erreur à l'échange. */
const fakeGithub = (user: { id: number; login: string } | "error"): Github => ({
  async exchange(code) {
    if (user === "error" || code !== "bon-code") throw new Error("refusé");
    return "jeton-github";
  },
  async user(token) {
    assert.equal(token, "jeton-github");
    return user as { id: number; login: string };
  },
});

const loginPathDevice = "/api/v1/auth/github?retour=%2Fdevice";
const setCookies = (response: Response) => response.headers.getSetCookie();
const cookieValue = (response: Response, name: string) =>
  setCookies(response).find((c) => c.startsWith(`${name}=`))?.split(";")[0].slice(name.length + 1);

/** Départ puis retour d'OAuth ; renvoie la réponse du retour. */
async function oauth(github: Github, query = "", change: (q: URLSearchParams) => void = () => {}, extra = "") {
  const start = startLogin(new Request(`${SITE}/api/v1/auth/github${query}`));
  assert.equal(start.status, 303);
  const pending = cookieValue(start, "maxxer_oauth")!;
  const back = new URLSearchParams({ code: "bon-code", state: new URL(start.headers.get("location")!).searchParams.get("state")! });
  change(back);
  return callback(
    db,
    new Request(`${SITE}/api/v1/auth/github/callback?${back}`, { headers: { Cookie: `maxxer_oauth=${pending}${extra}` } }),
    github,
  );
}

/** Ids GitHub inventés, un par pseudo. */
const githubIds = new Map<string, number>();

async function connect(pseudo: string, query = ""): Promise<string> {
  if (!githubIds.has(pseudo)) githubIds.set(pseudo, 1000 + githubIds.size);
  const response = await oauth(fakeGithub({ id: githubIds.get(pseudo)!, login: pseudo }), query);
  assert.equal(response.status, 303);
  return cookieValue(response, "maxxer_session")!;
}

async function requestCode(os = "a") {
  const demand = { installation_id: "00000000-0000-4000-8000-000000000000", os_fingerprint: os.repeat(64) };
  return (await deviceCode(db, post(JSON.stringify(demand)))).json();
}

async function login(pseudo = "kevin", os = "a"): Promise<string> {
  const session = await connect(pseudo);
  const code = await requestCode(os);
  const ask = () => deviceToken(db, post(JSON.stringify({ device_code: code.device_code })));
  assert.equal((await (await ask()).json()).error, "authorization_pending");
  const approved = await approve(db, submit({ user_code: code.user_code }, session));
  assert.equal(approved.headers.get("location"), "/device?etat=valide");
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

const reset = async () => {
  // Sans RESTART IDENTITY : un nouveau joueur ne reprend pas l'id d'un ancien, ni son quota d'essais en mémoire.
  await db.query("TRUNCATE players, sessions, device_requests, machines, scores, signals CASCADE");
  githubIds.clear();
};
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
    { pseudo: "kevin", tokens: 102, raw: 102, messages: 1, open: false, tools: [{ tool: "claude_code", tokens: 102 }] },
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
  const { rows } = await db.query(
    "SELECT p.pseudo AS player, s.tool, s.raw_tokens FROM scores s JOIN players p ON p.id = s.player_id ORDER BY p.pseudo",
  );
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
  await db.query("UPDATE players SET created_at = now() - interval '10 days'");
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

const players = async () =>
  (await db.query("SELECT github_id::int AS github_id, pseudo, source, created_at::date = current_date AS today FROM players ORDER BY github_id")).rows;
const count = async (table: string) => Number((await db.query(`SELECT count(*) AS n FROM ${table}`)).rows[0].n);

test("connexion GitHub : premier passage, nouveau nom, login repris", async () => {
  await reset();
  const first = await oauth(fakeGithub({ id: 42, login: "kevin" }));
  assert.equal(first.status, 303);
  assert.equal(first.headers.get("location"), "/");
  const session = setCookies(first).find((c) => c.startsWith("maxxer_session="))!;
  assert.match(session, /HttpOnly/);
  assert.match(session, /SameSite=Lax/);
  assert.doesNotMatch(session, /Secure/, "pas de Secure en http local");
  assert.ok(setCookies(first).some((c) => /^maxxer_oauth=;.*Max-Age=0/.test(c)), "cookie de départ effacé");
  assert.deepEqual(await players(), [{ github_id: 42, pseudo: "kevin", source: "direct", today: true }]);
  assert.equal(await count("sessions"), 1);

  await oauth(fakeGithub({ id: 42, login: "kevin2" }), "?source=card");
  assert.deepEqual(await players(), [{ github_id: 42, pseudo: "kevin2", source: "direct", today: true }]);

  // id 42 s'appelle maintenant `bob` chez nous ; sur GitHub il a changé, et id 7 a repris `bob`.
  await oauth(fakeGithub({ id: 42, login: "bob" }));
  await oauth(fakeGithub({ id: 7, login: "bob" }));
  assert.deepEqual((await players()).map((p) => [p.github_id, p.pseudo]), [[7, "bob"], [42, "github-42"]]);

  // Même nom à la casse près : id 9 se connecte en `BOB`, id 7 libère le nom.
  await oauth(fakeGithub({ id: 9, login: "BOB" }));
  assert.deepEqual(
    (await players()).map((p) => [p.github_id, p.pseudo]),
    [[7, "github-7"], [9, "BOB"], [42, "github-42"]],
  );
});

test("connexion GitHub : refus, échange en erreur, state faux ou absent", async () => {
  await reset();
  const failures = [
    await oauth(fakeGithub({ id: 1, login: "refus" }), "", (q) => {
      q.delete("code");
      q.set("error", "access_denied");
    }),
    await oauth(fakeGithub("error")),
    await oauth(fakeGithub({ id: 1, login: "faux" }), "", (q) => q.set("state", "autre")),
    await oauth(fakeGithub({ id: 1, login: "absent" }), "", (q) => q.delete("state")),
    await callback(db, new Request(`${SITE}/api/v1/auth/github/callback?code=bon-code&state=x`), fakeGithub({ id: 1, login: "sans" })),
  ];
  for (const response of failures) {
    assert.equal(response.status, 303);
    assert.equal(response.headers.get("location"), "/connexion?echec=1");
    assert.ok(!setCookies(response).some((c) => c.startsWith("maxxer_session=")));
  }
  assert.equal(await count("players"), 0);
  assert.equal(await count("sessions"), 0);
});

test("connexion GitHub : source posée à la création seulement, retour sûr", async () => {
  await reset();
  await oauth(fakeGithub({ id: 1, login: "defi" }), "?source=challenge");
  await oauth(fakeGithub({ id: 1, login: "defi" }), "?source=card");
  await oauth(fakeGithub({ id: 2, login: "inconnue" }), "?source=pub");
  await oauth(fakeGithub({ id: 3, login: "absente" }));
  assert.deepEqual((await players()).map((p) => p.source), ["challenge", "direct", "direct"]);

  const back = async (retour: string) =>
    (await oauth(fakeGithub({ id: 1, login: "defi" }), `?retour=${encodeURIComponent(retour)}`)).headers.get("location");
  assert.equal(await back("/device"), "/device");
  assert.equal(await back("//ailleurs.example/x"), "/");
  assert.equal(await back("/\\ailleurs.example"), "/");
  assert.equal(await back("https://ailleurs.example/"), "/");

  // Une nouvelle connexion remplace la session présentée.
  const before = await connect("defi");
  await oauth(fakeGithub({ id: 1, login: "defi" }), "", () => {}, `; maxxer_session=${before}`);
  assert.equal((await approve(db, submit({ user_code: "AAAA-BBBB" }, before))).headers.get("location"), loginPathDevice);
});

test("connexion GitHub : adresse publique en https, cookies Secure, portée vide", async () => {
  process.env.MAXXER_PUBLIC_URL = "https://maxxer.example";
  try {
    const start = startLogin(new Request("http://interne:3000/api/v1/auth/github?source=readme"));
    const target = new URL(start.headers.get("location")!);
    assert.equal(target.origin + target.pathname, "https://github.com/login/oauth/authorize");
    assert.equal(target.searchParams.get("redirect_uri"), "https://maxxer.example/api/v1/auth/github/callback");
    assert.equal(target.searchParams.get("scope"), "");
    assert.match(setCookies(start)[0], /^maxxer_oauth=.*HttpOnly; SameSite=Lax; Secure$/);
    const foreign = submit({}, undefined, "http://interne:3000");
    assert.equal((await logout(db, foreign)).status, 403, "seule l'origine publique est acceptée");
  } finally {
    delete process.env.MAXXER_PUBLIC_URL;
  }
});

test("déconnexion : session effacée, cookie vidé", async () => {
  await reset();
  const session = await connect("kevin");
  const response = await logout(db, submit({}, session));
  assert.equal(response.status, 303);
  assert.ok(setCookies(response).some((c) => /^maxxer_session=;.*Max-Age=0/.test(c)));
  assert.equal(await count("sessions"), 0);
  assert.equal((await approve(db, submit({ user_code: "AAAA-BBBB" }, session))).headers.get("location"), loginPathDevice);
});

test("validation : machine au joueur, sans connexion, code invalide", async () => {
  await reset();
  const token = await login("kevin");
  const { rows } = await db.query(
    "SELECT p.pseudo FROM machines m JOIN players p ON p.id = m.player_id WHERE m.token_hash = $1",
    [sha256(token)],
  );
  assert.deepEqual(rows, [{ pseudo: "kevin" }]);

  const code = await requestCode();
  const anonymous = await approve(db, submit({ user_code: code.user_code }));
  assert.equal(anonymous.status, 303);
  assert.equal(anonymous.headers.get("location"), loginPathDevice);
  assert.equal((await db.query("SELECT approved FROM device_requests")).rows[0].approved, false);

  const session = await connect("kevin");
  const refused = async (user_code: string) =>
    assert.equal((await approve(db, submit({ user_code }, session))).headers.get("location"), "/device?etat=refuse");
  await refused("ZZZZ-ZZZZ");
  await db.query("UPDATE device_requests SET expires_at = now() - interval '1 second'");
  await refused(code.user_code);
  const again = await requestCode();
  assert.equal((await approve(db, submit({ user_code: again.user_code.toLowerCase() }, session))).headers.get("location"), "/device?etat=valide");
  await refused(again.user_code);
  assert.equal(await count("machines"), 1, "aucune machine de plus avant device/token");
});

test("révocation : envois refusés, machine d'autrui intacte", async () => {
  await reset();
  const mine = await login("alice");
  const theirs = await login("bruno");
  const alice = await connect("alice");
  const ids = (await db.query("SELECT m.id::text AS id, p.pseudo FROM machines m JOIN players p ON p.id = m.player_id ORDER BY m.id")).rows;
  const [aliceMachine, brunoMachine] = ids.map((r) => r.id);

  const other = await revoke(db, submit({ machine: brunoMachine }, alice));
  assert.equal(other.headers.get("location"), "/profil?etat=introuvable");
  const own = await revoke(db, submit({ machine: aliceMachine }, alice));
  assert.equal(own.headers.get("location"), "/profil?etat=revoquee");
  assert.deepEqual((await db.query("SELECT revoked FROM machines ORDER BY id")).rows.map((r) => r.revoked), [true, false]);

  const send = (token: string) => receiveReport(db, post(envoi(1, null, 10), { Authorization: `Bearer ${token}` }));
  const refused = await send(mine);
  assert.equal(refused.status, 401);
  assert.equal((await refused.json()).error.code, "token_revoked");
  assert.equal((await send(theirs)).status, 200);
});

test("suppression du compte : confirmation, puis plus aucune ligne liée", async () => {
  await reset();
  const token = await login("partant");
  const first = envoi(1, null, 500, today);
  await receiveReport(db, post(first, { Authorization: `Bearer ${token}` }));
  // Cumul en baisse : un signal.
  await receiveReport(db, post(envoi(2, sha256(first), 5, today), { Authorization: `Bearer ${token}` }));
  await play("reste");
  const session = await connect("partant");
  await requestCode();
  const pending = await requestCode();
  await approve(db, submit({ user_code: pending.user_code }, session));
  await recompute(db, LIMITS);
  assert.deepEqual((await leaderboard(db)).map((p) => p.pseudo).sort(), ["partant", "reste"]);
  assert.deepEqual(await raised(), ["partant falling_totals"]);

  // Lignes liées à `partant`, directement ou par ses machines.
  const id = (await db.query("SELECT id FROM players WHERE pseudo = 'partant'")).rows[0].id;
  const byMachine = "machine_id IN (SELECT id FROM machines WHERE player_id = $1)";
  const linked = async () => {
    const tables = {
      players: "SELECT count(*) AS n FROM players WHERE id = $1",
      sessions: "SELECT count(*) AS n FROM sessions WHERE player_id = $1",
      device_requests: "SELECT count(*) AS n FROM device_requests WHERE player_id = $1",
      machines: "SELECT count(*) AS n FROM machines WHERE player_id = $1",
      reports: `SELECT count(*) AS n FROM reports WHERE ${byMachine}`,
      machine_days: `SELECT count(*) AS n FROM machine_days WHERE ${byMachine}`,
      machine_day_models: `SELECT count(*) AS n FROM machine_day_models WHERE ${byMachine}`,
      fingerprints: `SELECT count(*) AS n FROM fingerprints WHERE ${byMachine}`,
      scores: "SELECT count(*) AS n FROM scores WHERE player_id = $1",
      signals: "SELECT count(*) AS n FROM signals WHERE player_id = $1",
    };
    const counts: Record<string, number> = {};
    for (const [table, sql] of Object.entries(tables)) counts[table] = Number((await db.query(sql, [id])).rows[0].n);
    return counts;
  };
  const before = await linked();
  for (const [table, n] of Object.entries(before)) assert.ok(n > 0, `${table} a des lignes avant`);
  const others = (await count("machines")) - before.machines;

  const unconfirmed = await deleteAccount(db, submit({}, session));
  assert.equal(unconfirmed.headers.get("location"), "/profil?etat=confirmer");
  assert.deepEqual(await linked(), before, "sans confirmation, rien n'est effacé");

  const response = await deleteAccount(db, submit({ confirm: "yes" }, session));
  assert.equal(response.headers.get("location"), "/");
  assert.ok(setCookies(response).some((c) => /^maxxer_session=;.*Max-Age=0/.test(c)));
  assert.ok(Object.values(await linked()).every((n) => n === 0), "plus aucune ligne liée");
  assert.equal(await count("machines"), others, "les machines des autres restent");
  await recompute(db, LIMITS);
  assert.deepEqual((await leaderboard(db)).map((p) => p.pseudo), ["reste"]);
});

test("POST d'un autre site : refus 403, rien modifié", async () => {
  await reset();
  await login("cible");
  const session = await connect("cible");
  const code = await requestCode();
  const machine = (await db.query("SELECT id::text AS id FROM machines")).rows[0].id;
  for (const origin of [null, "https://ailleurs.example"]) {
    const statuses = [
      (await approve(db, submit({ user_code: code.user_code }, session, origin))).status,
      (await revoke(db, submit({ machine }, session, origin))).status,
      (await deleteAccount(db, submit({ confirm: "yes" }, session, origin))).status,
      (await logout(db, submit({}, session, origin))).status,
    ];
    assert.deepEqual(statuses, [403, 403, 403, 403]);
  }
  assert.equal((await db.query("SELECT approved FROM device_requests")).rows[0].approved, false);
  assert.equal((await db.query("SELECT revoked FROM machines")).rows[0].revoked, false);
  assert.equal(await count("players"), 1);
  assert.equal(await count("sessions"), 2);
});

/** Jour UTC à `back` jours d'aujourd'hui (négatif : dans le futur). */
const dayAgo = (back: number) => new Date(Date.now() - back * 86_400_000).toISOString().slice(0, 10);

/** Une machine du joueur et sa chaîne d'envois ; chaque envoi porte un seul relevé. */
async function machine(pseudo: string, os = "a") {
  const token = await login(pseudo, os);
  let seq = 0;
  let previous: string | null = null;
  return async (day: string, tokens: number, change: (releve: any) => void = () => {}) => {
    seq += 1;
    const body = JSON.parse(envoi(seq, previous, tokens, day));
    body.releves[0].fingerprints.new = [sha256(`${pseudo}-${os}-${seq}`).slice(0, 32)];
    change(body.releves[0]);
    const text = JSON.stringify(body);
    previous = sha256(text);
    const response = await receiveReport(db, post(text, { Authorization: `Bearer ${token}` }));
    assert.equal(response.status, 200);
  };
}

const validHistogram = new Ajv2020({ strict: false }).compile<any>(histogramSchema);
let clock = Date.now();
/** L'histogramme, recalculé : l'horloge passée avance au-delà du cache de 5 minutes. */
const histo = () => histogramResponse(db, (clock += 5 * 60_000));
const bin = (body: any, min: number) => body.bins.find((b: any) => b.min === min).count;

test("R4 : l'usage d'avant l'inscription va au profil, pas au classement", async () => {
  await reset();
  const send = await machine("kevin");
  await send(dayAgo(1), 1000);
  await send(today, 100);
  await recompute(db, LIMITS);
  assert.deepEqual(await leaderboard(db), [
    { pseudo: "kevin", tokens: 102, raw: 102, messages: 1, open: false, tools: [{ tool: "claude_code", tokens: 102 }] },
  ]);
  assert.deepEqual([...(await activity(db, 3))], [["kevin", [0, 0, 102]]]);
  const found = await profile(db, "kevin");
  assert.equal(found?.player?.tokens, 102);
  assert.deepEqual(found?.standing, { kind: "ranked", rank: 1, of: 1, division: "Diamant", above: undefined });
  assert.deepEqual(found?.history, { tokens: 1002, raw: 1002, days: 1 });
});

test("R4 : seulement de l'historique, pas encore classé", async () => {
  await reset();
  const send = await machine("zorglub-ancien");
  await send(dayAgo(3), 500);
  await recompute(db, LIMITS);
  assert.deepEqual(await leaderboard(db), []);
  const body = await (await histo()).json();
  assert.equal(body.players, 0);
  const found = await profile(db, "zorglub-ancien");
  assert.equal(found?.player, null);
  assert.deepEqual(found?.standing, { kind: "unranked" });
  assert.deepEqual(found?.history, { tokens: 502, raw: 502, days: 1 });
});

test("R4 : un inscrit sans usage n'a pas de profil", async () => {
  await reset();
  await login("muet");
  await recompute(db, LIMITS);
  assert.equal(await profile(db, "muet"), null);
  assert.equal(await profile(db, "inconnu"), null);
});

test("R4 : les jours d'avant l'inscription ne lèvent aucun signal", async () => {
  await reset();
  const allDay = (r: any) => {
    r.hours = r.hours.map(() => ({ human_messages: 1, assistant_messages: 1, active_minutes: 60 }));
  };
  const send = await machine("veille");
  // J-1 : volume impossible, rythme de machine, puis un cumul en baisse.
  await send(dayAgo(1), 900_000_000, (r) => {
    allDay(r);
    r.human_gaps.lt_10s = 40;
  });
  await send(dayAgo(1), 5, allDay);
  await send(dayAgo(2), 100, allDay);
  await send(today, 100, allDay);
  await send(dayAgo(-1), 100, allDay);
  // Quatre jours de suite sans repos, dont deux après l'inscription.
  await recompute(db, { ...LIMITS, restDays: 3 });
  assert.deepEqual(await openSignals(db), [], "la série commence à J : deux jours ne suffisent pas");
  await recompute(db, { ...LIMITS, restDays: 2 });
  assert.deepEqual(await openSignals(db), [{ player: "veille", type: "no_rest", day: today, strong: false }]);
});

test("R5 : classé dans l'heure, rang et division au profil", async () => {
  await reset();
  const send = await machine("kevin");
  await send(today, 100);
  await recompute(db, LIMITS);
  const found = await profile(db, "kevin");
  assert.equal(found?.standing.kind, "ranked");
  assert.deepEqual(found?.standing, { kind: "ranked", rank: 1, of: 1, division: "Diamant", above: undefined });
});

test("R6 : profil Ranked et Open, pseudo sans casse", async () => {
  await reset();
  for (const [pseudo, tokens] of [["alpha", 300], ["bravo", 200], ["charlie", 100]] as const) {
    await (await machine(pseudo))(today, tokens);
  }
  const old = await machine("delta");
  await old(dayAgo(1), 50);
  await old(today, 900_000_000);
  await recompute(db, LIMITS);

  const bravo = await profile(db, "bravo");
  assert.equal(bravo?.standing.kind, "ranked");
  if (bravo?.standing.kind !== "ranked") return;
  assert.deepEqual([bravo.standing.rank, bravo.standing.of, bravo.standing.division], [2, 3, "Or"]);
  assert.equal(bravo.standing.above?.pseudo, "alpha");
  assert.deepEqual([bravo.player?.tokens, bravo.player?.raw], [202, 202]);
  assert.deepEqual(bravo.history, { tokens: 0, raw: 0, days: 0 });

  const delta = await profile(db, "delta");
  assert.deepEqual(delta?.standing, { kind: "open" });
  assert.equal(delta?.player?.raw, 900_000_002, "bruts : l'usage classé seul");
  assert.deepEqual(delta?.history, { tokens: 52, raw: 52, days: 1 });

  assert.equal((await profile(db, "ALPHA"))?.pseudo, "alpha", "la page redirige vers le pseudo exact");
  assert.equal(await profile(db, "echo"), null);
});

test("R7 : histogramme public, anonyme et conforme au contrat", async () => {
  await reset();
  for (const pseudo of ["zorglub-un", "zorglub-deux", "zorglub-trois"]) await (await machine(pseudo))(today, 100);
  await (await machine("zorglub-open"))(today, 900_000_000);
  await recompute(db, LIMITS);
  const response = await histo();
  assert.equal(response.status, 200);
  assert.equal(response.headers.get("cache-control"), "public, max-age=300");
  const text = await response.text();
  const body = JSON.parse(text);
  assert.ok(validHistogram(body), JSON.stringify(validHistogram.errors));
  assert.deepEqual(body.formula, FORMULA);
  assert.equal(body.period_days, 30);
  assert.equal(body.players, 3);
  assert.equal(body.bins.length, 47);
  assert.equal(bin(body, 100), 3);
  assert.equal(body.generated_at.slice(0, 10), today);
  assert.doesNotMatch(text, /zorglub|"id"|github_id|\d{4}-\d{2}-\d{2}(?!T)/);

  // INV-8 : un compte supprimé sort au plus tard à l'expiration du cache.
  await db.query("DELETE FROM players WHERE pseudo = 'zorglub-un'");
  const stale = await histogramResponse(db, clock + 60_000);
  assert.equal((await stale.json()).players, 3, "gardé en cache");
  assert.equal(stale.headers.get("cache-control"), "public, max-age=240", "le navigateur ne garde pas au-delà");
  assert.equal((await (await histo()).json()).players, 2);
});

test("R7 : fenêtre de J-29 à J, borne incluse", async () => {
  await reset();
  const keep = await machine("zorglub-29");
  const drop = await machine("zorglub-30");
  await db.query("UPDATE players SET created_at = now() - interval '40 days'");
  await keep(dayAgo(29), 198);
  await drop(dayAgo(30), 498);
  await drop(dayAgo(-1), 1, (r) => (r.tool = "codex"));
  await recompute(db, LIMITS);
  const body = await (await histo()).json();
  assert.equal(body.players, 1, "J-30 et J+1 hors fenêtre");
  assert.equal(bin(body, 200), 1, "total pile sur la borne 200");
  assert.equal(bin(body, 100), 0);
  assert.equal(bin(body, 500), 0);
});

test("R7 : base vide", async () => {
  await reset();
  const body = await (await histo()).json();
  assert.ok(validHistogram(body));
  assert.equal(body.players, 0);
  assert.equal(body.bins.length, 47);
  assert.ok(body.bins.every((b: any) => b.count === 0));
  assert.deepEqual(body.bins.slice(0, 5).map((b: any) => b.min), [0, 1, 2, 5, 10]);
  assert.equal(body.bins.at(-1).min, 10 ** 15);
});

// Avant-dernier : il épuise le quota d'essais de code du joueur.
test("validation : dix codes faux en une minute, puis refus", async () => {
  await reset();
  const session = await connect("devin");
  const code = await requestCode();
  for (let i = 0; i < 10; i++) {
    assert.equal((await approve(db, submit({ user_code: "ZZZZ-ZZZZ" }, session))).headers.get("location"), "/device?etat=refuse");
  }
  assert.equal((await approve(db, submit({ user_code: code.user_code }, session))).headers.get("location"), "/device?etat=attente");
  assert.equal((await db.query("SELECT approved FROM device_requests")).rows[0].approved, false);
  // Un autre joueur n'est pas touché.
  const other = await connect("autre");
  assert.equal((await approve(db, submit({ user_code: code.user_code }, other))).headers.get("location"), "/device?etat=valide");
});

// En dernier : il épuise le quota d'essais du processus.
test("secret administrateur : dix échecs puis tout est refusé une minute", async () => {
  const attempt = async (secret: string) => (await reviewSignals(db, post(new URLSearchParams({ secret }).toString()))).status;
  assert.equal(await attempt(process.env.MAXXER_ADMIN_SECRET!), 200);
  for (let i = 0; i < 10; i++) assert.equal(await attempt("mauvais"), 403);
  assert.equal(await attempt(process.env.MAXXER_ADMIN_SECRET!), 403);
});
