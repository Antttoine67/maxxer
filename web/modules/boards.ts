// Classement en tokens pilotés, séparé en Ranked et Open (AD-26), profils et histogramme public.
import type { Db } from "./db.ts";
import { FORMULA } from "./score.ts";

export interface Player {
  pseudo: string;
  /** Tokens pilotés. */
  tokens: number;
  /** Tokens bruts. */
  raw: number;
  messages: number;
  open: boolean;
  /** Points par outil, du plus gros au plus petit, sans les outils à zéro. */
  tools: ToolPoints[];
}

export interface ToolPoints {
  tool: string;
  tokens: number;
}

/** Restreint le classement à une période (en jours, UTC) ou à un outil. */
export interface Filter {
  days?: number;
  tool?: string;
}

const TODAY = "(now() AT TIME ZONE 'UTC')::date";
/** Les `days` derniers jours UTC, aujourd'hui compris : le filtre de période du classement et la fenêtre de l'histogramme. */
const within = (days: string) => `(day > ${TODAY} - ${days}::integer AND day <= ${TODAY})`;

// Open : un signal fort, ou deux signaux faibles de types différents.
const FLAGGED = `
  flagged AS (
    SELECT player_id FROM signals WHERE cleared_at IS NULL GROUP BY player_id
    HAVING bool_or(strong) OR count(DISTINCT type) >= 2
  )`;

export async function leaderboard(db: Db, filter: Filter = {}): Promise<Player[]> {
  const params = [filter.days ?? null, filter.tool ?? null];
  // Seul l'usage d'après l'inscription est classé (INV-5).
  const where = `after_signup AND ($1::integer IS NULL OR ${within("$1")})
      AND ($2::text IS NULL OR tool = $2)`;
  const { rows } = await db.query(`
    WITH ${FLAGGED}
    SELECT p.pseudo AS player, sum(s.piloted_tokens) AS tokens, sum(s.raw_tokens) AS raw,
           sum(s.human_messages) AS messages, bool_or(f.player_id IS NOT NULL) AS open
    FROM (SELECT * FROM scores WHERE ${where}) s JOIN players p ON p.id = s.player_id
    LEFT JOIN flagged f ON f.player_id = s.player_id
    GROUP BY p.id, p.pseudo
    ORDER BY tokens DESC, p.pseudo`, params);
  const split = await db.query(`
    SELECT p.pseudo AS player, s.tool, sum(s.piloted_tokens) AS tokens
    FROM (SELECT * FROM scores WHERE ${where}) s JOIN players p ON p.id = s.player_id
    GROUP BY p.pseudo, s.tool HAVING sum(s.piloted_tokens) > 0
    ORDER BY tokens DESC, s.tool`, params);
  const tools = new Map<string, ToolPoints[]>();
  for (const r of split.rows) {
    const list = tools.get(r.player) ?? [];
    list.push({ tool: r.tool, tokens: Number(r.tokens) });
    tools.set(r.player, list);
  }
  return rows.map((r) => ({
    pseudo: r.player,
    tokens: Number(r.tokens),
    raw: Number(r.raw),
    messages: Number(r.messages),
    open: r.open,
    tools: tools.get(r.player) ?? [],
  }));
}

export const DIVISIONS = ["Diamant", "Platine", "Or", "Argent", "Bronze"] as const;

/** Par percentile : 5 %, 15 %, 35 %, 65 %, puis le reste (seuils provisoires). */
export function division(index: number, total: number): (typeof DIVISIONS)[number] {
  const percentile = index / total;
  const limits = [0.05, 0.15, 0.35, 0.65, 1];
  return DIVISIONS[limits.findIndex((limit) => percentile < limit)];
}

/** Points par jour de chaque joueur sur les `days` derniers jours (UTC), du plus ancien au plus récent. */
export async function activity(db: Db, days: number, tool?: string): Promise<Map<string, number[]>> {
  const { rows } = await db.query(
    `SELECT p.pseudo AS player, ((now() AT TIME ZONE 'UTC')::date - s.day) AS age, sum(s.piloted_tokens) AS tokens
     FROM scores s JOIN players p ON p.id = s.player_id
     WHERE s.after_signup AND s.day > (now() AT TIME ZONE 'UTC')::date - $1::integer AND s.day <= (now() AT TIME ZONE 'UTC')::date
       AND ($2::text IS NULL OR s.tool = $2)
     GROUP BY p.pseudo, age`,
    [days, tool ?? null],
  );
  const series = new Map<string, number[]>();
  for (const r of rows) {
    const list = series.get(r.player) ?? Array(days).fill(0);
    list[days - 1 - Number(r.age)] = Number(r.tokens);
    series.set(r.player, list);
  }
  return series;
}

/** Usage d'avant l'inscription : déclaré, non vérifié, jamais classé (INV-5). */
export interface History {
  tokens: number;
  raw: number;
  days: number;
}

export type Standing =
  | { kind: "ranked"; rank: number; of: number; division: (typeof DIVISIONS)[number]; above?: Player }
  | { kind: "open" }
  | { kind: "unranked" };

export interface Profile {
  /** Pseudo exact, à la casse près. */
  pseudo: string;
  /** Usage classé, ou `null` s'il n'y en a pas encore. */
  player: Player | null;
  standing: Standing;
  history: History;
}

/** Profil public, pseudo cherché sans casse ; `null` si le joueur est inconnu ou n'a encore rien envoyé. */
export async function profile(db: Db, pseudo: string): Promise<Profile | null> {
  const { rows } = await db.query(
    `SELECT p.pseudo, count(s.player_id) AS lines,
            coalesce(sum(s.piloted_tokens) FILTER (WHERE NOT s.after_signup), 0) AS tokens,
            coalesce(sum(s.raw_tokens) FILTER (WHERE NOT s.after_signup), 0) AS raw,
            count(DISTINCT s.day) FILTER (WHERE NOT s.after_signup) AS days
     FROM players p LEFT JOIN scores s ON s.player_id = p.id
     WHERE lower(p.pseudo) = lower($1)
     GROUP BY p.id, p.pseudo`,
    [pseudo],
  );
  const row = rows[0];
  // Un inscrit sans usage est introuvable, comme un inconnu : la page n'énumère pas les comptes.
  if (!row || Number(row.lines) === 0) return null;
  const history = { tokens: Number(row.tokens), raw: Number(row.raw), days: Number(row.days) };

  // Rang et division comme sur la page d'accueil : classement général, joueurs Ranked seulement.
  const all = await leaderboard(db);
  const player = all.find((p) => p.pseudo === row.pseudo) ?? null;
  let standing: Standing = { kind: "unranked" };
  if (player?.open) standing = { kind: "open" };
  else if (player) {
    const ranked = all.filter((p) => !p.open);
    const index = ranked.indexOf(player);
    standing = { kind: "ranked", rank: index + 1, of: ranked.length, division: division(index, ranked.length), above: ranked[index - 1] };
  }
  return { pseudo: row.pseudo, player, standing, history };
}

/** Fenêtre de l'histogramme public, en jours UTC (décision du 2026-12-17). */
export const HISTOGRAM_DAYS = 30;

/** Bornes basses des cases : 0, puis 1-2-5 de 10⁰ à 10¹⁴, puis 10¹⁵ (47 cases). */
export const HISTOGRAM_BINS: number[] = [
  0,
  ...Array.from({ length: 15 }, (_, e) => [1, 2, 5].map((m) => m * 10 ** e)).flat(),
  10 ** 15,
];

export interface Histogram {
  schema_version: 1;
  generated_at: string;
  period_days: number;
  formula: typeof FORMULA;
  players: number;
  bins: { min: number; count: number }[];
}

/**
 * Distribution anonyme des tokens pilotés Ranked sur la fenêtre (contrat
 * `contracts/histogramme.v1.schema.json`) : ni pseudo, ni identifiant, ni date d'un joueur.
 */
export async function histogram(db: Db): Promise<Histogram> {
  // Sommes et cases en `numeric` : un total au-delà de 2^53 reste exact.
  const { rows } = await db.query(
    `WITH ${FLAGGED},
     totals AS (
       SELECT s.player_id, sum(s.piloted_tokens) AS total
       FROM scores s LEFT JOIN flagged f ON f.player_id = s.player_id
       WHERE s.after_signup AND ${within("$1")} AND f.player_id IS NULL
       GROUP BY s.player_id
     ),
     bins AS (SELECT unnest($2::numeric[]) AS min),
     placed AS (SELECT (SELECT max(b.min) FROM bins b WHERE b.min <= t.total) AS min FROM totals t)
     SELECT b.min::text AS min, count(p.min) AS count,
            to_char(now() AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"') AS at
     FROM bins b LEFT JOIN placed p ON p.min = b.min
     GROUP BY b.min`,
    [HISTOGRAM_DAYS, HISTOGRAM_BINS],
  );
  const counts = new Map(rows.map((r) => [r.min as string, Number(r.count)]));
  const bins = HISTOGRAM_BINS.map((min) => ({ min, count: counts.get(String(min)) ?? 0 }));
  return {
    schema_version: 1,
    // Heure du calcul : sa date est le dernier jour de la fenêtre.
    generated_at: rows[0].at,
    period_days: HISTOGRAM_DAYS,
    formula: { ...FORMULA },
    players: bins.reduce((sum, b) => sum + b.count, 0),
    bins,
  };
}

const HISTOGRAM_CACHE_MS = 5 * 60_000;
let cached: { at: number; body: string } | null = null;

/**
 * Réponse de `GET /api/v1/histogram`, gardée 5 minutes en mémoire. Le `max-age` est le
 * temps qui reste au cache : un compte supprimé en sort en 5 minutes au plus (INV-8).
 */
export async function histogramResponse(db: Db, now = Date.now()): Promise<Response> {
  if (!cached || now < cached.at || now - cached.at >= HISTOGRAM_CACHE_MS) {
    cached = { at: now, body: JSON.stringify(await histogram(db)) };
  }
  const left = Math.max(0, Math.floor((cached.at + HISTOGRAM_CACHE_MS - now) / 1000));
  return new Response(cached.body, {
    headers: { "Content-Type": "application/json", "Cache-Control": `public, max-age=${left}` },
  });
}
