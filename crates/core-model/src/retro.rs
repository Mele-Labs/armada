//! The small vocabularies a Job's retro is written in: which door an act came
//! through, whom a piece of friction got in the way of, where its fix lands,
//! who reads it, and where it stands with the person.
//! `docs/concepts/retro.md`.

use alloc::string::String;

/// Which door a request that moved a Job came through.
///
/// **Not [`Actor`](crate::Actor).** That says who is accountable for a move;
/// this says how the request reached Fleet, which is the only evidence Fleet
/// has for the first. A move Fleet makes on its own carries none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Via {
    /// Bridge's own request, which names itself with a header.
    Bridge,
    /// A Job on your words, which Fleet placed at the agent door.
    Job,
    /// The agent door, for a session Fleet did not place as a Job on your words: `armada mcp`
    /// in somebody's own agent session.
    Door,
    /// An HTTP request that named no caller: a script, `curl`, or an agent's
    /// shell. **Not Bridge**, which is all that absence can say.
    Http,
    /// The phone's Gateway, which names itself with the same header as Bridge.
    /// A person's own press, from their phone.
    Phone,
    /// A Job's Commander acting on its Job.
    Commander,
    /// Another of his Macs, through the Phone Gateway's signed link: a person's own press, made on that Mac.
    Mac,
}

impl Via {
    pub const ALL: &'static [Via] = &[
        Via::Bridge,
        Via::Job,
        Via::Door,
        Via::Http,
        Via::Phone,
        Via::Commander,
        Via::Mac,
    ];

    pub fn as_wire(&self) -> &'static str {
        match self {
            Via::Bridge => "bridge",
            Via::Job => "job",
            Via::Door => "door",
            Via::Http => "http",
            Via::Phone => "phone",
            Via::Commander => "commander",
            Via::Mac => "mac",
        }
    }

    pub fn from_wire(value: &str) -> Option<Via> {
        Via::ALL.iter().copied().find(|via| via.as_wire() == value)
    }

    /// Whether a person pressed something in Bridge. Every other door is an
    /// agent acting, on a person's ask or not, and Fleet cannot tell which.
    pub fn is_a_person_in_bridge(&self) -> bool {
        matches!(self, Via::Bridge)
    }

    /// Whether a person pressed it themselves, in Bridge, on their phone or on another of their Macs.
    pub fn is_a_person(&self) -> bool {
        matches!(self, Via::Bridge | Via::Phone | Via::Mac)
    }
}

/// Whom one item of a retro got in the way of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Whose {
    /// The Drone doing the work.
    Drone,
    /// A Session's agent, where a Job's retro says Drone.
    Agent,
    /// The person who owns the Job.
    Owner,
    /// Fleet itself: a gate, a Check or a rule that cost the Job and was wrong
    /// to.
    Fleet,
}

impl Whose {
    pub const ALL: &'static [Whose] = &[Whose::Drone, Whose::Agent, Whose::Owner, Whose::Fleet];

    pub fn as_wire(&self) -> &'static str {
        match self {
            Whose::Drone => "drone",
            Whose::Agent => "agent",
            Whose::Owner => "owner",
            Whose::Fleet => "fleet",
        }
    }

    pub fn from_wire(value: &str) -> Option<Whose> {
        Whose::ALL
            .iter()
            .copied()
            .find(|whose| whose.as_wire() == value)
    }
}

/// Where the fix for one item of a retro lands. **Apart from [`Whose`]**: whose
/// way a thing got in does not say which place its fix belongs in, and an item
/// names exactly one. A fix that spans two is written as two items.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LandsIn {
    /// Armada itself: Fleet or Bridge.
    Armada,
    /// The tool set a person brings: Skills, MCP servers, sub-agents, agent
    /// files, plugins, commands, the allowlist, the models list.
    Kit,
    /// The repository the Job worked on: its `armada.yml`, its tests and its
    /// code.
    Manifest,
}

impl LandsIn {
    pub const ALL: &'static [LandsIn] = &[LandsIn::Armada, LandsIn::Kit, LandsIn::Manifest];

    pub fn as_wire(&self) -> &'static str {
        match self {
            LandsIn::Armada => "armada",
            LandsIn::Kit => "kit",
            LandsIn::Manifest => "manifest",
        }
    }

    pub fn from_wire(value: &str) -> Option<LandsIn> {
        LandsIn::ALL
            .iter()
            .copied()
            .find(|lands| lands.as_wire() == value)
    }
}

/// Who reads one item of a retro, and so what can be done with it. **Apart from
/// [`LandsIn`]**: an owner's item is a fix to Armada, Kit or a repository, and
/// the other two are a line somebody is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LessonReader {
    /// The person who owns the Job. He resolves it now with a Job, or files it.
    Owner,
    /// Later Jobs of the repository. He keeps it as a Logbook line or drops it.
    FutureJobs,
    /// The first mate. He keeps it or drops it.
    FirstMate,
}

impl LessonReader {
    pub const ALL: &'static [LessonReader] = &[LessonReader::Owner, LessonReader::FutureJobs, LessonReader::FirstMate];

    pub fn as_wire(&self) -> &'static str {
        match self {
            LessonReader::Owner => "owner",
            LessonReader::FutureJobs => "future_jobs",
            LessonReader::FirstMate => "first_mate",
        }
    }

    pub fn from_wire(value: &str) -> Option<LessonReader> {
        LessonReader::ALL.iter().copied().find(|reader| reader.as_wire() == value)
    }
}

/// Where a retro item stands with the person who reads it.
///
/// **Apart from where its fix lands.** `Agreed` is a fix on its way, a Job
/// started or an issue filed, and `Accepted` a line kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LessonState {
    /// Nobody has answered it. Every item starts here.
    Open,
    /// Agreed: a Job was started for it, or an issue filed.
    Agreed,
    /// Kept: a Logbook line or the first mate's, and a Kit item answered before 1 Dec 2026.
    Accepted,
    /// Disagreed with. The row stays.
    Discarded,
}

impl LessonState {
    pub const ALL: &'static [LessonState] = &[
        LessonState::Open,
        LessonState::Agreed,
        LessonState::Accepted,
        LessonState::Discarded,
    ];

    pub fn as_wire(&self) -> &'static str {
        match self {
            LessonState::Open => "open",
            LessonState::Agreed => "agreed",
            LessonState::Accepted => "accepted",
            LessonState::Discarded => "discarded",
        }
    }

    pub fn from_wire(value: &str) -> Option<LessonState> {
        LessonState::ALL
            .iter()
            .copied()
            .find(|state| state.as_wire() == value)
    }
}

/// A change to Kit a retro item carries, which pressing Accept applies.
///
/// **A closed set of changes and never a string of prose.** An item's text is
/// words for a person, and Accept cannot guess a command out of them; a change
/// is what Fleet copied off a refusal the record shows. Only commands today.
/// The models list is resolved from the harness at start and has no stored tier
/// to change, so no variant here names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// Allow this command in every Job on this machine. `command` is the
    /// command as the Kit allowlist keeps it: a refused command, or one of its
    /// leading cuts.
    AllowCommand { command: String },
}

impl Change {
    /// The spelling `kind` has on the wire and in the store.
    pub fn kind(&self) -> &'static str {
        match self {
            Change::AllowCommand { .. } => "allow_command",
        }
    }

    /// The change a stored `kind` and `command` spell, or `None` for a kind
    /// nothing here knows.
    pub fn from_parts(kind: &str, command: String) -> Option<Change> {
        match kind {
            "allow_command" => Some(Change::AllowCommand { command }),
            _ => None,
        }
    }
}
