-- The chain of restarts a dead turn has had, so Fleet stops at three inside five minutes.
-- `restarts` is when Fleet started the process again this turn, space separated, and `stopped_at`
-- when it stopped trying. Additive. docs/concepts/session/a-job-fleet-hosts.md, *What a restart
-- does to a job*.
ALTER TABLE session_open_turn ADD COLUMN restarts TEXT NOT NULL DEFAULT '';
ALTER TABLE session_open_turn ADD COLUMN stopped_at TEXT;
