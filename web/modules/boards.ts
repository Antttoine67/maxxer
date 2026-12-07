// Classement provisoire : entrée + sortie + écriture de cache, des jours depuis
// l'inscription (INV-5). La formule des « tokens pilotés » reste à définir.
import type { Db } from "./db.ts";

export interface Player {
  pseudo: string;
  tokens: number;
  messages: number;
}

export async function leaderboard(db: Db): Promise<Player[]> {
  // Une installation reconnectée renvoie les mêmes jours : maximum, pas somme.
  const { rows } = await db.query(`
    WITH joined AS (
      SELECT pseudo, min((created_at AT TIME ZONE 'UTC')::date) AS since
      FROM machines WHERE pseudo IS NOT NULL GROUP BY pseudo
    ),
    per_day AS (
      SELECT m.pseudo, m.installation_id, d.day, d.tool, d.model,
             max(d.input_tokens + d.output_tokens + d.cache_write_tokens) AS tokens
      FROM machine_day_models d JOIN machines m ON m.id = d.machine_id
      JOIN joined j ON j.pseudo = m.pseudo AND d.day >= j.since
      WHERE NOT m.revoked
      GROUP BY 1, 2, 3, 4, 5
    ),
    human AS (
      SELECT pseudo, sum(n) AS messages FROM (
        SELECT m.pseudo, max(d.human_messages) AS n
        FROM machine_days d JOIN machines m ON m.id = d.machine_id
        JOIN joined j ON j.pseudo = m.pseudo AND d.day >= j.since
        WHERE NOT m.revoked
        GROUP BY m.pseudo, m.installation_id, d.day, d.tool
      ) x GROUP BY pseudo
    )
    SELECT p.pseudo, sum(p.tokens) AS tokens, coalesce(h.messages, 0) AS messages
    FROM per_day p LEFT JOIN human h ON h.pseudo = p.pseudo
    GROUP BY p.pseudo, h.messages
    ORDER BY tokens DESC, p.pseudo
    LIMIT 100`);
  return rows.map((r) => ({ pseudo: r.pseudo, tokens: Number(r.tokens), messages: Number(r.messages) }));
}

export const DIVISIONS = ["Diamant", "Platine", "Or", "Argent", "Bronze"] as const;

/** Par percentile : 5 %, 15 %, 35 %, 65 %, puis le reste (seuils provisoires). */
export function division(index: number, total: number): (typeof DIVISIONS)[number] {
  const percentile = index / total;
  const limits = [0.05, 0.15, 0.35, 0.65, 1];
  return DIVISIONS[limits.findIndex((limit) => percentile < limit)];
}
