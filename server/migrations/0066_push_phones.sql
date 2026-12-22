-- The phones that receive the notifications: one per device session, gone with it (signed out,
-- revoked, password changed). `key` (encrypted, see `crypto`) is the phone's own: what is sent is
-- encrypted with it, the relay only passes it on. `ref` tells the phone which server speaks.
CREATE TABLE push_phones (
    session_id   INTEGER PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE,
    ref          TEXT    NOT NULL UNIQUE,
    platform     TEXT    NOT NULL,
    token        TEXT    NOT NULL UNIQUE,
    key          TEXT    NOT NULL,
    -- Switched off by an administrator, or on the phone; it stays registered.
    enabled      INTEGER NOT NULL DEFAULT 1,
    created_at   INTEGER NOT NULL,
    last_sent_at INTEGER,
    last_error   TEXT
);

-- Whether an account gets the notifications of the home, those about devices it sees; NULL: as its
-- role says, an administrator does and a user does not.
ALTER TABLE users ADD COLUMN notifications INTEGER;
