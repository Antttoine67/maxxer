// Flux d'appareil (RFC 8628) et jetons machine. Provisoire : tant que la
// connexion GitHub n'existe pas, c'est l'administrateur qui valide les codes.
import { createHash, randomBytes, randomInt, timingSafeEqual } from "node:crypto";
import type { Db } from "./db.ts";
import { apiError, parseJson, readBody } from "./http.ts";

const ALPHABET = "BCDFGHJKLMNPQRSTVWXZ";
const LIFETIME_SECONDS = 600;
const MAX_PENDING = 100;
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const SHA256 = /^[0-9a-f]{64}$/;

export const sha256 = (data: string | Buffer) => createHash("sha256").update(data).digest("hex");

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
      `SELECT installation_id, os_fingerprint, pseudo, approved, expires_at < now() AS expired
       FROM device_requests WHERE device_code_hash = $1 FOR UPDATE`,
      [hash],
    );
    const found = rows[0];
    if (!found || found.expired) return fail("expired_token");
    if (!found.approved) return fail("authorization_pending");
    const token = randomBytes(32).toString("base64url");
    await tx.query(
      "INSERT INTO machines (token_hash, installation_id, os_fingerprint, pseudo) VALUES ($1, $2, $3, $4)",
      [sha256(token), found.installation_id, found.os_fingerprint, found.pseudo],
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

export async function approve(db: Db, request: Request): Promise<Response> {
  const form = new URLSearchParams((await readBody(request, 4096))?.toString("utf8") ?? "");
  const reply = (status: number, text: string) =>
    new Response(text, { status, headers: { "Content-Type": "text/plain; charset=utf-8" } });
  if (!isAdmin(form.get("secret") ?? "")) return reply(403, "Secret refusé.");
  const code = (form.get("user_code") ?? "").trim().toUpperCase();
  const pseudo = (form.get("pseudo") ?? "").trim();
  if (!/^[A-Za-z0-9_-]{2,20}$/.test(pseudo)) {
    return reply(400, "Pseudo : 2 à 20 lettres, chiffres, - ou _.");
  }
  const { rows } = await db.query(
    "UPDATE device_requests SET approved = true, pseudo = $2 WHERE user_code = $1 AND expires_at > now() RETURNING 1",
    [code, pseudo],
  );
  return rows.length ? reply(200, "Machine validée.") : reply(404, "Code inconnu ou expiré.");
}
