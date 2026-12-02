-- A Job a Job started that begins when a place frees below its starter, and was started with no wait. The row
-- holds the brief it is sent when it begins, and goes when it does. A Job that waits on another keeps
-- its place in the queue with its wait, not here. No foreign key. Additive.
-- docs/concepts/session/a-job-that-started-jobs.md, *The queue*.
CREATE TABLE started_queue (
    session_id TEXT NOT NULL PRIMARY KEY,
    brief      TEXT NOT NULL,
    queued_at  TEXT NOT NULL
) STRICT;
