-- Demandes de connexion en attente (flux d'appareil). Aucun code ni jeton en clair.
CREATE TABLE IF NOT EXISTS device_requests (
  device_code_hash text PRIMARY KEY,
  user_code        text NOT NULL UNIQUE,
  installation_id  uuid NOT NULL,
  os_fingerprint   text NOT NULL,
  approved         boolean NOT NULL DEFAULT false,
  expires_at       timestamptz NOT NULL
);

CREATE TABLE IF NOT EXISTS machines (
  id              bigserial PRIMARY KEY,
  token_hash      text NOT NULL UNIQUE,
  installation_id uuid NOT NULL,
  os_fingerprint  text NOT NULL,
  next_seq        bigint NOT NULL DEFAULT 1,
  last_hash       text,
  revoked         boolean NOT NULL DEFAULT false,
  created_at      timestamptz NOT NULL DEFAULT now()
);

-- Envois en ajout seul (AD-4) : octets reçus tels quels.
CREATE TABLE IF NOT EXISTS reports (
  machine_id  bigint NOT NULL REFERENCES machines ON DELETE CASCADE,
  seq         bigint NOT NULL,
  hash        text NOT NULL,
  body        text NOT NULL,
  received_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (machine_id, seq)
);

CREATE TABLE IF NOT EXISTS machine_days (
  machine_id         bigint NOT NULL REFERENCES machines ON DELETE CASCADE,
  day                date NOT NULL,
  tool               text NOT NULL,
  human_messages     bigint NOT NULL,
  assistant_messages bigint NOT NULL,
  subagent_messages  bigint NOT NULL,
  PRIMARY KEY (machine_id, day, tool)
);

CREATE TABLE IF NOT EXISTS machine_day_models (
  machine_id         bigint NOT NULL REFERENCES machines ON DELETE CASCADE,
  day                date NOT NULL,
  tool               text NOT NULL,
  model              text NOT NULL,
  input_tokens       bigint NOT NULL,
  output_tokens      bigint NOT NULL,
  cache_read_tokens  bigint NOT NULL,
  cache_write_tokens bigint NOT NULL,
  reasoning_tokens   bigint NOT NULL,
  assistant_messages bigint NOT NULL,
  PRIMARY KEY (machine_id, day, tool, model)
);

-- Empreintes par machine : permet de repérer plus tard les doublons entre machines.
CREATE TABLE IF NOT EXISTS fingerprints (
  fingerprint text NOT NULL,
  machine_id  bigint NOT NULL REFERENCES machines ON DELETE CASCADE,
  PRIMARY KEY (fingerprint, machine_id)
);
