-- The Vitals page's two records: a reading of the machine every `timeouts.resourcePollSeconds`, kept 24 hours, and
-- every change made to a limit, kept. `docs/concepts/vitals.md`. Additive.
--
-- One `vitals_readings` row a reading, keyed by its instant in milliseconds; a null is a figure the machine would not
-- give. Rows older than a day are dropped as each is written. `compile_*` are cores busy compiling by who started the
-- compile, all null until a reading has one before it.
CREATE TABLE vitals_readings (
    at_ms                  INTEGER PRIMARY KEY,
    load1                  REAL,
    load5                  REAL,
    load15                 REAL,
    busy_cores             REAL,
    pressure               INTEGER,
    memory_used_gb         REAL,
    compressed_gb          REAL,
    swap_used_gb           REAL,
    swap_total_gb          REAL,
    disk_free_gib          REAL,
    fleet_cpu_percent      REAL,
    check_slots_in_use     INTEGER NOT NULL,
    check_slots            INTEGER NOT NULL,
    checks_waiting         INTEGER NOT NULL,
    longest_wait_seconds   INTEGER,
    compiler_tokens_in_use INTEGER,
    compiler_pool          INTEGER,
    drones_working         INTEGER NOT NULL,
    compile_armada_check   REAL,
    compile_fleet_build    REAL,
    compile_rust_analyzer  REAL,
    compile_bare_cargo     REAL
) STRICT;

-- One row a change: the key, what was in force either side (every limit the page draws is a whole number), and who:
-- `by_kind` `owner`, `job` with its id and title as they stood, or `agent`. `undoes` names the change an Undo put back,
-- and `undone_by` is set on that change when it is. `from_saved` is 0 where settings.json held no value for the key before the
-- change, so an Undo drops the key and the shipped value is in force again.
CREATE TABLE limit_changes (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    at_ms      INTEGER NOT NULL,
    key        TEXT NOT NULL,
    from_value INTEGER NOT NULL,
    to_value   INTEGER NOT NULL,
    from_saved INTEGER NOT NULL,
    by_kind    TEXT NOT NULL,
    by_job     TEXT,
    by_title   TEXT,
    undoes     INTEGER,
    undone_by  INTEGER
) STRICT;
