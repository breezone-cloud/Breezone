-- What the app says of its phone (a hash, its own on each server): signing in again from the same
-- phone takes its session back instead of leaving a dead one in the list. NULL: a browser, an older app.
ALTER TABLE sessions ADD COLUMN device_id TEXT;
