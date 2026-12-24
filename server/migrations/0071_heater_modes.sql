-- The modes an electric heater was in, as periods: a mode is a word, not a number whose mean could
-- be summed up. The current period is extended at each history point; a time without a reading
-- (hardware or Breezone stopped) is left out.
CREATE TABLE heater_modes (
    device_id INTEGER NOT NULL REFERENCES devices(id) ON DELETE CASCADE,
    since INTEGER NOT NULL,
    until INTEGER NOT NULL,
    mode TEXT NOT NULL,
    PRIMARY KEY (device_id, since)
) WITHOUT ROWID;
