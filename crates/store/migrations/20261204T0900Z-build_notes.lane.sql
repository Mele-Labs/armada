-- The train's test lane, kept on the build note of the (branch, tip) it ran. `tests` is the JSON list of test names
-- the Job chose for its car, NULL where it chose none and the test map's suggestion runs. `lane_state` is `waiting`,
-- `running`, `passed` or `failed`, NULL where the lane never queued the tip; `lane_failed` the failing names and
-- `lane_dropped` the suggested names the Job left out, each a JSON list; `lane_told` the state the Job was last told
-- of, so it hears each once. Additive.
ALTER TABLE build_notes ADD COLUMN tests TEXT;
ALTER TABLE build_notes ADD COLUMN lane_state TEXT;
ALTER TABLE build_notes ADD COLUMN lane_failed TEXT NOT NULL DEFAULT '[]';
ALTER TABLE build_notes ADD COLUMN lane_dropped TEXT NOT NULL DEFAULT '[]';
ALTER TABLE build_notes ADD COLUMN lane_told TEXT;
