//! How much of the machine Fleet takes, and what one Job or step may spend.
//! Each default carries the argument for its number; `settings.toml`'s row
//! carries the rest.

use super::{Applies, Entry, Integer, Kind, Section, Shipped};

pub const DRONES_AT_ONCE: Integer = Integer("limits.dronesAtOnce");
pub const CHECKS_AT_ONCE: Integer = Integer("limits.checksAtOnce");
pub const MEMORY_SPARE_PERCENT: Integer = Integer("limits.memorySparePercent");
pub const DISK_FLOOR_GIB: Integer = Integer("limits.diskFloorGib");
pub const DISK_RECLAIM_FLOOR_GIB: Integer = Integer("limits.diskReclaimFloorGib");
pub const STANDING_RULES_KIB: Integer = Integer("limits.standingRulesKib");
pub const SLOT_BUILD_TRIM_AFTER_DAYS: Integer = Integer("limits.slotBuildTrimAfterDays");
pub const SLOT_BUILD_CEILING_GIB: Integer = Integer("limits.slotBuildCeilingGib");
pub const PORT_RANGE_BASE: Integer = Integer("limits.portRangeBase");
pub const PORT_BLOCK_GRANULE: Integer = Integer("limits.portBlockGranule");
pub const WATCHES_AT_ONCE: Integer = Integer("limits.watchesAtOnce");
pub const WATCHES_PER_JOB: Integer = Integer("limits.watchesPerJob");
pub const STARTED_JOBS_AT_ONCE: Integer = Integer("limits.startedJobsAtOnce");
pub const QUEUE_REQUEUES_PER_COMMIT: Integer = Integer("limits.queueRequeuesPerCommit");
pub const MEMORY_PRESSURE_LEVEL: Integer = Integer("limits.memoryPressureLevel");
pub const CHECKS_WHILE_SHORT: Integer = Integer("limits.checksWhileShort");
pub const CHECK_START_SPACING_SECONDS: Integer = Integer("limits.checkStartSpacingSeconds");
pub const LOAD_LIMIT: Integer = Integer("limits.loadLimit");
pub const LOAD_WINDOW: Integer = Integer("limits.loadWindow");
pub const COMPILER_CORES_KEPT_BACK: Integer = Integer("limits.compilerCoresKeptBack");
pub const RED_STREAK: Integer = Integer("limits.redStreak");
pub const SLOT_BEHIND_COMMITS: Integer = Integer("limits.slotBehindCommits");
pub const AUTOPILOT_CALLS_PER_PASS: Integer = Integer("limits.autopilotCallsPerPass");
pub const PRE_PR_TAIL_LINES: Integer = Integer("limits.prePrTailLines");
pub const UI_SOUND_VOLUME: Integer = Integer("limits.uiSoundVolume");
pub const TOASTS_SHOWN: Integer = Integer("limits.toastsShown");
pub const TOASTS_KEPT: Integer = Integer("limits.toastsKept");
pub const WALK_BUILDS_KEPT: Integer = Integer("limits.walkBuildsKept");
pub const DISK_RECLAIM_MARGIN_GIB: Integer = Integer("limits.diskReclaimMarginGib");
pub const LOGBOOK_STANDS_AT: Integer = Integer("limits.logbookStandsAt");

pub(super) const LIMITS: &[Entry] = &[
    // **Two, and the ceiling is not what bounds it.** Spike 012 ran five Drones
    // against one listener and told every one apart, so attribution is measured
    // well above two. What is not measured is everything else about five: `#47`,
    // two Drones writing one file with no write-scope reservation, and `#44`,
    // whether the machine has the memory and quota. Two is `#50`'s definition of
    // done, makes `#215`'s deadlock impossible, and is the smallest step that is
    // still a step. More buys throughput and costs a longer wait at the merge
    // end, where `Fleet::merge_end` serialises every push.
    Entry {
        key: DRONES_AT_ONCE.0,
        section: Section::Limits,
        title: "Drones at once",
        description: "How many Jobs have a Drone working at the same time. A lower number stops nothing already running; new starts wait until enough finish.",
        kind: Kind::Integer { min: 1, max: 8, unit: "Drones" },
        shipped: Shipped::Integer(2),
        applies: Applies::Live,
        row: Some("concurrency-cap"),
        env: None,
        tip: None,
    },
    // **Half the cores, from one to eight** — `fleet::ChecksAtOnce::for_cores`,
    // which is why it is supplied. Measured under one Job on ten cores: this
    // repository's six Checks took 28.5s one at a time against 16.5s at four,
    // with two to six within noise, because the slowest Check and one Cargo
    // target lock set the floor. Four was per gate; the limit is the machine's
    // now (#1063), and half leaves the rest to Drones.
    Entry {
        key: CHECKS_AT_ONCE.0,
        section: Section::Limits,
        title: "Checks at once",
        description: "How many Checks run at the same time on this machine, across every Job and every repository. One already running finishes.",
        kind: Kind::Integer { min: 1, max: 8, unit: "Checks" },
        shipped: Shipped::Supplied,
        applies: Applies::Live,
        row: Some("checks-at-once"),
        env: None,
        tip: None,
    },
    // **The kernel's warn level, 2.** Measured 28 Nov 2026: with 23 GB in the
    // compressor and swap at 6.9 of 8 GB the level read 2, and seven Checks
    // started at once took the load from 17 to 49 while the cores busy fell
    // from 9.7 to 7. Fleet's build turns already called 2 short (20 Nov).
    Entry {
        key: MEMORY_PRESSURE_LEVEL.0,
        section: Section::Limits,
        title: "Memory pressure that holds Checks",
        description: "The kernel's memory pressure level (1 normal, 2 warn, 4 critical) at or over which Checks run one at a time and Jobs' builds take turns. Zero never holds them for memory.",
        kind: Kind::Integer { min: 0, max: 4, unit: "level" },
        shipped: Shipped::Integer(2),
        applies: Applies::Live,
        row: Some("check-start-gate"),
        env: None,
        tip: None,
    },
    // **One**, as the load gate of 14 Nov 2026 ran: a Check started beside
    // another on a short machine makes both slower and neither sooner.
    Entry {
        key: CHECKS_WHILE_SHORT.0,
        section: Section::Limits,
        title: "Checks while the machine is short",
        description: "How many Check slots may be in use for another Check to start while memory is short, or the load over its limit. The first always starts.",
        kind: Kind::Integer { min: 1, max: 8, unit: "slots" },
        shipped: Shipped::Integer(1),
        applies: Applies::Live,
        row: Some("check-start-gate"),
        env: None,
        tip: None,
    },
    // **A minute**: the pressure level and the one-minute load each show a
    // new Check within it, so the next start sees what the last one did.
    // Eight waiting Checks take seven minutes to all start.
    Entry {
        key: CHECK_START_SPACING_SECONDS.0,
        section: Section::Limits,
        title: "Time between Check starts",
        description: "How long after one Check starts another may start beside a running one, on this machine. Zero starts every waiting Check at once.",
        kind: Kind::Integer { min: 0, max: 600, unit: "seconds" },
        shipped: Shipped::Integer(60),
        applies: Applies::Live,
        row: Some("check-start-gate"),
        env: None,
        tip: None,
    },
    // **Off**: the owner's choice of 28 Nov 2026. On his 18-core M5 Pro the
    // load read 2 to 3 times the cores busy, so 24 held Checks back at about
    // half the CPU; the operating system schedules CPU, as with Drones.
    Entry {
        key: LOAD_LIMIT.0,
        section: Section::Limits,
        title: "Load that holds Checks",
        description: "The load average at or over which Checks run one at a time and Jobs' builds take turns. Zero reads no load.",
        kind: Kind::Integer { min: 0, max: 200, unit: "load" },
        shipped: Shipped::Integer(0),
        applies: Applies::Live,
        row: Some("check-start-gate"),
        env: None,
        tip: None,
    },
    // **One minute**: the fifteen-minute figure held Checks for fifteen
    // minutes after the machine recovered, and opened only to let a crowd in.
    Entry {
        key: LOAD_WINDOW.0,
        section: Section::Limits,
        title: "Load average read",
        description: "Which load average the load limit reads: 1, 5 or 15 minutes.",
        kind: Kind::Integer { min: 1, max: 15, unit: "minutes" },
        shipped: Shipped::Integer(1),
        applies: Applies::Live,
        row: Some("check-start-gate"),
        env: None,
        tip: None,
    },
    // **Four**: the owner's choice of 16 Oct 2026. Each build brings one job of its own beside
    // the pool, so five builds at once peak near the cores and a lone one still gets most of them.
    Entry {
        key: COMPILER_CORES_KEPT_BACK.0,
        section: Section::Limits,
        title: "Cores kept from the compiler",
        description: "How many cores the machine's one pool of compiler jobs leaves for everything else. The pool is the cores less these, and never empty.",
        kind: Kind::Integer { min: 0, max: 64, unit: "cores" },
        shipped: Shipped::Integer(4),
        applies: Applies::Live,
        row: Some("compiler-cores-kept-back"),
        env: None,
        tip: None,
    },
    // **15% of memory, a floor rather than a measurement.** Nothing has measured
    // what a Drone costs in memory; the number refuses work on a machine that is
    // already full. CPU has no threshold at all: the operating system schedules it.
    Entry {
        key: MEMORY_SPARE_PERCENT.0,
        section: Section::Limits,
        title: "Memory to keep free",
        description: "The share of memory that must be free before another Drone starts. A Job approved onto a machine short of it waits.",
        kind: Kind::Integer { min: 0, max: 50, unit: "percent" },
        shipped: Shipped::Integer(15),
        applies: Applies::Live,
        row: Some("cpu-mem-headroom-threshold-for-spawning"),
        env: None,
        tip: None,
    },
    // **Thirty gibibytes, and that one is measured.** A parallel agent run filled a
    // volume at 220 GB across 74 worktrees and three agents died at zero bytes free
    // holding uncommitted work. On 13 Nov 2026 free space fell 17 GB in about 20
    // minutes, 50 GB an hour at the peak, and one cold native build writes over 10 GB:
    // ten was ten minutes of runway, thirty is about half an hour for the operator to
    // act. Bytes and not a share, which is why it is its own value — see `Headroom::of`.
    Entry {
        key: DISK_FLOOR_GIB.0,
        section: Section::Limits,
        title: "Disk to keep free",
        description: "The gibibytes that must be free on a Job's volume before its Drone starts. Zero accepts a full disk.",
        kind: Kind::Integer { min: 0, max: 100, unit: "GiB" },
        shipped: Shipped::Integer(30),
        applies: Applies::Live,
        row: Some("disk-headroom-floor-for-spawning"),
        env: None,
        tip: None,
    },
    // **A hundred gibibytes**: the hold floor's thirty is half an hour at 50 GB an hour,
    // and reclaiming has to finish before it. Dropping the oldest builds frees about 50
    // GB a pass on this machine, so it starts three times as far up. The owner's
    // decision of 13 Nov 2026, `.armada/documents/disk-reclaim-policy.html`.
    Entry {
        key: DISK_RECLAIM_FLOOR_GIB.0,
        section: Section::Limits,
        title: "Disk to start reclaiming at",
        description: "The gibibytes free on a repository's volume under which Fleet drops old build output, oldest first, until there are twenty more. Zero never reclaims.",
        kind: Kind::Integer { min: 0, max: 500, unit: "GiB" },
        shipped: Shipped::Integer(60),
        applies: Applies::Live,
        row: Some("disk-reclaim-floor"),
        env: None,
        tip: None,
    },
    Entry {
        key: STANDING_RULES_KIB.0,
        section: Section::Limits,
        title: "Standing rules shown to the Judge",
        description: "How much of a repository's standing rules file every Judge call is given. The rest is cut, and the Judge is told so.",
        kind: Kind::Integer { min: 1, max: 64, unit: "KiB" },
        shipped: Shipped::Integer(4),
        applies: Applies::Live,
        row: Some("standing-rules-cap"),
        env: None,
        tip: None,
    },
    Entry {
        key: SLOT_BUILD_TRIM_AFTER_DAYS.0,
        section: Section::Limits,
        title: "Build output kept",
        description: "How old a file in a checkout's build output may grow before the sweep removes it.",
        kind: Kind::Integer { min: 1, max: 365, unit: "days" },
        shipped: Shipped::Integer(14),
        applies: Applies::Live,
        row: Some("slot-build-trim-after-days"),
        env: None,
        tip: None,
    },
    Entry {
        key: SLOT_BUILD_CEILING_GIB.0,
        section: Section::Limits,
        title: "Build output ceiling",
        description: "How large one checkout's build output may stay after a sweep before it is removed whole.",
        kind: Kind::Integer { min: 1, max: 1_000, unit: "GiB" },
        shipped: Shipped::Integer(20),
        applies: Applies::Live,
        row: Some("slot-build-ceiling-gib"),
        env: None,
        tip: None,
    },
    // Measured on nothing — chosen to sit below every platform's ephemeral floor
    // and above the ports a repository's own tooling claims (3000, 5432, 8080).
    Entry {
        key: PORT_RANGE_BASE.0,
        section: Section::Limits,
        title: "First port Fleet hands out",
        description: "The low end of the range a Job's ports, and Fleet's own, are claimed from.",
        kind: Kind::Integer { min: 1_024, max: 60_000, unit: "port" },
        shipped: Shipped::Integer(40_000),
        applies: Applies::AtRestart,
        row: Some("port-range-base"),
        env: None,
        tip: None,
    },
    // Provisional: `docs/concepts/machine.md` names the signal to move it, a
    // repository where mid-Job widenings routinely fail to extend in place.
    Entry {
        key: PORT_BLOCK_GRANULE.0,
        section: Section::Limits,
        title: "Port block size",
        description: "The unit a Job's claim of ports is rounded up to.",
        kind: Kind::Integer { min: 1, max: 64, unit: "ports" },
        shipped: Shipped::Integer(8),
        applies: Applies::AtRestart,
        row: Some("port-block-granule"),
        env: None,
        tip: None,
    },
    // **Two, as Drones at once.** A watch's command is a provider's command-line tool, mostly
    // waiting on the network, so it costs little; two bounds what Fleet runs on a clock nobody
    // is watching. Measured on nothing.
    Entry {
        key: WATCHES_AT_ONCE.0,
        section: Section::Limits,
        title: "Watches at once",
        description: "How many watches run their command at the same time on this machine. One that is due waits for a place.",
        kind: Kind::Integer { min: 1, max: 8, unit: "watches" },
        shipped: Shipped::Integer(2),
        applies: Applies::Live,
        row: Some("watches-at-once"),
        env: None,
        tip: None,
    },
    // Five: the Job spike 36 replayed needed two, a CI run and a deploy.
    Entry {
        key: WATCHES_PER_JOB.0,
        section: Section::Limits,
        title: "Watches a Job may hold",
        description: "How many live watches one Job may hold. Starting one more is refused, and the refusal says so.",
        kind: Kind::Integer { min: 1, max: 20, unit: "watches" },
        shipped: Shipped::Integer(5),
        applies: Applies::Live,
        row: Some("watches-per-job"),
        env: None,
        tip: None,
    },
    // Two: the owner's ruling of 30 Nov 2026. It matches `DRONES_AT_ONCE` above, so a parent that
    // starts Jobs gets the machine's whole width and no more, and a parent that wants another number
    // sets its own with `change_places`.
    Entry {
        key: STARTED_JOBS_AT_ONCE.0,
        section: Section::Limits,
        title: "Jobs a Job runs at once",
        description: "How many of the Jobs one Job started run at the same time. The rest stay queued and begin in the order they were started as a place frees. A Job may set its own number.",
        kind: Kind::Integer { min: 1, max: 8, unit: "Jobs" },
        shipped: Shipped::Integer(2),
        applies: Applies::Live,
        row: Some("started-jobs-at-once"),
        env: None,
        tip: None,
    },
    // Two: the owner's ruling of 25 Nov 2026. One spends the only try on a
    // runner hiccup; more keeps a real runner outage cycling before he hears.
    Entry {
        key: QUEUE_REQUEUES_PER_COMMIT.0,
        section: Section::Limits,
        title: "Queue again after a runner failure",
        description: "How many times Fleet puts a pull request back in the merge queue when a job got no runner or hit its time limit. After that the merge line shows the queue as stuck.",
        kind: Kind::Integer { min: 0, max: 5, unit: "times" },
        shipped: Shipped::Integer(2),
        applies: Applies::Live,
        row: Some("merge-queue-requeues-per-commit"),
        env: None,
        tip: None,
    },
    // Eighty streaks reached five from 7 to 21 Nov 2026, at a median compile of 90 s a run.
    Entry {
        key: RED_STREAK.0,
        section: Section::Limits,
        title: "Red runs before the Job is told",
        description: "How many runs of one Check in a row may end red before Fleet tells the Job to read the failure and not run it again.",
        kind: Kind::Integer { min: 2, max: 20, unit: "runs" },
        shipped: Shipped::Integer(5),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // Below this a merge is routine and not worth a turn. Bridge draws a bay as wrong at the same number.
    Entry {
        key: SLOT_BEHIND_COMMITS.0,
        section: Section::Limits,
        title: "Slot behind its base",
        description: "How many commits behind its base a slot is before Fleet tells the Job that holds it.",
        kind: Kind::Integer { min: 5, max: 200, unit: "commits" },
        shipped: Shipped::Integer(20),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // A bound on money, not on picks: a backlog it is unsure of throughout sets this many aside a pass and
    // carries on at the next. One number for picking and for answering.
    Entry {
        key: AUTOPILOT_CALLS_PER_PASS.0,
        section: Section::Limits,
        title: "Autopilot calls a pass",
        description: "The most model calls one Autopilot makes in one pass, for picking work and for answering waiting items each. What is left waits for the next pass.",
        kind: Kind::Integer { min: 1, max: 20, unit: "calls" },
        shipped: Shipped::Integer(4),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // The last lines of a Check's output the agent is told.
    Entry {
        key: PRE_PR_TAIL_LINES.0,
        section: Section::Limits,
        title: "Check output lines a Job sees",
        description: "How many of the last lines of a Check's output a Job is told when a Check run before its pull request fails.",
        kind: Kind::Integer { min: 10, max: 400, unit: "lines" },
        shipped: Shipped::Integer(40),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // A walk that is running is never written over by the next build, which is what keeping the last
    // few is for.
    Entry {
        key: WALK_BUILDS_KEPT.0,
        section: Section::Limits,
        title: "Walk builds kept",
        description: "How many builds of a repository are kept for walks, and how many Jobs' build trees.",
        kind: Kind::Integer { min: 1, max: 10, unit: "builds" },
        shipped: Shipped::Integer(3),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // A pass under pressure stops this far above the floor, so it does not empty everything.
    Entry {
        key: DISK_RECLAIM_MARGIN_GIB.0,
        section: Section::Limits,
        title: "Disk reclaim margin",
        description: "How far above the disk floor a reclaim stops, so one pass under pressure does not empty everything.",
        kind: Kind::Integer { min: 0, max: 200, unit: "GiB" },
        shipped: Shipped::Integer(20),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // An entry stands on evidence, not on one agent's say-so: two distinct Sessions, or one where a command
    // failed and a different form then worked.
    Entry {
        key: LOGBOOK_STANDS_AT.0,
        section: Section::Limits,
        title: "Logbook entry stands at",
        description: "How many distinct Sessions must confirm a Logbook entry before it stands. One Session's hard evidence stands it alone.",
        kind: Kind::Integer { min: 1, max: 10, unit: "Sessions" },
        shipped: Shipped::Integer(2),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // 100 is the peak Bridge normalised its sounds to, 30 dB under full scale: felt more than heard. Bridge reads it.
    Entry {
        key: UI_SOUND_VOLUME.0,
        section: Section::Limits,
        title: "Interface sound volume",
        description: "How loud the ticks and clicks are, from silent up to the level they ship at. Their switch is under Features.",
        kind: Kind::Integer { min: 0, max: 100, unit: "percent" },
        shipped: Shipped::Integer(100),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // Bridge reads it.
    Entry {
        key: TOASTS_SHOWN.0,
        section: Section::Limits,
        title: "Toasts shown at once",
        description: "The most toasts Bridge draws in the corner at once. An older open one steps into history.",
        kind: Kind::Integer { min: 1, max: 8, unit: "toasts" },
        shipped: Shipped::Integer(3),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // Bridge reads it.
    Entry {
        key: TOASTS_KEPT.0,
        section: Section::Limits,
        title: "Toast history kept",
        description: "How many toasts the history file keeps.",
        kind: Kind::Integer { min: 20, max: 1000, unit: "toasts" },
        shipped: Shipped::Integer(200),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
];
