// Connexion GitHub (OAuth, profil public seul) et sessions du site (AD-6).
// Aucun jeton GitHub n'est gardé ; ni le secret OAuth, ni `code`, ni `state`,
// ni le cookie de session ne sont journalisés ou renvoyés dans une réponse.
import { createHash, randomBytes, timingSafeEqual } from "node:crypto";
import type { Db } from "./db.ts";

export const sha256 = (data: string | Buffer) => createHash("sha256").update(data).digest("hex");

export const SESSION_COOKIE = "maxxer_session";
const OAUTH_COOKIE = "maxxer_oauth";
const OAUTH_PATH = "/api/v1/auth/github";
const SESSION_DAYS = 30;
const SOURCES = ["direct", "card", "challenge", "readme"] as const;
const FAILURE = "/connexion?echec=1";

export interface GithubUser {
  id: number;
  login: string;
}

/** Ce qu'on demande à GitHub ; remplacé par un faux dans les tests. */
export interface Github {
  /** Échange le `code` contre un jeton, qui ne doit pas quitter l'appelant. */
  exchange(code: string, redirectUri: string): Promise<string>;
  user(token: string): Promise<GithubUser>;
}

const HEADERS = { Accept: "application/json", "User-Agent": "maxxer" };

export const realGithub: Github = {
  async exchange(code, redirectUri) {
    const response = await fetch("https://github.com/login/oauth/access_token", {
      method: "POST",
      headers: { ...HEADERS, "Content-Type": "application/json" },
      body: JSON.stringify({
        client_id: process.env.MAXXER_GITHUB_CLIENT_ID,
        client_secret: process.env.MAXXER_GITHUB_CLIENT_SECRET,
        code,
        redirect_uri: redirectUri,
      }),
      signal: AbortSignal.timeout(10_000),
    });
    const body = response.ok ? await response.json() : null;
    if (typeof body?.access_token !== "string") throw new Error("échange refusé par GitHub");
    return body.access_token;
  },
  async user(token) {
    const response = await fetch("https://api.github.com/user", {
      headers: { ...HEADERS, Accept: "application/vnd.github+json", Authorization: `Bearer ${token}` },
      signal: AbortSignal.timeout(10_000),
    });
    if (!response.ok) throw new Error("profil GitHub illisible");
    const body = await response.json();
    return { id: body?.id, login: body?.login };
  },
};

/** Origine du site : `MAXXER_PUBLIC_URL`, à défaut celle de la requête (local). */
export function siteOrigin(request: Request): string {
  const configured = process.env.MAXXER_PUBLIC_URL;
  try {
    if (configured) return new URL(configured).origin;
  } catch {
    // Adresse mal écrite : on retombe sur celle de la requête.
  }
  return new URL(request.url).origin;
}

const secure = () => (process.env.MAXXER_PUBLIC_URL ?? "").startsWith("https:");

function cookie(name: string, value: string, maxAge: number, path = "/"): string {
  return `${name}=${value}; Path=${path}; Max-Age=${maxAge}; HttpOnly; SameSite=Lax${secure() ? "; Secure" : ""}`;
}

export function readCookie(header: string | null, name: string): string | undefined {
  for (const part of (header ?? "").split(";")) {
    const at = part.indexOf("=");
    if (at > 0 && part.slice(0, at).trim() === name) return part.slice(at + 1).trim();
  }
  return undefined;
}

export function redirectTo(location: string, cookies: string[] = []): Response {
  const headers = new Headers({ Location: location });
  for (const c of cookies) headers.append("Set-Cookie", c);
  return new Response(null, { status: 303, headers });
}

/** Les POST du site n'acceptent que leur propre origine (contre les formulaires d'autres sites). */
export function sameOrigin(request: Request): boolean {
  const origin = request.headers.get("origin");
  return origin !== null && origin === siteOrigin(request);
}

export const forbidden = () =>
  new Response("Requête refusée.", { status: 403, headers: { "Content-Type": "text/plain; charset=utf-8" } });

/** Chemin local où revenir ; tout le reste devient `/`. */
export function safeReturn(path: string | null | undefined, origin: string): string {
  if (typeof path !== "string" || !path.startsWith("/") || /[\\\u0000-\u001f\u007f]/.test(path)) return "/";
  try {
    const url = new URL(path, origin);
    return url.origin === origin ? `${url.pathname}${url.search}${url.hash}` : "/";
  } catch {
    return "/";
  }
}

/** Adresse de départ de la connexion, avec le chemin où revenir. */
export const loginPath = (back: string) => `${OAUTH_PATH}?retour=${encodeURIComponent(back)}`;

const callbackUri = (request: Request) => `${siteOrigin(request)}${OAUTH_PATH}/callback`;

/** GET : envoie chez GitHub avec un `state` gardé dans un cookie de dix minutes. */
export function startLogin(request: Request): Response {
  const clientId = process.env.MAXXER_GITHUB_CLIENT_ID;
  if (!clientId) return redirectTo(FAILURE);
  const query = new URL(request.url).searchParams;
  const wanted = query.get("source");
  const source = SOURCES.find((s) => s === wanted) ?? "direct";
  const back = safeReturn(query.get("retour"), siteOrigin(request));
  const state = randomBytes(32).toString("base64url");
  const pending = Buffer.from(JSON.stringify({ state, source, back })).toString("base64url");
  const authorize = new URL("https://github.com/login/oauth/authorize");
  authorize.searchParams.set("client_id", clientId);
  authorize.searchParams.set("redirect_uri", callbackUri(request));
  // Portée vide : profil public seulement.
  authorize.searchParams.set("scope", "");
  authorize.searchParams.set("state", state);
  authorize.searchParams.set("allow_signup", "true");
  return redirectTo(authorize.toString(), [cookie(OAUTH_COOKIE, pending, 600, OAUTH_PATH)]);
}

function readPending(request: Request): { state: string; source: string; back: string } | null {
  try {
    const raw = readCookie(request.headers.get("cookie"), OAUTH_COOKIE);
    const value = raw ? JSON.parse(Buffer.from(raw, "base64url").toString("utf8")) : null;
    return typeof value?.state === "string" && typeof value?.source === "string" && typeof value?.back === "string"
      ? value
      : null;
  } catch {
    return null;
  }
}

const sameSecret = (a: string, b: string) => timingSafeEqual(Buffer.from(sha256(a)), Buffer.from(sha256(b)));

/** GET : retour de GitHub. Crée ou met à jour le joueur, puis ouvre une session. */
export async function callback(db: Db, request: Request, github: Github = realGithub): Promise<Response> {
  // Le cookie du départ ne sert qu'une fois, succès ou échec.
  const spent = cookie(OAUTH_COOKIE, "", 0, OAUTH_PATH);
  const fail = () => redirectTo(FAILURE, [spent]);
  const query = new URL(request.url).searchParams;
  const pending = readPending(request);
  const code = query.get("code");
  const state = query.get("state");
  if (query.has("error") || !code || !state || !pending || !sameSecret(state, pending.state)) return fail();

  let user: GithubUser;
  try {
    const token = await github.exchange(code, callbackUri(request));
    user = await github.user(token);
  } catch {
    return fail();
  }
  if (!Number.isSafeInteger(user?.id) || user.id <= 0 || !/^[A-Za-z0-9-]{1,39}$/.test(user?.login ?? "")) {
    return fail();
  }
  const source = SOURCES.find((s) => s === pending.source) ?? "direct";
  const presented = readCookie(request.headers.get("cookie"), SESSION_COOKIE);
  const token = randomBytes(32).toString("base64url");
  try {
    await db.transaction(async (tx) => {
      // Pas de fixation : la session présentée, s'il y en a une, disparaît.
      if (presented) await tx.query("DELETE FROM sessions WHERE token_hash = $1", [sha256(presented)]);
      await tx.query("DELETE FROM sessions WHERE expires_at < now()");
      // Un autre joueur garde encore ce nom, à la casse près (il en a changé sur GitHub) : il le libère.
      await tx.query(
        "UPDATE players SET pseudo = 'github-' || github_id WHERE lower(pseudo) = lower($1) AND github_id <> $2",
        [user.login, user.id],
      );
      const { rows } = await tx.query(
        `INSERT INTO players (github_id, pseudo, source) VALUES ($1, $2, $3)
         ON CONFLICT (github_id) DO UPDATE SET pseudo = excluded.pseudo RETURNING id`,
        [user.id, user.login, source],
      );
      await tx.query(
        "INSERT INTO sessions (token_hash, player_id, expires_at) VALUES ($1, $2, now() + make_interval(days => $3))",
        [sha256(token), rows[0].id, SESSION_DAYS],
      );
    });
  } catch {
    return fail();
  }
  const back = safeReturn(pending.back, siteOrigin(request));
  return redirectTo(back, [spent, cookie(SESSION_COOKIE, token, SESSION_DAYS * 86_400)]);
}

export interface SessionPlayer {
  id: string;
  pseudo: string;
  created_at: Date;
}

/** Joueur d'un jeton de session, ou `null`. */
export async function playerFromToken(db: Db, token: string | undefined): Promise<SessionPlayer | null> {
  if (!token) return null;
  const { rows } = await db.query<SessionPlayer>(
    `SELECT p.id::text AS id, p.pseudo, p.created_at FROM sessions s JOIN players p ON p.id = s.player_id
     WHERE s.token_hash = $1 AND s.expires_at > now()`,
    [sha256(token)],
  );
  return rows[0] ?? null;
}

export const currentPlayer = (db: Db, request: Request) =>
  playerFromToken(db, readCookie(request.headers.get("cookie"), SESSION_COOKIE));

export const clearSession = () => cookie(SESSION_COOKIE, "", 0);

/** POST : ferme la session présentée. */
export async function logout(db: Db, request: Request): Promise<Response> {
  if (!sameOrigin(request)) return forbidden();
  const token = readCookie(request.headers.get("cookie"), SESSION_COOKIE);
  if (token) await db.query("DELETE FROM sessions WHERE token_hash = $1", [sha256(token)]);
  return redirectTo("/", [clearSession()]);
}
