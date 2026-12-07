ALTER TABLE machine_days ADD COLUMN IF NOT EXISTS active_hours integer NOT NULL DEFAULT 0;
ALTER TABLE machine_days ADD COLUMN IF NOT EXISTS quick_gaps bigint NOT NULL DEFAULT 0;
ALTER TABLE machine_days ADD COLUMN IF NOT EXISTS total_gaps bigint NOT NULL DEFAULT 0;
ALTER TABLE fingerprints ADD COLUMN IF NOT EXISTS seen_at timestamptz NOT NULL DEFAULT now();

-- Scores matérialisés (AD-27), reconstruits depuis les machine-jours.
CREATE TABLE IF NOT EXISTS scores (
  player          text NOT NULL,
  day             date NOT NULL,
  tool            text NOT NULL,
  raw_tokens      bigint NOT NULL,
  human_messages  bigint NOT NULL,
  piloted_tokens  bigint NOT NULL,
  formula_version integer NOT NULL,
  PRIMARY KEY (player, day, tool)
);

-- Un signal levé par un humain (cleared_at) ne revient pas pour le même jour.
-- Le jour 1970-01-01 désigne un signal qui ne porte pas sur un jour précis.
CREATE TABLE IF NOT EXISTS signals (
  player     text NOT NULL,
  type       text NOT NULL,
  day        date NOT NULL DEFAULT '1970-01-01',
  strong     boolean NOT NULL,
  raised_at  timestamptz NOT NULL DEFAULT now(),
  cleared_at timestamptz,
  PRIMARY KEY (player, type, day)
);
