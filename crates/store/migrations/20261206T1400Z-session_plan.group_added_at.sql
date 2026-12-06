-- When a plan group was first recorded, kept with it through every later version, so a fact from before
-- the group was there never closes its gate (armada-apxf). A group kept before this reads NULL, and Fleet
-- falls back on what the version that added it says. Additive: the column is NULL.
ALTER TABLE session_plan_groups ADD COLUMN added_at TEXT;
