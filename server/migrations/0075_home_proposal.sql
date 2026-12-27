-- A plan of the home an assistant sends (`home_plan::Plan`, JSON): kept apart from the plan until an
-- administrator accepts it. The last one sent only; its id is never used again, so that an answer
-- given to one never applies to the next.
CREATE TABLE home_proposal (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    plan       TEXT NOT NULL,
    -- What the sender is not sure of (`home_plan::Note`, JSON).
    notes      TEXT NOT NULL,
    author     TEXT NOT NULL,
    -- The revision of the plan it was made over, 0 for none.
    revision   INTEGER NOT NULL,
    created_at INTEGER NOT NULL
);
