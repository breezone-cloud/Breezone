-- The plan of the home, for its 3D view: the land, its buildings, their floors, rooms, openings and
-- furniture, and where the devices are (`home_plan::Plan`, JSON). One for this server: a single row.
CREATE TABLE home_plan (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    plan       TEXT NOT NULL,
    -- One more at each change: a plan edited over an older one is refused.
    revision   INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);
