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

export async function leaderboard(db: Db): Promise<Player[]> {
  // Open : un signal fort, ou deux signaux faibles de types différents.
  const { rows } = await db.query(`
    WITH flagged AS (
      SELECT player FROM signals WHERE cleared_at IS NULL GROUP BY player
      HAVING bool_or(strong) OR count(DISTINCT type) >= 2
    )
    SELECT s.player, sum(s.piloted_tokens) AS tokens, sum(s.human_messages) AS messages,
           bool_or(f.player IS NOT NULL) AS open
    FROM scores s LEFT JOIN flagged f USING (player)
    GROUP BY s.player
    ORDER BY tokens DESC, s.player`);
  const split = await db.query(`
    SELECT player, tool, sum(piloted_tokens) AS tokens FROM scores
    GROUP BY player, tool HAVING sum(piloted_tokens) > 0
    ORDER BY tokens DESC, tool`);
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
