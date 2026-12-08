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
      SELECT player FROM signals WHERE cleared_at IS NULL GROUP BY player
      HAVING bool_or(strong) OR count(DISTINCT type) >= 2
    )
    SELECT s.player, sum(s.piloted_tokens) AS tokens, sum(s.human_messages) AS messages,
           bool_or(f.player IS NOT NULL) AS open
    FROM (SELECT * FROM scores WHERE ${where}) s LEFT JOIN flagged f USING (player)
    GROUP BY s.player
    ORDER BY tokens DESC, s.player`, params);
  const split = await db.query(`
    SELECT player, tool, sum(piloted_tokens) AS tokens FROM scores WHERE ${where}
    GROUP BY player, tool HAVING sum(piloted_tokens) > 0
    ORDER BY tokens DESC, tool`, params);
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
    `SELECT player, ((now() AT TIME ZONE 'UTC')::date - day) AS age, sum(piloted_tokens) AS tokens
     FROM scores
     WHERE day > (now() AT TIME ZONE 'UTC')::date - $1::integer AND day <= (now() AT TIME ZONE 'UTC')::date
       AND ($2::text IS NULL OR tool = $2)
     GROUP BY player, age`,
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
