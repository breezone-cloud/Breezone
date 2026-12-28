-- The home put in one 3D file by the web, for the mobile app: the id of the file (`home-models`) and
-- what it shows (the web makes it again once the plan shows something else).
ALTER TABLE home_plan ADD COLUMN scene TEXT;
ALTER TABLE home_plan ADD COLUMN scene_key TEXT;
