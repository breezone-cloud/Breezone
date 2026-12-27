-- The menu of an installation, the same for everyone: the order of its sections, those hidden, and
-- the dashboards added to it (`menu::Item`, JSON). Without a row: the menu as it comes.
CREATE TABLE menus (
    installation_id INTEGER PRIMARY KEY REFERENCES installations(id) ON DELETE CASCADE,
    items           TEXT NOT NULL,
    updated_at      INTEGER NOT NULL
);
