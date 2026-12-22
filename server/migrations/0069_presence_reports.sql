-- A phone now says by itself whether it is home (the app checks it when the network changes), the
-- network being asked too once its address is known: no source before. `net`: what the network
-- last answered; `said`: what the app last said, at `said_at`; `zone`: iOS wakes the app when it
-- leaves the home, so that silence alone no longer means away.
CREATE TABLE presence_phones_new (
    session_id INTEGER PRIMARY KEY,
    source_id  INTEGER UNIQUE REFERENCES sources(id) ON DELETE CASCADE,
    away_after INTEGER NOT NULL DEFAULT 10,
    there      INTEGER,
    net        INTEGER,
    said       INTEGER,
    said_at    INTEGER,
    zone       INTEGER NOT NULL DEFAULT 0
);
INSERT INTO presence_phones_new (session_id, source_id, away_after, there, net)
SELECT p.session_id, p.source_id, COALESCE(json_extract(s.config, '$.away_after'), 10), p.there, p.there
FROM presence_phones p JOIN sources s ON s.id = p.source_id;
DROP TABLE presence_phones;
ALTER TABLE presence_phones_new RENAME TO presence_phones;

-- Where the home is exactly, chosen on a map; without it, the centre of its city.
ALTER TABLE installations ADD COLUMN pin_latitude REAL;
ALTER TABLE installations ADD COLUMN pin_longitude REAL;
