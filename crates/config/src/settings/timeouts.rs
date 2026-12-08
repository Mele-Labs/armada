//! How long Fleet waits for each thing, how often it looks, and how long it
//! keeps what it wrote. A step's or a repository's own value in `armada.yml`
//! or a workflow wins over the machine's, as it always has.

use super::{Applies, Entry, Integer, Kind, Seconds, Section, Shipped, Words};

pub const CHECK_SECONDS: Seconds = Seconds("timeouts.checkSeconds");
pub const JUDGE_SECONDS: Seconds = Seconds("timeouts.judgeSeconds");
pub const COMMAND_SECONDS: Seconds = Seconds("timeouts.commandSeconds");
pub const PROPOSER_SECONDS: Seconds = Seconds("timeouts.proposerSeconds");
pub const ASK_HOLD_SECONDS: Seconds = Seconds("timeouts.askHoldSeconds");
pub const SESSION_QUIET_SECONDS: Seconds = Seconds("timeouts.sessionQuietSeconds");
pub const MERGE_NOTICE_SECONDS: Seconds = Seconds("timeouts.mergeNoticeSeconds");
pub const RESOURCE_POLL_SECONDS: Seconds = Seconds("timeouts.resourcePollSeconds");
pub const BUILD_SWEEP_SECONDS: Seconds = Seconds("timeouts.buildSweepSeconds");
pub const WATCH_RUN_SECONDS: Seconds = Seconds("timeouts.watchRunSeconds");
pub const WATCH_EVERY_SECONDS: Seconds = Seconds("timeouts.watchEverySeconds");
pub const WATCH_GIVE_UP_MINUTES: Integer = Integer("timeouts.watchGiveUpMinutes");
pub const NOTICE_BATCH_SECONDS: Seconds = Seconds("timeouts.noticeBatchSeconds");
pub const TURN_INTERVAL_MS: Integer = Integer("timeouts.turnIntervalMs");
pub const BRIDGE_RECONNECT_MS: Integer = Integer("timeouts.bridgeReconnectMs");
pub const WORK_HUNG_MINUTES: Integer = Integer("timeouts.workHungMinutes");
pub const STOP_NOTICE_SECONDS: Seconds = Seconds("timeouts.stopNoticeSeconds");
pub const REPAIR_MINUTES: Integer = Integer("timeouts.repairMinutes");
pub const STEP_QUIET_MINUTES: Integer = Integer("timeouts.stepQuietMinutes");
pub const PULL_SAFETY_READ_MINUTES: Integer = Integer("timeouts.pullSafetyReadMinutes");
pub const AUTOPILOT_GRACE_SECONDS: Seconds = Seconds("timeouts.autopilotGraceSeconds");
pub const COMPACT_AFTER_MINUTES: Integer = Integer("timeouts.compactAfterMinutes");
pub const PRE_PR_CHECK_SECONDS: Seconds = Seconds("timeouts.prePrCheckSeconds");
pub const WALK_BUILD_MINUTES: Integer = Integer("timeouts.walkBuildMinutes");
pub const WARM_BUILD_MINUTES: Integer = Integer("timeouts.warmBuildMinutes");
pub const FORGE_CONNECT_SECONDS: Seconds = Seconds("timeouts.forgeConnectSeconds");
pub const FORGE_REQUEST_SECONDS: Seconds = Seconds("timeouts.forgeRequestSeconds");
pub const FORGE_DOWNLOAD_SECONDS: Seconds = Seconds("timeouts.forgeDownloadSeconds");
pub const FORGE_BACKOFF_SECONDS: Seconds = Seconds("timeouts.forgeBackoffSeconds");
pub const FORGE_BACKOFF_MAX_MINUTES: Integer = Integer("timeouts.forgeBackoffMaxMinutes");

pub const BANNER_BATCH_MS: Integer = Integer("timeouts.bannerBatchMs");
pub const BUILDS_DIFFER_SECONDS: Seconds = Seconds("timeouts.buildsDifferSeconds");
pub const MERGE_CLAIM_STALE_MINUTES: Integer = Integer("timeouts.mergeClaimStaleMinutes");
pub const MERGE_LINE_ROTATE_SECONDS: Seconds = Seconds("timeouts.mergeLineRotateSeconds");
pub const TURN_STUCK_MINUTES: Integer = Integer("timeouts.turnStuckMinutes");

pub const RUN_LOG_DAYS: Integer = Integer("retention.runLogDays");
pub const FEATURE_UNUSED_DAYS: Integer = Integer("retention.featureUnusedDays");
pub const LOGBOOK_FADE_DAYS: Integer = Integer("retention.logbookFadeDays");
pub const LOGBOOK_FADE_SESSIONS: Integer = Integer("retention.logbookFadeSessions");
pub const FREE_SLOT_CACHE_HOURS: Integer = Integer("retention.freeSlotCacheHours");
pub const FREE_SLOT_FOLDER_HOURS: Integer = Integer("retention.freeSlotFolderHours");
pub const HELD_SLOT_IDLE_HOURS: Integer = Integer("retention.heldSlotIdleHours");
pub const TIMELINE_DAYS: Integer = Integer("retention.timelineDays");
pub const MAC_ACT_RUN_DAYS: Integer = Integer("retention.macActRunDays");
pub const VITALS_HOURS: Integer = Integer("retention.vitalsHours");
pub const REQUEST_RUNS: Integer = Integer("retention.requestRuns");

pub(super) const TIMEOUTS: &[Entry] = &[
    // Provisional: a cold workspace build is minutes, and nothing has measured
    // what the ceiling should be.
    Entry {
        key: CHECK_SECONDS.0,
        section: Section::Timeouts,
        title: "Check",
        description: "How long one Check may run before it counts as failed.",
        kind: Kind::Seconds { min: 10, max: 7_200 },
        shipped: Shipped::Seconds(900),
        applies: Applies::Live,
        row: Some("check-timeout"),
        env: None,
        tip: None,
    },
    // The Judge latency row reads `undecided`, so nothing has measured this. It
    // is short because the calls sit at a gate a person waits behind: latency is
    // what it bounds, not money. A Judge emits no result envelope, so nothing
    // could read what one cost and a dollar cap would be enforced by nothing.
    Entry {
        key: JUDGE_SECONDS.0,
        section: Section::Timeouts,
        title: "Judge call",
        description: "How long one Judge call may take before it is given up as unanswered.",
        kind: Kind::Seconds { min: 10, max: 1_800 },
        shipped: Shipped::Seconds(120),
        applies: Applies::Live,
        row: Some("modelclient-endpoint-and-latency-budget"),
        env: None,
        tip: None,
    },
    // A command that only reads and writes the store, or does a little local
    // work beside it such as `approve_review`'s occasional push. Bridge waits
    // this plus five seconds, so a Bridge timeout means Fleet gave up first and
    // said so — `fleet::budget::CommandBudget`, `#712`. Provisional, replacing
    // `#693`'s 18s `GET /jobs` under load, which stopped describing the system
    // once `#693` moved Fleet's blocking `git` and `gh` calls off the runtime.
    Entry {
        key: COMMAND_SECONDS.0,
        section: Section::Timeouts,
        title: "Command",
        description: "How long one plain command may take before Fleet answers that it gave up. Bridge waits five seconds longer.",
        kind: Kind::Seconds { min: 5, max: 120 },
        shipped: Shipped::Seconds(15),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // **Longer than the Judge's, and the difference is who is waiting.** A Judge
    // runs with nobody watching, so its budget is the only thing that ends a
    // call that will not answer. A proposal is watched and `stop_proposal` kills
    // it, so a tight budget would take the decision from the person; ten minutes
    // is the outer bound on a call nobody is left to stop. Bridge asks after two,
    // `PROPOSAL_IS_SLOW` in `classic-final:packages/screens`. Measured on nothing.
    Entry {
        key: PROPOSER_SECONDS.0,
        section: Section::Timeouts,
        title: "Job proposer call",
        description: "How long the Job proposer may take reading a request before Fleet gives up on it.",
        kind: Kind::Seconds { min: 30, max: 3_600 },
        shipped: Shipped::Seconds(600),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // `fleet::asks::SHIPPED_ASK_HOLD` says what the fourteen minutes is measured
    // against; the row carries it too.
    Entry {
        key: ASK_HOLD_SECONDS.0,
        section: Section::Timeouts,
        title: "Ask held open",
        description: "How long one call a Job made waits for a person before Fleet refuses it for them.",
        kind: Kind::Seconds { min: 30, max: 3_600 },
        shipped: Shipped::Seconds(840),
        applies: Applies::AtRestart,
        row: Some("ask-hold"),
        env: None,
        tip: None,
    },
    Entry {
        key: SESSION_QUIET_SECONDS.0,
        section: Section::Timeouts,
        title: "Job left idle",
        description: "How long a hosted job's process may sit with no turn before Fleet ends it. The next message resumes it.",
        kind: Kind::Seconds { min: 60, max: 86_400 },
        shipped: Shipped::Seconds(600),
        applies: Applies::AtRestart,
        row: Some("session-quiet-timeout"),
        env: None,
        tip: None,
    },
    // **One pull request a minute, not every Job on a turn.** The question is a
    // process, so asking about every unsettled Job four times a second would
    // spend more of the machine on the question than on the work; ten open pull
    // requests is each asked every ten minutes. A minute is the latency of a
    // merge reaching the Board, and nobody is waiting on it faster than that.
    Entry {
        key: MERGE_NOTICE_SECONDS.0,
        section: Section::Timeouts,
        title: "Pull request check",
        description: "How often Fleet asks the forge what became of one open pull request, in rotation.",
        kind: Kind::Seconds { min: 10, max: 3_600 },
        shipped: Shipped::Seconds(60),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // A reading costs three short-lived processes and about 80ms, so one every
    // turn would be a measurable share of a core. Five seconds is twenty turns;
    // the staleness can cost one Job admitted onto a machine that filled since.
    Entry {
        key: RESOURCE_POLL_SECONDS.0,
        section: Section::Timeouts,
        title: "Machine reading",
        description: "How stale a reading of the machine's memory and disk may be before it is taken again.",
        kind: Kind::Seconds { min: 1, max: 300 },
        shipped: Shipped::Seconds(5),
        applies: Applies::Live,
        row: Some("fleet-health-check-resource-poll-interval"),
        env: None,
        tip: None,
    },
    // An hour: a stale file is a fortnight old, so nothing is gained by looking
    // more often than a person would notice.
    Entry {
        key: BUILD_SWEEP_SECONDS.0,
        section: Section::Timeouts,
        title: "Build output sweep",
        description: "How often Fleet trims every checkout's build output.",
        kind: Kind::Seconds { min: 60, max: 86_400 },
        shipped: Shipped::Seconds(3_600),
        applies: Applies::Live,
        row: Some("build-sweep-interval-minutes"),
        env: None,
        tip: None,
    },
    // Measured on nothing. It is the latency of a ruling and of a start, and the
    // start cannot be taken away: every dispatch is this loop's, a task nobody's
    // browser owns (`#428`). It costs one store read a tick while idle, which
    // `fleet::turning` names as the reason to wake the loop rather than poll it.
    Entry {
        key: TURN_INTERVAL_MS.0,
        section: Section::Timeouts,
        title: "Turn",
        description: "How often Fleet moves every Job on: rulings, starts and the loops beside them.",
        kind: Kind::Integer { min: 50, max: 5_000, unit: "ms" },
        shipped: Shipped::Integer(250),
        applies: Applies::AtRestart,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: BRIDGE_RECONNECT_MS.0,
        section: Section::Timeouts,
        title: "Bridge reconnect",
        description: "How long Bridge waits before it tries Fleet again after losing it.",
        kind: Kind::Integer { min: 250, max: 60_000, unit: "ms" },
        shipped: Shipped::Integer(2_000),
        applies: Applies::Live,
        row: Some("bridge-to-fleet-reconnect-timeout-attempts"),
        env: None,
        tip: None,
    },
    // Measured on nothing: spike 36 replayed readings and never timed a live command. Thirty
    // seconds is half the minute it read at, so a hung run cannot overlap the next.
    Entry {
        key: WATCH_RUN_SECONDS.0,
        section: Section::Timeouts,
        title: "Watch run",
        description: "How long one run of a watch's command may take before it is stopped and read as broken.",
        kind: Kind::Seconds { min: 5, max: 600 },
        shipped: Shipped::Seconds(30),
        applies: Applies::Live,
        row: Some("watch-run-timeout"),
        env: None,
        tip: None,
    },
    // **The floor, not a cadence.** A recipe or an agent names how often; one asking for less
    // than this is refused. Spike 36 read once a minute and missed no moment that mattered.
    Entry {
        key: WATCH_EVERY_SECONDS.0,
        section: Section::Timeouts,
        title: "Fastest a watch may run",
        description: "The shortest wait between two runs of a watch's command. A watch asking to run more often is refused.",
        kind: Kind::Seconds { min: 10, max: 3_600 },
        shipped: Shipped::Seconds(30),
        applies: Applies::Live,
        row: Some("watch-every-floor"),
        env: None,
        tip: None,
    },
    // Two hours where nothing is named, and a day at most, which is also the most a watch may
    // ask for. Spike 36's three deploy runs each ended within 30 minutes of the push.
    Entry {
        key: WATCH_GIVE_UP_MINUTES.0,
        section: Section::Timeouts,
        title: "Watch gives up after",
        description: "How long a watch that names no time of its own runs before it gives up. None may ask for more than a day.",
        kind: Kind::Integer { min: 1, max: 1_440, unit: "minutes" },
        shipped: Shipped::Integer(120),
        applies: Applies::Live,
        row: Some("watch-give-up"),
        env: None,
        tip: None,
    },
    // Ten seconds: long enough that the notices one event raises in a row arrive together, short
    // enough that a Job is not left a minute without what it was told. Chosen, not measured.
    Entry {
        key: NOTICE_BATCH_SECONDS.0,
        section: Section::Timeouts,
        title: "Batched notices",
        description: "How long Fleet holds the notices a Fleet rule batches before sending a Job those of one kind as one message.",
        kind: Kind::Seconds { min: 1, max: 600 },
        shipped: Shipped::Seconds(10),
        applies: Applies::Live,
        row: Some("notice-batch-window"),
        env: None,
        tip: None,
    },
    // An hour, and nothing measured it. Longer than any one tool call of a subagent, and a server
    // left running gives its process up in the end.
    Entry {
        key: WORK_HUNG_MINUTES.0,
        section: Section::Timeouts,
        title: "Subagent counts as hung",
        description: "How long a subagent or background task may show nothing before it stops holding its Job's process.",
        kind: Kind::Integer { min: 10, max: 480, unit: "minutes" },
        shipped: Shipped::Integer(60),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // A minute, and nothing measured it; the week's read after landing does.
    Entry {
        key: STOP_NOTICE_SECONDS.0,
        section: Section::Timeouts,
        title: "Stopped Job nudge",
        description: "How long a Job whose turn ended stands before Fleet nudges it, and how long the nudge has to start a turn before the Job counts as stopped.",
        kind: Kind::Seconds { min: 10, max: 600 },
        shipped: Shipped::Seconds(60),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // Twenty minutes, and nothing measured it.
    Entry {
        key: REPAIR_MINUTES.0,
        section: Section::Timeouts,
        title: "Repair time limit",
        description: "How long one repair may run before Fleet stops it.",
        kind: Kind::Integer { min: 5, max: 120, unit: "minutes" },
        shipped: Shipped::Integer(20),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // The owner's ruling, 24 Nov 2026.
    Entry {
        key: STEP_QUIET_MINUTES.0,
        section: Section::Timeouts,
        title: "Step quiet after you write",
        description: "How long a step stays plain after you last wrote on it. A step you are working through with the Job is not stalled.",
        kind: Kind::Integer { min: 5, max: 240, unit: "minutes" },
        shipped: Shipped::Integer(30),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // The owner chose ten minutes on 25 Nov 2026. The engine copies its waits once when it opens, so a change
    // waits for the next start.
    Entry {
        key: PULL_SAFETY_READ_MINUTES.0,
        section: Section::Timeouts,
        title: "Live pull request re-read",
        description: "How often a pull request Fleet hears about live is still read in full, for what no event says, such as a plain comment. Read when Fleet starts.",
        kind: Kind::Integer { min: 1, max: 60, unit: "minutes" },
        shipped: Shipped::Integer(10),
        applies: Applies::AtRestart,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: AUTOPILOT_GRACE_SECONDS.0,
        section: Section::Timeouts,
        title: "Autopilot grace",
        description: "How long an item waits before Autopilot answers it, so the Job's agent can carry on by itself first.",
        kind: Kind::Seconds { min: 0, max: 1800 },
        shipped: Shipped::Seconds(120),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // Most of the cache's hour: a sweep at most 30 seconds apart and a resume still land inside it. The
    // ceiling of 59 is the cache's own hour less a minute.
    Entry {
        key: COMPACT_AFTER_MINUTES.0,
        section: Section::Timeouts,
        title: "Compact a waiting Job after",
        description: "How long a Job waiting on you has had no turn before Fleet compacts it. Only where compacting a waiting Job is on, and kept under the hour its prompt cache lasts.",
        kind: Kind::Integer { min: 5, max: 59, unit: "minutes" },
        shipped: Shipped::Integer(50),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: PRE_PR_CHECK_SECONDS.0,
        section: Section::Timeouts,
        title: "Check before a pull request",
        description: "How long one Check run before a Job opens a pull request may take before it counts as failed.",
        kind: Kind::Seconds { min: 60, max: 1800 },
        shipped: Shipped::Seconds(240),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // A cold build on a loaded machine is long, held turns included.
    Entry {
        key: WALK_BUILD_MINUTES.0,
        section: Section::Timeouts,
        title: "Walk build",
        description: "How long one build of a walk may take, held turns included.",
        kind: Kind::Integer { min: 10, max: 240, unit: "minutes" },
        shipped: Shipped::Integer(90),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // Measured on nothing. A warm build is a whole build of the base, so a busy main that merges
    // every few minutes rebuilds it at most this often, and a slot clones the last one meanwhile.
    Entry {
        key: WARM_BUILD_MINUTES.0,
        section: Section::Timeouts,
        title: "Warm build",
        description: "The least time between two warm builds of the base, which every new lease's build starts from.",
        kind: Kind::Integer { min: 5, max: 1440, unit: "minutes" },
        shipped: Shipped::Integer(30),
        applies: Applies::Live,
        row: Some("warm-build-interval-minutes"),
        env: None,
        tip: None,
    },
    // The forge client is built once, on its first call, with its timeouts in it, so these five wait for the
    // next start.
    Entry {
        key: FORGE_CONNECT_SECONDS.0,
        section: Section::Timeouts,
        title: "GitHub connect",
        description: "How long Fleet waits to open a connection to GitHub. Read when Fleet starts.",
        kind: Kind::Seconds { min: 5, max: 120 },
        shipped: Shipped::Seconds(10),
        applies: Applies::AtRestart,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: FORGE_REQUEST_SECONDS.0,
        section: Section::Timeouts,
        title: "GitHub request",
        description: "How long one call to GitHub may take before it fails. Read when Fleet starts.",
        kind: Kind::Seconds { min: 10, max: 300 },
        shipped: Shipped::Seconds(30),
        applies: Applies::AtRestart,
        row: None,
        env: None,
        tip: None,
    },
    // A download read as it arrives may run longer than a call to the API.
    Entry {
        key: FORGE_DOWNLOAD_SECONDS.0,
        section: Section::Timeouts,
        title: "GitHub download",
        description: "How long a download from GitHub, such as a job log, may take. Read when Fleet starts.",
        kind: Kind::Seconds { min: 30, max: 1800 },
        shipped: Shipped::Seconds(120),
        applies: Applies::AtRestart,
        row: None,
        env: None,
        tip: None,
    },
    // GitHub asks for at least a minute where it names no time.
    Entry {
        key: FORGE_BACKOFF_SECONDS.0,
        section: Section::Timeouts,
        title: "GitHub rate-limit wait",
        description: "How long Fleet holds its calls to GitHub after a rate limit refusal that names no wait. It doubles for each refusal that follows. Read when Fleet starts.",
        kind: Kind::Seconds { min: 30, max: 1800 },
        shipped: Shipped::Seconds(180),
        applies: Applies::AtRestart,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: FORGE_BACKOFF_MAX_MINUTES.0,
        section: Section::Timeouts,
        title: "GitHub longest rate-limit wait",
        description: "The longest the doubled wait after a rate limit refusal grows to when GitHub names no wait. Read when Fleet starts.",
        kind: Kind::Integer { min: 1, max: 60, unit: "minutes" },
        shipped: Shipped::Integer(15),
        applies: Applies::AtRestart,
        row: None,
        env: None,
        tip: None,
    },
    // Two seconds, and nothing measured it. Bridge reads it.
    Entry {
        key: BANNER_BATCH_MS.0,
        section: Section::Timeouts,
        title: "Banner batching",
        description: "How long Bridge collects what arrives before one banner goes out, counted from the first.",
        kind: Kind::Integer { min: 0, max: 10000, unit: "ms" },
        shipped: Shipped::Integer(2000),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // Bridge reads it.
    Entry {
        key: BUILDS_DIFFER_SECONDS.0,
        section: Section::Timeouts,
        title: "Builds differ wait",
        description: "How long two Macs must run different builds before Bridge says so.",
        kind: Kind::Seconds { min: 5, max: 600 },
        shipped: Shipped::Seconds(45),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // An hour, and nothing measured it. Bridge reads it.
    Entry {
        key: MERGE_CLAIM_STALE_MINUTES.0,
        section: Section::Timeouts,
        title: "Merge claim stale after",
        description: "How long another Mac may hold a merge claim before Bridge draws it as stale.",
        kind: Kind::Integer { min: 5, max: 720, unit: "minutes" },
        shipped: Shipped::Integer(60),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // Bridge reads it.
    Entry {
        key: MERGE_LINE_ROTATE_SECONDS.0,
        section: Section::Timeouts,
        title: "Merge line rotation",
        description: "How long the stacked merge line rests on one repository before it moves to the next.",
        kind: Kind::Seconds { min: 5, max: 120 },
        shipped: Shipped::Seconds(15),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // Ten minutes, and nothing measured it. It is not `timeouts.sessionQuietSeconds`, which is how long
    // an idle process is kept and says nothing about a turn that went quiet.
    Entry {
        key: TURN_STUCK_MINUTES.0,
        section: Section::Timeouts,
        title: "Turn counts as stuck",
        description: "How long a running turn may show nothing before it is called stuck.",
        kind: Kind::Integer { min: 1, max: 120, unit: "minutes" },
        shipped: Shipped::Integer(10),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
];

pub const PROJECT_ARTIFACT_ARCHIVE_DAYS: Integer = Integer("retention.projectArtifactArchiveDays");
pub const PROJECT_ARTIFACT_BACKUP_FOLDER: Words = Words("retention.projectArtifactBackupFolder");

pub(super) const RETENTION: &[Entry] = &[
    Entry {
        key: PROJECT_ARTIFACT_ARCHIVE_DAYS.0,
        section: Section::Retention,
        title: "Project artifact archive age",
        description: "Days before Fleet archives an artifact without references.",
        kind: Kind::Integer { min: 1, max: 36500, unit: "days" },
        shipped: Shipped::Integer(30),
        applies: Applies::Live,
        row: Some("project-artifact-archive-age"),
        env: None,
        tip: None,
    },
    Entry {
        key: PROJECT_ARTIFACT_BACKUP_FOLDER.0,
        section: Section::Retention,
        title: "Project artifact backup folder",
        description: "Absolute folder for nightly project artifact backups. Leave blank to disable backups.",
        kind: Kind::Text,
        shipped: Shipped::Text(""),
        applies: Applies::Live,
        row: Some("project-artifact-backup-folder"),
        env: None,
        tip: None,
    },
    // Not the Job retention window: `settings.toml`'s row says why a run fired
    // by hand keeps its log on its own clock.
    Entry {
        key: RUN_LOG_DAYS.0,
        section: Section::Retention,
        title: "Hand-run logs",
        description: "How long a Check or Command run by hand from the Manifest keeps its log.",
        kind: Kind::Integer {
            min: 1,
            max: 365,
            unit: "days",
        },
        shipped: Shipped::Integer(30),
        applies: Applies::Live,
        row: Some("ad-hoc-run-log-retention"),
        env: None,
        tip: None,
    },
    // Chosen, not measured: about two quarters, long enough that a feature between releases is not
    // called unused.
    Entry {
        key: FEATURE_UNUSED_DAYS.0,
        section: Section::Retention,
        title: "Feature unused for",
        description: "How long a feature's files and its Jobs may be quiet before the Librarian proposes to retire it.",
        kind: Kind::Integer { min: 30, max: 730, unit: "days" },
        shipped: Shipped::Integer(180),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: LOGBOOK_FADE_DAYS.0,
        section: Section::Retention,
        title: "Logbook entry fades after",
        description: "How long a standing Logbook entry may go unconfirmed and unserved before it can fade. It also needs the number of Sessions below.",
        kind: Kind::Integer { min: 7, max: 365, unit: "days" },
        shipped: Shipped::Integer(30),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: LOGBOOK_FADE_SESSIONS.0,
        section: Section::Retention,
        title: "Logbook entry fades after Sessions",
        description: "How many of a repository's Sessions must have been read in that time before an unconfirmed Logbook entry fades.",
        kind: Kind::Integer { min: 5, max: 200, unit: "Sessions" },
        shipped: Shipped::Integer(20),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // The owner's disk reclaim policy of 13 Nov 2026.
    Entry {
        key: FREE_SLOT_CACHE_HOURS.0,
        section: Section::Retention,
        title: "Free slot caches",
        description: "How long a free slot goes unbuilt before Fleet removes its incremental build caches.",
        kind: Kind::Integer { min: 1, max: 72, unit: "hours" },
        shipped: Shipped::Integer(2),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: FREE_SLOT_FOLDER_HOURS.0,
        section: Section::Retention,
        title: "Free slot build folder",
        description: "How long a free slot goes unbuilt before Fleet removes its whole build folder.",
        kind: Kind::Integer { min: 1, max: 336, unit: "hours" },
        shipped: Shipped::Integer(24),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: HELD_SLOT_IDLE_HOURS.0,
        section: Section::Retention,
        title: "Held slot build folder",
        description: "How long a held slot goes unbuilt before a short disk may remove its whole build folder.",
        kind: Kind::Integer { min: 1, max: 168, unit: "hours" },
        shipped: Shipped::Integer(6),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    // The store prunes on write, and takes its bounds when Fleet opens it, so a change waits for the
    // next start. The same holds for the three below.
    Entry {
        key: TIMELINE_DAYS.0,
        section: Section::Retention,
        title: "Timeline",
        description: "How long an entry stays on the timeline. Read when Fleet starts.",
        kind: Kind::Integer { min: 1, max: 365, unit: "days" },
        shipped: Shipped::Integer(30),
        applies: Applies::AtRestart,
        row: None,
        env: None,
        tip: None,
    },
    // What a retry could still arrive after is a week.
    Entry {
        key: MAC_ACT_RUN_DAYS.0,
        section: Section::Retention,
        title: "Other Macs' acts kept",
        description: "How long Fleet remembers an act it ran for another Mac, so a retry of it is answered and not run twice. Read when Fleet starts.",
        kind: Kind::Integer { min: 1, max: 90, unit: "days" },
        shipped: Shipped::Integer(7),
        applies: Applies::AtRestart,
        row: None,
        env: None,
        tip: None,
    },
    // The page's longest span is a day, so more is kept for nothing the page draws today.
    Entry {
        key: VITALS_HOURS.0,
        section: Section::Retention,
        title: "Vitals readings kept",
        description: "How long the Vitals page keeps its readings of the machine. The page draws at most a day. Read when Fleet starts.",
        kind: Kind::Integer { min: 1, max: 168, unit: "hours" },
        shipped: Shipped::Integer(24),
        applies: Applies::AtRestart,
        row: None,
        env: None,
        tip: None,
    },
    // Chosen, not measured: a day's testing of one endpoint, with a Job's loop on top, and few enough that
    // a request's rows stay a few megabytes at their caps.
    Entry {
        key: REQUEST_RUNS.0,
        section: Section::Retention,
        title: "Runs of a saved request",
        description: "How many runs of one saved request are kept. A write past it drops the oldest. Read when Fleet starts.",
        kind: Kind::Integer { min: 20, max: 5000, unit: "runs" },
        shipped: Shipped::Integer(200),
        applies: Applies::AtRestart,
        row: None,
        env: None,
        tip: None,
    },
];
