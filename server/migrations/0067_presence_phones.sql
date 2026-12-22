-- Where a phone was last seen on the home network: offered when it is chosen to tell who is home.
ALTER TABLE sessions ADD COLUMN address TEXT;

-- The phones that tell whether their owner is home, each with the source of the module
-- `network_presence` that looks for it. A row outlives its session (signed out, revoked), so that
-- its source is removed too. `there`: what the phone last said, null before its first answer.
CREATE TABLE presence_phones (
    session_id INTEGER PRIMARY KEY,
    source_id  INTEGER NOT NULL UNIQUE REFERENCES sources(id) ON DELETE CASCADE,
    there      INTEGER
);
