//! The values a person sets for how work behaves, and the layer each one came from. **Only what a
//! layer sets is held**, so a key nobody spoke of falls through to the next layer.
//!
//! A [`Values`] is what a Project's file, Kit's `values.yml`, a Machine's settings or a repository's
//! Manifest say. Laying them over each other, the nearest winning, is `config::values`'s.

use alloc::collections::BTreeMap;
use alloc::string::String;

use crate::policy::AutoMerge;
use crate::workflow::PrMode;

/// The fewest Jobs a Job may run at once below it.
pub const FEWEST_JOBS_AT_ONCE: u8 = 1;
/// The most Jobs a Job may run at once below it.
pub const MOST_JOBS_AT_ONCE: u8 = 8;
/// How many run at once where no layer says: the owner's number of 30 Nov 2026.
pub const SHIPPED_JOBS_AT_ONCE: u8 = 2;

/// The values one layer sets. `None` is that layer saying nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Values {
    pub pr_mode: Option<PrMode>,
    pub auto_merge: Option<AutoMerge>,
    /// The model an agent run that reviews work runs on, as the agent spells it.
    pub review_model: Option<String>,
    pub look: Look,
    /// The tracker a Project names for its issues and for the Jobs in it. **Only a Project's layer sets one**:
    /// Kit has none, and a repository's is its Manifest's own block, which is not held here.
    pub tracker: Option<TrackerNamed>,
    /// How the Operator reviews work before it reaches the person, a kind at a time. **A layer sets only the kinds
    /// it names**: one it leaves out falls through to the next layer, and no layer naming it is Off.
    pub reviews: ReviewsNamed,
    /// Whether a Job that a Job or the Operator starts begins at once or waits on the person's start card.
    pub agent_starts: Option<AgentStarts>,
    /// How many of the Jobs one Job started run at once. **A layer that sets it is a number from
    /// [`FEWEST_JOBS_AT_ONCE`] to [`MOST_JOBS_AT_ONCE`]**; a Job's own, set with `change_places`, is read ahead of every layer.
    pub jobs_at_once: Option<u8>,
    /// How a Job in the Project lands its work. **Unset at every layer is the delivery question**, put to the person
    /// once and kept as the Project's value.
    pub delivery: Option<DeliverySetting>,
    /// The workflows a Project switches off for the Jobs in it, by id, in the order they were switched off. **Only a
    /// Project's layer sets one**: the Machine's and each repository's are `workflows.off` in settings.json. Off wins,
    /// so a Project can add to them and never take one away.
    pub workflows_off: alloc::vec::Vec<String>,
    /// The review tools, by id, Fleet offers to run when a pull request it has not seen opens in one of the Project's
    /// repositories. **Only a Project's layer sets one.** Empty offers nothing.
    pub review_on_new_pr: alloc::vec::Vec<String>,
    /// What a Job may do to the Project's board, a kind of change at a time. **Only a Project's layer sets it**, and a
    /// kind it leaves out is [`BoardAct::shipped`].
    pub jobs_may_change: JobsMayChange,
}

/// What a Job's change of one kind to its Project's board does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobsMay {
    /// Held as a proposal until the person approves or dismisses it.
    Ask,
    /// Written into the Project's file at once.
    Add,
    /// Refused.
    Off,
}

impl JobsMay {
    pub const ALL: &'static [JobsMay] = &[JobsMay::Ask, JobsMay::Add, JobsMay::Off];

    pub fn as_wire(self) -> &'static str {
        match self {
            JobsMay::Ask => "ask",
            JobsMay::Add => "add",
            JobsMay::Off => "off",
        }
    }

    pub fn from_wire(word: &str) -> Option<JobsMay> {
        JobsMay::ALL.iter().copied().find(|may| may.as_wire() == word)
    }
}

/// A kind of change a Job makes to its Project's board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardAct {
    Layout,
    Metrics,
    Pinned,
    Noting,
    Settling,
}

impl BoardAct {
    pub const ALL: &'static [BoardAct] = &[BoardAct::Layout, BoardAct::Metrics, BoardAct::Pinned, BoardAct::Noting, BoardAct::Settling];

    pub fn as_wire(self) -> &'static str {
        match self {
            BoardAct::Layout => "layout",
            BoardAct::Metrics => "metrics",
            BoardAct::Pinned => "pinned",
            BoardAct::Noting => "noting",
            BoardAct::Settling => "settling",
        }
    }

    /// What a Project that says nothing of the kind lets a Job do: **noting a decision goes on at once**, since it
    /// only adds a question he answers, and every other kind asks.
    pub fn shipped(self) -> JobsMay {
        match self {
            BoardAct::Noting => JobsMay::Add,
            _ => JobsMay::Ask,
        }
    }
}

/// The kinds of board change a Project names. `None` is the Project saying nothing of the kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JobsMayChange {
    pub layout: Option<JobsMay>,
    pub metrics: Option<JobsMay>,
    pub pinned: Option<JobsMay>,
    pub noting: Option<JobsMay>,
    pub settling: Option<JobsMay>,
}

impl JobsMayChange {
    /// What the Project names for `act`, else what ships.
    pub fn of(&self, act: BoardAct) -> JobsMay {
        self.named(act).unwrap_or_else(|| act.shipped())
    }

    pub fn named(&self, act: BoardAct) -> Option<JobsMay> {
        match act {
            BoardAct::Layout => self.layout,
            BoardAct::Metrics => self.metrics,
            BoardAct::Pinned => self.pinned,
            BoardAct::Noting => self.noting,
            BoardAct::Settling => self.settling,
        }
    }

    pub fn name(&mut self, act: BoardAct, may: Option<JobsMay>) {
        match act {
            BoardAct::Layout => self.layout = may,
            BoardAct::Metrics => self.metrics = may,
            BoardAct::Pinned => self.pinned = may,
            BoardAct::Noting => self.noting = may,
            BoardAct::Settling => self.settling = may,
        }
    }
}

/// How a Job's work lands, as a Project or Kit sets it. `Ask` is the person saying the question is theirs to put each time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliverySetting {
    /// Open a pull request, watch ci and merge it.
    AutoLand,
    /// Open a pull request and leave the merge to the person.
    OpenPr,
    /// Keep the work on the branch; no pull request.
    KeepLocal,
    /// Put the delivery question to the person, and keep nothing from the answer.
    Ask,
}

impl DeliverySetting {
    pub const ALL: &'static [DeliverySetting] =
        &[DeliverySetting::AutoLand, DeliverySetting::OpenPr, DeliverySetting::KeepLocal, DeliverySetting::Ask];

    pub fn as_wire(self) -> &'static str {
        match self {
            DeliverySetting::AutoLand => "auto_land",
            DeliverySetting::OpenPr => "open_pr",
            DeliverySetting::KeepLocal => "keep_local",
            DeliverySetting::Ask => "ask",
        }
    }

    pub fn from_wire(word: &str) -> Option<DeliverySetting> {
        DeliverySetting::ALL.iter().copied().find(|setting| setting.as_wire() == word)
    }
}

/// What happens to a Job that an agent starts: a Job one starts, a lifecycle rule that starts one, or the Operator.
/// **A Job the person starts himself is never held by this.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AgentStarts {
    /// The Job begins running.
    #[default]
    AtOnce,
    /// The Job waits on the person's start card.
    AskMe,
}

impl AgentStarts {
    pub const ALL: &'static [AgentStarts] = &[AgentStarts::AtOnce, AgentStarts::AskMe];

    pub fn as_wire(self) -> &'static str {
        match self {
            AgentStarts::AtOnce => "at_once",
            AgentStarts::AskMe => "ask_me",
        }
    }

    pub fn from_wire(word: &str) -> Option<AgentStarts> {
        AgentStarts::ALL.iter().copied().find(|mode| mode.as_wire() == word)
    }
}

/// What the Operator does with a Job's plan, pull request or walk before the person sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReviewMode {
    /// The item reaches the person as it is.
    #[default]
    Off,
    /// One reading call reviews it, and the item reaches the person with the findings.
    Review,
    /// As `Review`, and where the review finds nothing the Operator approves it itself.
    ReviewAndApprove,
}

impl ReviewMode {
    pub const ALL: &'static [ReviewMode] = &[ReviewMode::Off, ReviewMode::Review, ReviewMode::ReviewAndApprove];

    pub fn as_wire(self) -> &'static str {
        match self {
            ReviewMode::Off => "off",
            ReviewMode::Review => "review",
            ReviewMode::ReviewAndApprove => "review_and_approve",
        }
    }

    pub fn from_wire(word: &str) -> Option<ReviewMode> {
        ReviewMode::ALL.iter().copied().find(|mode| mode.as_wire() == word)
    }
}

/// What the Operator does with a walk. **Never approves**: a walk is the person's to look at, so the type has
/// no word for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WalkReview {
    #[default]
    Off,
    Review,
}

impl WalkReview {
    pub const ALL: &'static [WalkReview] = &[WalkReview::Off, WalkReview::Review];

    pub fn as_wire(self) -> &'static str {
        match self {
            WalkReview::Off => "off",
            WalkReview::Review => "review",
        }
    }

    pub fn from_wire(word: &str) -> Option<WalkReview> {
        WalkReview::ALL.iter().copied().find(|mode| mode.as_wire() == word)
    }
}

/// How each kind of work is reviewed. Everything is Off until a layer says otherwise.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reviews {
    pub plans: ReviewMode,
    pub pull_requests: ReviewMode,
    pub walks: WalkReview,
}

/// The kinds of review one layer names. `None` is that layer saying nothing about the kind, so it falls through
/// to the next layer. **Naming no kind is the same as no block.**
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReviewsNamed {
    pub plans: Option<ReviewMode>,
    pub pull_requests: Option<ReviewMode>,
    pub walks: Option<WalkReview>,
}

/// A tracker as a layer wrote it: the provider where it named one, and every other key as written, for that
/// provider to read. **No provider is the forge's own.** The same shape as the Manifest's `tracker:` block.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackerNamed {
    pub provider: Option<String>,
    pub keys: BTreeMap<String, String>,
}

/// How Bridge looks. Fleet keeps and serves the words, and Bridge decides what each names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub layout: Option<String>,
    pub theme: Option<String>,
    /// `compact`, `default` or `roomy`.
    pub density: Option<String>,
    /// Where each block of the project's dashboard stands. **A project's own and none of the layers' to lay over**:
    /// a project that saved none has none, and Bridge draws its preset.
    pub board: Option<Board>,
    /// The live metrics the project's dashboard reads, in the file's order. **A project's own**, as the board is: empty
    /// is none kept.
    pub metrics: alloc::vec::Vec<crate::MetricRecipe>,
    /// The commands pinned to the board's Checks block, in the file's order. **A project's own**: empty is none.
    pub pinned: alloc::vec::Vec<crate::PinnedCommand>,
    /// The decisions the project waits on him for, open and settled, in the order noted. **A project's own**.
    pub decisions: alloc::vec::Vec<crate::ProjectDecision>,
}

/// A project's dashboard board, as it is kept.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Board {
    pub blocks: alloc::vec::Vec<BoardBlock>,
}

/// One block of the board. `kind` and `view` are Bridge's words, **kept as written whether or not this build knows
/// them**, so a block kind a later Bridge adds survives a save by this one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoardBlock {
    pub kind: String,
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub h: u8,
    pub view: String,
}

impl Values {
    /// Whether the layer sets nothing at all.
    pub fn is_empty(&self) -> bool {
        *self == Values::default()
    }
}

/// Where a value came from, from the furthest layer to the nearest. **The nearest that sets a key
/// wins**: a Job's own over its Project's, a Project's over its repository's, then Kit's, the
/// Machine's and last the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    Default,
    Machine,
    Kit,
    Repository,
    Project,
    Job,
}

impl Layer {
    pub const ALL: &'static [Layer] = &[Layer::Default, Layer::Machine, Layer::Kit, Layer::Repository, Layer::Project, Layer::Job];

    pub fn as_wire(self) -> &'static str {
        match self {
            Layer::Default => "default",
            Layer::Machine => "machine",
            Layer::Kit => "kit",
            Layer::Repository => "repository",
            Layer::Project => "project",
            Layer::Job => "job",
        }
    }

    pub fn from_wire(word: &str) -> Option<Layer> {
        Layer::ALL.iter().copied().find(|layer| layer.as_wire() == word)
    }
}
