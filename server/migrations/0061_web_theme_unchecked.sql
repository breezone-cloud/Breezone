-- The web themes grow with the releases: the server checks the value against its list
-- (WEB_THEMES), so the column loses the CHECK that only knew the first four.
ALTER TABLE users ADD COLUMN web_theme_next TEXT;
UPDATE users SET web_theme_next = web_theme;
ALTER TABLE users DROP COLUMN web_theme;
ALTER TABLE users RENAME COLUMN web_theme_next TO web_theme;
