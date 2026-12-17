// Classement en tokens pilotés, séparé en Ranked et Open (AD-26).
import type { Db } from "./db.ts";

export interface Player {
  pseudo: string;
  tokens: number;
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

export async function leaderboard(db: Db, filter: Filter = {}): Promise<Player[]> {
  const params = [filter.days ?? null, filter.tool ?? null];
  const where = `($1::integer IS NULL OR day > (now() AT TIME ZONE 'UTC')::date - $1::integer)
      AND ($2::text IS NULL OR tool = $2)`;
  // Open : un signal fort, ou deux signaux faibles de types différents.
  const { rows } = await db.query(`
    WITH flagged AS (
      SELECT player_id FROM signals WHERE cleared_at IS NULL GROUP BY player_id
      HAVING bool_or(strong) OR count(DISTINCT type) >= 2
    )
    SELECT p.pseudo AS player, sum(s.piloted_tokens) AS tokens, sum(s.human_messages) AS messages,
           bool_or(f.player_id IS NOT NULL) AS open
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
     WHERE s.day > (now() AT TIME ZONE 'UTC')::date - $1::integer AND s.day <= (now() AT TIME ZONE 'UTC')::date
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
