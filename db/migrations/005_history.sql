-- Jours d'avant l'inscription (INV-5) : gardés pour le profil, jamais classés.
-- `false` par défaut : une écriture qui oublie la colonne cache l'usage au lieu de le classer à tort.
-- Les lignes existantes sont réécrites par le recalcul de démarrage.
ALTER TABLE scores ADD COLUMN IF NOT EXISTS after_signup boolean NOT NULL DEFAULT false;

-- `falling_totals` levés sur un jour d'avant l'inscription par l'ancien contrôle : supprimés (rien si aucun).
DELETE FROM signals s USING players p
WHERE s.player_id = p.id AND s.type = 'falling_totals' AND s.day < (p.created_at AT TIME ZONE 'UTC')::date;
