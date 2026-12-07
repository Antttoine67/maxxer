-- Pseudo choisi à la validation, en attendant la connexion GitHub.
ALTER TABLE device_requests ADD COLUMN IF NOT EXISTS pseudo text;
ALTER TABLE machines ADD COLUMN IF NOT EXISTS pseudo text;
