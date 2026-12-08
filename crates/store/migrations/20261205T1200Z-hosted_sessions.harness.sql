-- The agent CLI a Job was given, by the name `list_models`'s `runs_on` gives it. NULL is the machine's own,
-- `harness.agent`. What the Job's conversation is in now is `sessions.harness`, which a switch rewrites.
-- Additive: NULL on every row kept before it.
ALTER TABLE hosted_sessions ADD COLUMN harness TEXT;
