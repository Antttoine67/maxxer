// Flux d'appareil (RFC 8628), jetons machine, machines d'un joueur et suppression
// du compte. Le joueur connecté valide lui-même le code affiché par `maxxer login`.
import { randomBytes, randomInt, timingSafeEqual } from "node:crypto";
import {
  clearSession,
  currentPlayer,
  forbidden,
  loginPath,
  redirectTo,
  sameOrigin,
  sha256,
} from "./auth.ts";
import type { Db } from "./db.ts";
import { apiError, parseJson, readBody } from "./http.ts";

export { sha256 };

const ALPHABET = "BCDFGHJKLMNPQRSTVWXZ";
const LIFETIME_SECONDS = 600;
const MAX_PENDING = 100;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const SHA256 = /^[0-9a-f]{64}$/;

const letters = () => Array.from({ length: 4 }, () => ALPHABET[randomInt(ALPHABET.length)]).join("");

export async function deviceCode(db: Db, request: Request): Promise<Response> {
  const body = parseJson(await readBody(request, 4096));
  if (!UUID.test(body?.installation_id) || !SHA256.test(body?.os_fingerprint)) {
    return apiError(400, "invalid_request", "demande de connexion invalide");
  }
  await db.query("DELETE FROM device_requests WHERE expires_at < now()");
  const { rows } = await db.query("SELECT count(*)::int AS n FROM device_requests");
  if (rows[0].n >= MAX_PENDING) {
    return apiError(429, "too_many_requests", "trop de connexions en attente");
  }
  const deviceCode = randomBytes(32).toString("base64url");
  const userCode = `${letters()}-${letters()}`;
  await db.query(
    `INSERT INTO device_requests (device_code_hash, user_code, installation_id, os_fingerprint, expires_at)
     VALUES ($1, $2, $3, $4, now() + make_interval(secs => $5))`,
    [sha256(deviceCode), userCode, body.installation_id, body.os_fingerprint, LIFETIME_SECONDS],
  );
  const origin = process.env.MAXXER_PUBLIC_URL ?? new URL(request.url).origin;
  return Response.json({
    device_code: deviceCode,
    user_code: userCode,
    verification_uri: `${origin.replace(/\/$/, "")}/device`,
    interval: 5,
    expires_in: LIFETIME_SECONDS,
  });
}

export async function deviceToken(db: Db, request: Request): Promise<Response> {
  const body = parseJson(await readBody(request, 4096));
  const fail = (error: string) => Response.json({ error }, { status: 400 });
  if (typeof body?.device_code !== "string") return fail("invalid_request");
  const hash = sha256(body.device_code);
  return db.transaction(async (tx) => {
    const { rows } = await tx.query(
      `SELECT installation_id, os_fingerprint, player_id, approved, expires_at < now() AS expired
       FROM device_requests WHERE device_code_hash = $1 FOR UPDATE`,
      [hash],
    );
    const found = rows[0];
    if (!found || found.expired) return fail("expired_token");
    if (!found.approved) return fail("authorization_pending");
    const token = randomBytes(32).toString("base64url");
    await tx.query(
      "INSERT INTO machines (token_hash, installation_id, os_fingerprint, player_id) VALUES ($1, $2, $3, $4)",
      [sha256(token), found.installation_id, found.os_fingerprint, found.player_id],
    );
    await tx.query("DELETE FROM device_requests WHERE device_code_hash = $1", [hash]);
    return Response.json({ access_token: token });
  });
}

let failures: number[] = [];

/** Sans secret d'au moins 16 caractères, aucune validation n'est possible. */
export function isAdmin(given: string): boolean {
  const secret = process.env.MAXXER_ADMIN_SECRET ?? "";
  // Dix échecs par minute au plus, pour qu'on ne puisse pas deviner à la chaîne.
  const now = Date.now();
  failures = failures.filter((at) => now - at < 60_000);
  if (failures.length >= 10) return false;
  const ok = secret.length >= 16 && timingSafeEqual(Buffer.from(sha256(given)), Buffer.from(sha256(secret)));
  if (!ok) failures.push(now);
  return ok;
}

const form = async (request: Request) =>
  new URLSearchParams((await readBody(request, 4096))?.toString("utf8") ?? "");

/** Échecs récents de validation de code, par joueur. */
const codeFailures = new Map<string, number[]>();

function tooManyFailures(player: string): boolean {
  const now = Date.now();
  const recent = (codeFailures.get(player) ?? []).filter((at) => now - at < 60_000);
  if (recent.length) codeFailures.set(player, recent);
  else codeFailures.delete(player);
  return recent.length >= 10;
}

function failed(player: string): void {
  codeFailures.set(player, [...(codeFailures.get(player) ?? []), Date.now()]);
}

/** POST : le joueur connecté rattache la machine dont il donne le code. */
export async function approve(db: Db, request: Request): Promise<Response> {
  if (!sameOrigin(request)) return forbidden();
  const player = await currentPlayer(db, request);
  if (!player) return redirectTo(loginPath("/device"));
  // Dix codes faux par minute au plus, pour qu'on ne puisse pas deviner à la chaîne.
  if (tooManyFailures(player.id)) return redirectTo("/device?etat=attente");
  const code = ((await form(request)).get("user_code") ?? "").trim().toUpperCase();
  const { rows } = await db.query(
    `UPDATE device_requests SET approved = true, player_id = $2
     WHERE user_code = $1 AND expires_at > now() AND NOT approved RETURNING 1`,
    [code, player.id],
  );
  if (!rows.length) {
    failed(player.id);
    return redirectTo("/device?etat=refuse");
  }
  return redirectTo("/device?etat=valide");
}

export interface MachineView {
  id: string;
  created_at: Date;
  revoked: boolean;
}

export async function machinesOf(db: Db, player: string): Promise<MachineView[]> {
  const { rows } = await db.query<MachineView>(
    "SELECT id::text AS id, created_at, revoked FROM machines WHERE player_id = $1 ORDER BY created_at, id",
    [player],
  );
  return rows;
}

/** POST : révoque une machine du joueur connecté ; celle d'un autre reste intacte. */
export async function revoke(db: Db, request: Request): Promise<Response> {
  if (!sameOrigin(request)) return forbidden();
  const player = await currentPlayer(db, request);
  if (!player) return redirectTo(loginPath("/profil"));
  const machine = (await form(request)).get("machine") ?? "";
  if (!/^[0-9]{1,18}$/.test(machine)) return redirectTo("/profil?etat=introuvable");
  const { rows } = await db.query(
    "UPDATE machines SET revoked = true WHERE id = $1 AND player_id = $2 RETURNING 1",
    [machine, player.id],
  );
  return redirectTo(rows.length ? "/profil?etat=revoquee" : "/profil?etat=introuvable");
}

/** POST : efface le joueur et, en cascade, tout son usage (INV-8, AD-12). */
export async function deleteAccount(db: Db, request: Request): Promise<Response> {
  if (!sameOrigin(request)) return forbidden();
  const player = await currentPlayer(db, request);
  if (!player) return redirectTo(loginPath("/profil"));
  if ((await form(request)).get("confirm") !== "yes") return redirectTo("/profil?etat=confirmer");
  await db.query("DELETE FROM players WHERE id = $1", [player.id]);
  codeFailures.delete(player.id);
  return redirectTo("/", [clearSession()]);
}
