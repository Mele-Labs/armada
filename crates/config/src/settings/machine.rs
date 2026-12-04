//! Which agent CLI a Drone runs as and on what `PATH`, the switches that turn
//! a behaviour on or off, the programs Bridge opens a file or a folder in, where
//! a Job's terminal and a pull request link open, and the name this machine goes by.

use super::{Applies, Entry, Flag, Integer, Json, Kind, List, Options, Section, Shipped, Words};

pub const HARNESS_AGENT: Words = Words("harness.agent");
pub const HARNESS_BINARY_PATH: Words = Words("harness.binaryPath");
pub const HARNESS_DRONE_PATH: List = List("harness.dronePath");
/// Whether a hosted Job asks the CLI for its thinking summaries. Off, a print-mode CLI sends every
/// thinking block empty and the thread shows only that the agent thought.
pub const HARNESS_THINKING_SUMMARIES: Flag = Flag("harness.thinkingSummaries");

pub const WORDS_CAN_ACT: Flag = Flag("features.onYourWordsCanAct");
pub const DRAFT_PULL_REQUESTS: Flag = Flag("features.draftPullRequests");
/// Whether Fleet checks each commit a Job pushes in the shared Check bay, and refuses a Job builds in its own slot.
pub const CHECK_BAY: Flag = Flag("features.checkBay");
/// Whether the commits the Check bay passes on offered branches board the train, which Fleet builds into a kept snapshot.
pub const TRAIN: Flag = Flag("features.train");
/// Whether Fleet runs the train in a second, hot-patched window beside the app: a debug Bridge built under dx.
pub const HOT_WINDOW: Flag = Flag("features.hotWindow");
/// Where dioxus-cli's `dx` is, which serves the hot window. Blank is `dioxus-cli/bin/dx` in Armada's support folder.
pub const HOT_WINDOW_DX: Words = Words("features.hotWindowDx");
pub const OPEN_GUIDES_FIRST_TIME: Flag = Flag("features.openGuidesFirstTime");
pub const WORKFLOWS: Flag = Flag("features.workflows");
pub const DISPUTE_REVIEWS: Flag = Flag("features.disputeReviews");
/// Whether a Job may run a quiz through Fleet: off, `quiz` is refused and no round is drawn.
pub const QUIZZES: Flag = Flag("features.quizzes");
/// Whether Fleet sorts his messages into asks and tells each Job's story.
pub const JOB_STORY: Flag = Flag("features.jobStory");
/// Whether Fleet keeps a project's feature catalog and hands a Job its pages.
pub const FEATURE_CATALOG: Flag = Flag("features.featureCatalog");
/// The Fleet notices switched off for every Job, by their words (`ipc::Notice::word`): a JSON list of words.
pub const NOTICES_OFF: Json = Json("features.noticesOff");
/// When the librarian runs: `on_press` (the shipped one), `after_merges` or `nightly`.
pub const LIBRARIAN_RUNS: Words = Words("features.librarianRuns");
/// Which of the librarian's parts run, by name.
pub const LIBRARIAN_PARTS: List = List("features.librarianParts");
/// How many model calls the librarian may make in a night.
pub const LIBRARIAN_MODEL_SHARE: Integer = Integer("features.librarianModelShare");
/// How many model calls his asks of the librarian may make in a night, apart from Catch up's share.
pub const LIBRARIAN_ASK_SHARE: Integer = Integer("features.librarianAskShare");
/// Whether Fleet reads the close of an agent's reply for something it asks, and raises a Needs you item for it.
pub const READ_REPLIES_FOR_NEEDS: Flag = Flag("features.readRepliesForNeeds");
/// Read by Bridge alone: whether a job needing the owner posts a macOS notification.
pub const NOTIFICATIONS: Flag = Flag("features.notifications");
/// Read by Bridge alone: whether moves and presses make their quiet sound.
pub const UI_SOUNDS: Flag = Flag("features.uiSounds");
/// Read by Bridge alone: whether Bridge's windows hold still, as they do under the Mac's own Reduce Motion.
pub const REDUCE_MOTION: Flag = Flag("features.reduceMotion");
/// Read by Bridge alone: whether Armada claims `armada://` from the OS and opens a pull request's review from a link.
pub const DEEP_LINKS: Flag = Flag("features.deepLinks");
/// The folders every session may reach past its slots with no card, and the ones it may not:
/// `ipc::reach_folders`. Written by an "always" answer on a session's card.
pub const REACH_FOLDERS: Json = Json("features.reachFolders");

/// The workflows switched off, for this machine and for one repository: `ipc::workflows_off`.
/// Kept in settings.json and never in a repository's checkout.
pub const WORKFLOWS_OFF: Json = Json("workflows.off");

pub const EDITOR_COMMAND: Words = Words("editor.command");
pub const TERMINAL_APP: Words = Words("terminal.app");
pub const TERMINAL_COMMAND: Words = Words("terminal.command");

pub const OPEN_PULL_REQUESTS_IN: Words = Words("links.openPullRequestsIn");

pub const MACHINE_NAME: Words = Words("machine.name");

pub const ACCOUNT_CLIENT_ID: Words = Words("account.clientId");

/// When the librarian may run. `on_press` is the only one Fleet honours until the owner changes it.
pub const LIBRARIAN_RUN_MODES: &[&str] = &["on_press", "after_merges", "nightly"];

/// The librarian's parts, as `features.librarianParts` names them.
/// `fleet::feature_library::librarian::Part` is the same list in code, and a test holds the two together.
pub const LIBRARIAN_PART_NAMES: &[&str] =
    &["floor_plans", "links", "decisions", "health", "drift", "retire", "glossary", "since_you_looked", "gists", "pictures"];

/// The parts on as it ships: every one but `pictures`, which starts a headless browser for each feature and stays
/// off until its capture is proven on a running app.
pub const LIBRARIAN_PARTS_SHIPPED: &[&str] =
    &["floor_plans", "links", "decisions", "health", "drift", "retire", "glossary", "since_you_looked", "gists"];

/// The terminal programs Bridge knows how to open a folder in, and the one
/// that runs `terminal.command` instead.
pub const TERMINALS: &[&str] = &["Terminal", "iTerm", "Ghostty", "Warp", "WezTerm", "Custom"];

/// Where a pull request link opens: Bridge's own panel, or the default browser.
pub const PULL_REQUEST_PLACES: &[&str] = &["armada", "browser"];

pub(super) const HARNESS: &[Entry] = &[
    // One adapter exists, so one choice; it is real plumbing so a second adapter
    // is a new option rather than a new setting.
    Entry {
        key: HARNESS_AGENT.0,
        section: Section::Harness,
        title: "Agent",
        description: "Which agent CLI Drones, the Judge and Jobs run as.",
        kind: Kind::Choice(Options::Harnesses),
        shipped: Shipped::Supplied,
        applies: Applies::AtRestart,
        row: Some("agentharness-binary-path-and-version-pin"),
        env: None,
        tip: None,
    },
    // The default is the CLI as installed on `PATH`, a name only `adapters` may
    // spell. Fleet refuses to start where nothing runnable is there, before it
    // takes a port: `armada::agent` says why both names are probed.
    Entry {
        key: HARNESS_BINARY_PATH.0,
        section: Section::Harness,
        title: "Agent program",
        description: "The agent CLI's program: a name looked up on a Drone's PATH, or a path. Fleet will not start if nothing runnable is there.",
        kind: Kind::Text,
        shipped: Shipped::Supplied,
        applies: Applies::AtRestart,
        row: Some("agentharness-binary-path-and-version-pin"),
        env: Some("ARMADA_AGENT_BINARY"),
        tip: None,
    },
    // The system directories, always last; the per-user ones and Fleet's own
    // `PATH` go before them — `armada::serve::drone_path_with`.
    Entry {
        key: HARNESS_DRONE_PATH.0,
        section: Section::Harness,
        title: "Drone PATH",
        description: "The system directories at the end of a Drone's PATH, in order. Your own directories and Fleet's PATH come before them.",
        kind: Kind::TextList,
        shipped: Shipped::TextList(&[
            "/usr/local/bin",
            "/opt/homebrew/bin",
            "/usr/bin",
            "/bin",
            "/usr/sbin",
            "/sbin",
        ]),
        applies: Applies::AtRestart,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: HARNESS_THINKING_SUMMARIES.0,
        section: Section::Harness,
        title: "Show what a Job reasoned",
        description: "A Job's thread shows a short summary of what the agent reasoned before it acted. Off, the thread shows only that it thought.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(true),
        applies: Applies::Live,
        row: Some("harness-thinking-summaries"),
        env: None,
        tip: None,
    },
];

pub(super) const FEATURES: &[Entry] = &[
    // Enabled: resolved once like every other Machine setting — `#943`.
    Entry {
        key: WORDS_CAN_ACT.0,
        section: Section::Features,
        title: "Jobs on your words can act",
        description: "A Job started on your words may change things when you ask it to, such as dispatching a Job or answering a call. Off, it only reads.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(true),
        applies: Applies::Live,
        row: Some("action-authority-tier-1-redirect-enabled-vs-read-only"),
        env: None,
        tip: None,
    },
    Entry {
        key: DRAFT_PULL_REQUESTS.0,
        section: Section::Features,
        title: "Open pull requests as drafts",
        description: "A Job's pull request opens as a draft unless the workflow, armada.yml or the Job says otherwise.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(false),
        applies: Applies::Live,
        row: Some("pull-request-mode-ready-draft"),
        env: None,
        tip: None,
    },
    Entry {
        key: CHECK_BAY.0,
        section: Section::Features,
        title: "Check pushes in the Check bay",
        description: "Each commit a Job pushes is checked once in a shared bay with a warm build, and a Job is refused builds in its own slot. Applies to repositories whose armada.yml names a check_bay.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(false),
        applies: Applies::Live,
        row: Some("check-bay"),
        env: None,
        tip: None,
    },
    Entry {
        key: TRAIN.0,
        section: Section::Features,
        title: "Board checked pushes onto the train",
        description: "A push to an offered branch that passes the Check bay boards the train, and Fleet builds the train into a snapshot a couple of minutes after the last car boards. You swap onto it. Needs the Check bay on.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(false),
        applies: Applies::Live,
        row: Some("train"),
        env: None,
        tip: None,
    },
    Entry {
        key: HOT_WINDOW.0,
        section: Section::Features,
        title: "Open the train in a hot window",
        description: "A second window beside the app, a debug build of the train under dx serve --hot-patch, takes each car within seconds of it boarding. Your app is untouched until you swap onto the train's build. Needs the train on and dioxus-cli 0.7.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(false),
        applies: Applies::Live,
        row: Some("hot-window"),
        env: None,
        tip: None,
    },
    Entry {
        key: HOT_WINDOW_DX.0,
        section: Section::Features,
        title: "dx for the hot window",
        description: "The path to dioxus-cli's dx, 0.7. Blank is dioxus-cli/bin/dx in Armada's support folder. The dx on PATH is not read.",
        kind: Kind::Text,
        shipped: Shipped::Text(""),
        applies: Applies::Live,
        row: Some("hot-window"),
        env: None,
        tip: None,
    },
    Entry {
        key: WORKFLOWS.0,
        section: Section::Features,
        title: "Workflows for Jobs",
        description: "A Job can follow a workflow: the proposer picks one, and the thread shows its steps. Off, every Job is a plain one.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(true),
        applies: Applies::Live,
        row: Some("session-workflows"),
        env: None,
        tip: None,
    },
    Entry {
        key: READ_REPLIES_FOR_NEEDS.0,
        section: Section::Features,
        title: "Read replies for needs",
        description: "Fleet reads the end of an agent's reply and raises a Needs you item when it sounds like a question for you. Off, only what the agent lists or asks through a card appears.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(true),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: DISPUTE_REVIEWS.0,
        section: Section::Features,
        title: "Dispute reviews",
        description: "A job that disputes a Fleet notice starts a review job in Armada, and Fleet reads replies for pushback. Off, the dispute is kept and nothing starts.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(false),
        applies: Applies::Live,
        row: Some("dispute-reviews"),
        env: None,
        tip: None,
    },
    Entry {
        key: QUIZZES.0,
        section: Section::Features,
        title: "Quizzes",
        description: "A Job can put rounds of questions to you through a quiz. Off, Fleet refuses a round and Bridge draws no question card.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(true),
        applies: Applies::Live,
        row: Some("quizzes"),
        env: None,
        tip: None,
    },
    Entry {
        key: JOB_STORY.0,
        section: Section::Features,
        title: "Job story",
        description: "Fleet sorts your messages into asks and keeps each Job's story. Off, nothing is sorted and Bridge draws no Story tab.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(true),
        applies: Applies::Live,
        row: Some("job-story-switch"),
        env: None,
        tip: None,
    },
    Entry {
        key: FEATURE_CATALOG.0,
        section: Section::Features,
        title: "Feature catalog",
        description: "Fleet keeps each project's feature catalog and hands a Job the pages of the features it works in. Off, nothing is kept or handed and Bridge draws no Project place.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(true),
        applies: Applies::Live,
        row: Some("feature-catalog-switch"),
        env: None,
        tip: None,
    },
    Entry {
        key: NOTICES_OFF.0,
        section: Section::Features,
        title: "Notices switched off",
        description: "Fleet notices no Job is sent, by their words, such as pr_checks_failed.",
        kind: Kind::Json,
        shipped: Shipped::Nothing,
        applies: Applies::Live,
        row: Some("notices-switched-off"),
        env: None,
        tip: None,
    },
    Entry {
        key: OPEN_GUIDES_FIRST_TIME.0,
        section: Section::Features,
        title: "Open guides the first time",
        description: "A guide opens by itself the first time you meet what it explains. Off, guides open only when you ask.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(true),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: NOTIFICATIONS.0,
        section: Section::Features,
        title: "Notifications",
        description: "A macOS notification when a job needs you and Bridge is not in front. The dock count shows either way.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(true),
        applies: Applies::Live,
        row: Some("notification-routing-in-app-vs-os-per-event-type"),
        env: None,
        tip: None,
    },
    Entry {
        key: UI_SOUNDS.0,
        section: Section::Features,
        title: "Interface sounds",
        description: "A quiet tick when you move through a list or press a control.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(true),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: REDUCE_MOTION.0,
        section: Section::Features,
        title: "Reduce motion",
        description: "Stops Armada's animations. Nothing else on this Mac changes.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(false),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: DEEP_LINKS.0,
        section: Section::Features,
        title: "Open pull request links",
        description: "A link that starts armada://pull opens Bridge on that pull request's review. Off, Armada does not claim the link from macOS and ignores one it is handed.",
        kind: Kind::Boolean,
        shipped: Shipped::Boolean(true),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: REACH_FOLDERS.0,
        section: Section::Features,
        title: "Folders jobs reach",
        description: "Folders outside its slots a job may read and write with no card, and folders it may not.",
        kind: Kind::Json,
        shipped: Shipped::Nothing,
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: WORKFLOWS_OFF.0,
        section: Section::Workflows,
        title: "Workflows switched off",
        description: "Workflows a Job is not offered and cannot be given, on this machine or in one repository.",
        kind: Kind::Json,
        shipped: Shipped::Nothing,
        applies: Applies::Live,
        row: Some("workflows-switched-off"),
        env: None,
        tip: None,
    },
    // The three librarian rows, `runs` first as the switch. **On press until the owner changes it** (the owner, 18 Nov 2026).
    Entry {
        key: LIBRARIAN_RUNS.0,
        section: Section::Features,
        title: "Librarian runs",
        description: "When Fleet keeps a project's feature catalog current. On press, Fleet runs it only when you press Catch up. After merges and nightly are not run until you choose them.",
        kind: Kind::Choice(Options::Fixed(LIBRARIAN_RUN_MODES)),
        shipped: Shipped::Text("on_press"),
        applies: Applies::Live,
        row: Some("librarian"),
        env: None,
        tip: None,
    },
    Entry {
        key: LIBRARIAN_PARTS.0,
        section: Section::Features,
        title: "Librarian parts",
        description: "The parts a run does, one a line: floor_plans, links, decisions, health, drift, retire, glossary, since_you_looked, gists, pictures. pictures is off as it ships. A name that is no part is ignored.",
        kind: Kind::TextList,
        shipped: Shipped::TextList(LIBRARIAN_PARTS_SHIPPED),
        applies: Applies::Live,
        row: Some("librarian"),
        env: None,
        tip: None,
    },
    Entry {
        key: LIBRARIAN_MODEL_SHARE.0,
        section: Section::Features,
        title: "Librarian model share",
        description: "How many model calls the librarian's model-written parts may make in one night. Zero leaves those parts to a press.",
        kind: Kind::Integer { min: 0, max: 500, unit: "calls a night" },
        shipped: Shipped::Integer(20),
        applies: Applies::Live,
        row: Some("librarian"),
        env: None,
        tip: None,
    },
    Entry {
        key: LIBRARIAN_ASK_SHARE.0,
        section: Section::Features,
        title: "Librarian asks",
        description: "How many model calls your asks of the librarian may make in one night, for each project. Rank with the librarian spends from it too. Zero turns asking off.",
        kind: Kind::Integer { min: 0, max: 500, unit: "calls a night" },
        shipped: Shipped::Integer(40),
        applies: Applies::Live,
        row: Some("librarian"),
        env: None,
        tip: None,
    },
];

pub(super) const EDITOR: &[Entry] = &[Entry {
    key: EDITOR_COMMAND.0,
    section: Section::Editor,
    title: "Editor command",
    description: "The command Bridge opens a file with, {file} and {line} filled in, as `code -g {file}:{line}`. Blank uses $VISUAL, then $EDITOR, then the system's default.",
    kind: Kind::Text,
    shipped: Shipped::Text(""),
    applies: Applies::Live,
    row: None,
    env: None,
    tip: None,
}];

pub(super) const TERMINAL: &[Entry] = &[
    Entry {
        key: TERMINAL_APP.0,
        section: Section::Terminal,
        title: "Terminal",
        description:
            "The terminal Bridge opens a Job's worktree in. Custom runs the command below.",
        kind: Kind::Choice(Options::Fixed(TERMINALS)),
        shipped: Shipped::Text("Terminal"),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
    Entry {
        key: TERMINAL_COMMAND.0,
        section: Section::Terminal,
        title: "Terminal command",
        description:
            "The command Bridge runs to open a folder when the terminal is Custom, {dir} filled in.",
        kind: Kind::Text,
        shipped: Shipped::Text(""),
        applies: Applies::Live,
        row: None,
        env: None,
        tip: None,
    },
];

pub(super) const LINKS: &[Entry] = &[Entry {
    key: OPEN_PULL_REQUESTS_IN.0,
    section: Section::Links,
    title: "Open pull requests in",
    description: "Where every pull request link in Bridge opens.",
    kind: Kind::Choice(Options::Fixed(PULL_REQUEST_PLACES)),
    shipped: Shipped::Text("armada"),
    applies: Applies::Live,
    row: None,
    env: None,
    tip: None,
}];

pub(super) const MACHINE: &[Entry] = &[Entry {
    key: MACHINE_NAME.0,
    section: Section::Machine,
    title: "Machine name",
    description: "How the other machines signed in to your account name this one. Blank uses the host's name.",
    kind: Kind::Text,
    shipped: Shipped::Text(""),
    applies: Applies::Live,
    row: Some("machine-name"),
    env: None,
    tip: None,
}];

pub(super) const ACCOUNT: &[Entry] = &[Entry {
    key: ACCOUNT_CLIENT_ID.0,
    section: Section::Account,
    title: "Sign-in app",
    description: "The client id of the OAuth app Armada signs in with. Blank leaves sign-in unavailable until an app is registered.",
    kind: Kind::Text,
    shipped: Shipped::Text(""),
    applies: Applies::Live,
    row: Some("account-client-id"),
    env: None,
    tip: None,
}];

