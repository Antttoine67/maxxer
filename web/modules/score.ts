// Tokens pilotés (AD-24) et signaux (AD-25), recalculés depuis les machine-jours.
import type { Db, Query } from "./db.ts";

/** Public et versionné : en changer recalcule tout. */
export const FORMULA = { version: 1, quota: 200_000, divisor: 10 };

/** Privés (AD-8) : lus dans MAXXER_SIGNALS, jamais écrits dans le dépôt. */
export interface Thresholds {
  maxDailyTokens: number;
  sharedShare: number;
  sharedMinimum: number;
  restHours: number;
  restDays: number;
  quickShare: number;
  quickMinimum: number;
}

export function thresholds(): Thresholds | null {
  try {
    const t = JSON.parse(process.env.MAXXER_SIGNALS ?? "");
    const keys = ["maxDailyTokens", "sharedShare", "sharedMinimum", "restHours", "restDays", "quickShare", "quickMinimum"];
    return keys.every((k) => Number.isFinite(t[k])) ? t : null;
  } catch {
    return null;
  }
}

// Joueur et jour d'inscription (AD-28) : la création du joueur.
const JOINED = `
  joined AS (
    SELECT id AS player, (created_at AT TIME ZONE 'UTC')::date AS since FROM players
  )`;

// Une machine reconnectée ou réinstallée renvoie les mêmes jours : maximum, pas
// somme. Les jours futurs sont ignorés. Les jours d'avant l'inscription sont gardés
// pour le profil, marqués `after_signup = false` : ni classés ni signalés (INV-5).
const DAYS = `${JOINED},
  per_model AS (
    -- L'usage Cursor vient du compte, pas de la machine : jamais sommé.
    SELECT j.player, CASE WHEN d.tool = 'cursor' THEN '' ELSE m.os_fingerprint END AS os_fingerprint,
           d.day, d.tool, d.model, d.day >= j.since AS after_signup,
           max(d.input_tokens + d.output_tokens + d.cache_write_tokens) AS tokens
    FROM machine_day_models d JOIN machines m ON m.id = d.machine_id
    JOIN joined j ON j.player = m.player_id AND d.day <= (now() AT TIME ZONE 'UTC')::date + 1
    WHERE NOT m.revoked
    GROUP BY 1, 2, 3, 4, 5, 6
  ),
  per_installation AS (
    SELECT j.player, m.os_fingerprint, d.day, d.tool, d.day >= j.since AS after_signup,
           max(d.human_messages) AS messages, max(d.active_hours) AS active_hours,
           max(d.quick_gaps) AS quick_gaps, max(d.total_gaps) AS total_gaps
    FROM machine_days d JOIN machines m ON m.id = d.machine_id
    JOIN joined j ON j.player = m.player_id AND d.day <= (now() AT TIME ZONE 'UTC')::date + 1
    WHERE NOT m.revoked
    GROUP BY 1, 2, 3, 4, 5
  ),
  tokens AS (
    -- Borne : un envoi absurde ne doit pas faire déborder le recalcul de tous.
    SELECT player, day, tool, after_signup, least(sum(tokens), 1000000000000000) AS tokens FROM per_model GROUP BY 1, 2, 3, 4
  ),
  days AS (
    SELECT i.player, i.day, i.tool, i.after_signup, coalesce(max(t.tokens), 0) AS tokens, sum(i.messages) AS messages,
           max(i.active_hours) AS active_hours, sum(i.quick_gaps) AS quick_gaps, sum(i.total_gaps) AS total_gaps
    FROM per_installation i LEFT JOIN tokens t USING (player, day, tool, after_signup)
    GROUP BY 1, 2, 3, 4
  )`;

export async function recompute(db: Db, limits = thresholds()): Promise<void> {
  await db.transaction(async (tx) => {
    // Deux recalculs simultanés se suivent au lieu de se heurter.
    await tx.query("LOCK TABLE scores IN EXCLUSIVE MODE");
    await tx.query("DELETE FROM scores");
    await tx.query(
      `WITH ${DAYS}
       INSERT INTO scores (player_id, day, tool, raw_tokens, human_messages, piloted_tokens, formula_version, after_signup)
       SELECT player, day, tool, tokens, messages,
              least(tokens, messages * $1::bigint) + div(greatest(tokens - messages * $1::bigint, 0), $2::bigint),
              $3::integer, after_signup
       FROM days`,
      [FORMULA.quota, FORMULA.divisor, FORMULA.version],
    );
    if (limits) await raise(tx, limits);
  });
}

// Seuls les jours d'après l'inscription lèvent un signal, sauf `shared_fingerprints` :
// une empreinte ne porte pas de jour, et une copie reste une preuve de partage.
async function raise(tx: Query, t: Thresholds): Promise<void> {
  const insert = "INSERT INTO signals (player_id, type, day, strong)";
  const once = "ON CONFLICT DO NOTHING";
  await tx.query(
    `${insert} SELECT DISTINCT player_id, 'impossible_volume', day, true FROM scores WHERE after_signup AND raw_tokens > $1 ${once}`,
    [t.maxDailyTokens],
  );
  // Le premier joueur à envoyer une empreinte en est réputé l'auteur. Après une
  // levée, seules les copies reçues depuis comptent à nouveau.
  await tx.query(
    `WITH mine AS (
       SELECT m.player_id AS player, f.fingerprint, min(f.seen_at) AS seen
       FROM fingerprints f JOIN machines m ON m.id = f.machine_id
       GROUP BY 1, 2
     ),
     ranked AS (
       SELECT player, seen, row_number() OVER (PARTITION BY fingerprint ORDER BY seen, player) > 1 AS copied FROM mine
     ),
     fresh AS (
       SELECT r.player, r.copied AND r.seen > coalesce(s.cleared_at, '-infinity') AS copied
       FROM ranked r LEFT JOIN signals s ON s.player_id = r.player AND s.type = 'shared_fingerprints'
     )
     ${insert}
     SELECT player, 'shared_fingerprints', '1970-01-01', true FROM fresh GROUP BY player
     HAVING count(*) FILTER (WHERE copied) >= $1 AND count(*) FILTER (WHERE copied) >= $2::numeric * count(*)
     ON CONFLICT (player_id, type, day) DO UPDATE SET cleared_at = NULL`,
    [t.sharedMinimum, t.sharedShare],
  );
  // `restDays` jours consécutifs, chacun actif au moins `restHours` heures.
  await tx.query(
    `WITH ${DAYS},
     long AS (SELECT DISTINCT player, day FROM days WHERE after_signup AND active_hours >= $1),
     runs AS (
       SELECT player, day, day - (row_number() OVER (PARTITION BY player ORDER BY day))::integer AS run FROM long
     )
     ${insert}
     SELECT player, 'no_rest', min(day), false FROM runs GROUP BY player, run HAVING count(*) >= $2 ${once}`,
    [t.restHours, t.restDays],
  );
  await tx.query(
    `WITH ${DAYS}
     ${insert}
     SELECT DISTINCT player, 'machine_rhythm', day, false FROM days
     WHERE after_signup AND total_gaps >= $1 AND quick_gaps >= $2::numeric * total_gaps ${once}`,
    [t.quickMinimum, t.quickShare],
  );
}

export interface Signal {
  /** Pseudo du joueur. */
  player: string;
  type: string;
  day: string;
  strong: boolean;
}

export async function openSignals(db: Db): Promise<Signal[]> {
  const { rows } = await db.query<Signal>(
    `SELECT p.pseudo AS player, s.type, s.day::text AS day, s.strong
     FROM signals s JOIN players p ON p.id = s.player_id WHERE s.cleared_at IS NULL
     ORDER BY p.pseudo, s.type, s.day`,
  );
  return rows;
}

/** Lève les signaux d'un type pour le joueur dont on donne le pseudo. */
export async function clearSignals(db: Db, pseudo: string, type: string): Promise<number> {
  const { rows } = await db.query(
    `UPDATE signals SET cleared_at = now()
     WHERE player_id = (SELECT id FROM players WHERE pseudo = $1) AND type = $2 AND cleared_at IS NULL RETURNING 1`,
    [pseudo, type],
  );
  return rows.length;
}
