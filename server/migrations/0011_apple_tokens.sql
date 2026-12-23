-- Apple's refresh tokens (SPEC-SHARING-ACCOUNTS R10a), kept only to revoke BlokDust's access.
-- A token belongs to the Apple identity with its subject. Once that identity is gone, the token is
-- owed a revocation, so removing the identity needs no second write and nothing else can miss it.
CREATE TABLE IF NOT EXISTS apple_tokens (
  token     TEXT PRIMARY KEY,
  client_id TEXT NOT NULL,                   -- the id it was issued to: the website's or the app's
  subject   TEXT NOT NULL,                   -- identities.subject; not a foreign key on purpose
  created   INTEGER NOT NULL,
  tries     INTEGER NOT NULL DEFAULT 0,
  tried     INTEGER NOT NULL DEFAULT 0       -- when revoking was last tried: the oldest goes first
);
CREATE INDEX IF NOT EXISTS apple_tokens_subject ON apple_tokens(subject);
