-- The waiting_for item a `session.waiting`, `session.asked` or `session.resolved` entry is about, so a wait is closed
-- by its own resolve and two that overlap are not paired by guess (armada-5pv0). Null for every other kind and for an
-- entry written before this column. Additive.
ALTER TABLE timeline_events ADD COLUMN wait_id TEXT;
