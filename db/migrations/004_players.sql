-- Joueurs identifiés par leur identifiant numérique GitHub, sessions du site.
CREATE TABLE IF NOT EXISTS players (
  id         bigserial PRIMARY KEY,
  github_id  bigint NOT NULL UNIQUE,
  -- Nom GitHub actuel, mis à jour à chaque connexion.
  pseudo     text NOT NULL UNIQUE,
  -- Posée à la création seulement (OKR-2).
  source     text NOT NULL DEFAULT 'direct' CHECK (source IN ('direct', 'card', 'challenge', 'readme')),
  created_at timestamptz NOT NULL DEFAULT now()
);

-- Jeton de session haché (SHA-256) ; le jeton lui-même n'est que dans le cookie.
CREATE TABLE IF NOT EXISTS sessions (
  token_hash text PRIMARY KEY,
  player_id  bigint NOT NULL REFERENCES players ON DELETE CASCADE,
  expires_at timestamptz NOT NULL
);

-- Conversion du pseudo libre vers le joueur : une seule fois, tant que l'ancienne
-- colonne existe. Les données d'avant sont des essais (décision du 2026-12-17).
DO $$ BEGIN
  IF EXISTS (SELECT 1 FROM information_schema.columns
             WHERE table_schema = current_schema() AND table_name = 'scores' AND column_name = 'player') THEN
    DELETE FROM machines;
    DELETE FROM device_requests;
    DELETE FROM scores;
    DELETE FROM signals;
    ALTER TABLE scores DROP COLUMN player,
      ADD COLUMN player_id bigint NOT NULL REFERENCES players ON DELETE CASCADE;
    ALTER TABLE signals DROP COLUMN player,
      ADD COLUMN player_id bigint NOT NULL REFERENCES players ON DELETE CASCADE;
    ALTER TABLE machines ADD COLUMN player_id bigint NOT NULL REFERENCES players ON DELETE CASCADE;
    -- Vide tant que le code n'est pas validé.
    ALTER TABLE device_requests ADD COLUMN player_id bigint REFERENCES players ON DELETE CASCADE;
  END IF;
END $$;

ALTER TABLE machines DROP COLUMN IF EXISTS pseudo;
ALTER TABLE device_requests DROP COLUMN IF EXISTS pseudo;

-- Les noms GitHub ne distinguent pas la casse : `Bob` et `bob` sont le même nom.
CREATE UNIQUE INDEX IF NOT EXISTS players_pseudo_lower ON players (lower(pseudo));

-- Remplacent les clés primaires tombées avec `player` ; servent aux ON CONFLICT.
CREATE UNIQUE INDEX IF NOT EXISTS scores_player_day_tool ON scores (player_id, day, tool);
CREATE UNIQUE INDEX IF NOT EXISTS signals_player_type_day ON signals (player_id, type, day);
CREATE INDEX IF NOT EXISTS machines_player ON machines (player_id);
