-- The dashboards a user added for themselves to the menu of an installation, which no one else
-- sees (`menu::Item`, JSON).
CREATE TABLE user_menus (
    installation_id INTEGER NOT NULL REFERENCES installations(id) ON DELETE CASCADE,
    user_id         INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    items           TEXT NOT NULL,
    updated_at      INTEGER NOT NULL,
    PRIMARY KEY (installation_id, user_id)
);
