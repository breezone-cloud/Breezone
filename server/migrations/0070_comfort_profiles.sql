-- Comfort profiles: what the heating and the air conditioning are set to ("Confort", "Éco",
-- "Absent"). `definition` (JSON): the mode of the zones, the setpoints, the mode of the pilot-wire
-- heaters and the exceptions of the rooms (see `comfort::Settings`). When a profile applies is up
-- to the automations.
CREATE TABLE comfort_profiles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    color TEXT,
    definition TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

-- The devices a profile switched off: only these are switched on again by the next profile.
CREATE TABLE comfort_off (
    device_id INTEGER PRIMARY KEY REFERENCES devices(id) ON DELETE CASCADE,
    at INTEGER NOT NULL
);
