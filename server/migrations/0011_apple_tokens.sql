-- Apple's refresh tokens (SPEC-SHARING-ACCOUNTS R10a), kept only to revoke BlokDust's access when the
-- account goes. `owed` is when that happened: the row then belongs to nobody and goes once Apple agrees.
CREATE TABLE IF NOT EXISTS apple_tokens (
  token     TEXT PRIMARY KEY,
  client_id TEXT NOT NULL,                   -- the id it was issued to: the website's or the app's
  user_id   TEXT REFERENCES users(id),
  created   INTEGER NOT NULL,
  owed      INTEGER
);
CREATE INDEX IF NOT EXISTS apple_tokens_user ON apple_tokens(user_id);
CREATE INDEX IF NOT EXISTS apple_tokens_owed ON apple_tokens(owed) WHERE owed IS NOT NULL;
