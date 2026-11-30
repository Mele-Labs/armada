-- Why a Session's Check run compiled and how it ended, so a compile repeated with no visible change
-- can be traced. `compiled` is one `<crate>: <cargo's reason>` line for each crate cargo compiled,
-- empty where the Check ran no cargo. `ended_by` is `finished`, `out of time`, `stopped by the person`,
-- `stopped when the Job paused` or `stopped`. `build_finished` is 1 where cargo printed its `Finished`
-- line. Null on runs kept before this. Additive.
ALTER TABLE session_check_runs ADD COLUMN compiled TEXT;
ALTER TABLE session_check_runs ADD COLUMN ended_by TEXT;
ALTER TABLE session_check_runs ADD COLUMN build_finished INTEGER;
