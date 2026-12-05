//! What a Session is doing, read from what Fleet observed and never from the agent saying so.
//! `docs/concepts/session.md`, *What a Session is doing*.
//!
//! **Nothing here needs the agent to call a tool.** A turn that ended on a message to the person is a
//! reply; `done_since` is a done; a running turn that nothing has been heard from is stuck. The agent's
//! own `waiting_for` and `all_done` only add detail, so a Session that never makes either call still
//! reaches the person. Pure: every fact is passed in, so each rule is read and tested without a Fleet.
//!
//! **A reply that only tells is a standing; a reply that asks is an item.** One that only reports is the
//! unread mark under Idle that Bridge draws. One whose close asks him something ([`Seen::asks`]) is a
//! line in Needs you, unless the agent already asked through a tool. A done asks him whether to end the
//! Session, so it is an item too. So is the first reply after a Fleet tell that the language model reads
//! as turning it down ([`Seen::tell`]): `refused:<tell sent at>`, with the sentence that says no.
//!
//! **The stuck threshold is its own** (`timeouts.turnStuckMinutes`), not `timeouts.sessionQuietSeconds`, which
//! is how long an idle process is kept and says nothing about a turn that went quiet.

use std::time::Duration;

use ipc::{Instant, SessionStanding, WaitingAct, WaitingActKind, WaitingItem, WaitingOption, WaitingSource};

/// The shipped `timeouts.turnStuckMinutes`, for the tests of [`standing`], which is handed the bound.
#[cfg(any(test, feature = "test-support"))]
pub const STUCK_AFTER: Duration = Duration::from_secs(10 * 60);

/// The facts a Session's standing is read from.
pub struct Seen<'a> {
    /// A turn is running: how long since anything was heard from it. `None` between turns.
    pub running: Option<Duration>,
    /// A subagent of it is still at work, which a turn that ended to wait on it does not say.
    pub subagents: bool,
    /// The turn is held on a question or a permission nobody has answered. It is waiting on the
    /// person, which is not the same as stuck.
    pub held: bool,
    /// The agent already put its question to the person through a tool: an item of its own, a card, a
    /// permission or a window question is open. Its reply then raises no item of its own.
    pub called: bool,
    /// How the last turn ended while nothing has followed it: when, and the end of what the agent
    /// last said to the person ([`tail`]).
    pub turn_end: Option<(&'a str, &'a str)>,
    /// When the person last wrote to the Session.
    pub spoke: Option<&'a str>,
    /// The last words to reach the Session before its turn ended were another Job's. What its reply asks is that
    /// Job's to answer, not the person's.
    pub to_a_job: bool,
    /// When the agent said nothing is left, if that still stands.
    pub done: Option<&'a str>,
    /// Items the person dismissed for good.
    pub dismissed: &'a [String],
    /// The sentence of a reply that asks, if one does: the reader `asks_model::SHIPPED` names, or the
    /// rules of `asks::asking_line` until the model is loaded.
    pub asks: &'a dyn Fn(&str) -> Option<String>,
    /// Every ask of the reply and the agent's follow-ups, by the sentence readers of `extracting`,
    /// while they are in force: `None` while they are not. The reader gives `None` for a reply it has
    /// not read yet, and the item then comes from [`Seen::asks`] as the first of the reply's asks.
    pub extracted: Option<&'a dyn Fn(&str) -> Option<super::extracting::Extracted>>,
    /// The Fleet tell this reply is the first after, if it is one whose refusal is read.
    pub tell: Option<Told<'a>>,
}

/// A Fleet tell whose refusal in prose is read, and the reader.
pub struct Told<'a> {
    /// When Fleet sent it: the id of the item a refusal raises.
    pub at: &'a str,
    /// The sentence of a reply that turns the tell down, if one does. Nothing until the model is loaded.
    pub refused: &'a dyn Fn(&str) -> Option<String>,
}

fn millis(at: &str) -> Option<i64> {
    core_model::Timestamp::from_rfc3339(at).epoch_millis()
}

/// Whether the last turn left a reply that still stands.
fn replied(seen: &Seen) -> bool {
    if seen.running.is_some() {
        return false;
    }
    let Some((ended, said)) = seen.turn_end else {
        return false;
    };
    if said.trim().is_empty() {
        return false;
    }
    // He wrote after the turn ended: he has answered it, in the Session.
    match (seen.spoke.and_then(millis), millis(ended)) {
        (Some(spoke), Some(ended_at)) => spoke <= ended_at,
        _ => true,
    }
}

/// When the reply ended and what it asks the person, if it asks: every ask where the sentence
/// readers are in force, else the one sentence of [`Seen::asks`] as an answer. A reply to another
/// Job's message asks him nothing.
fn asking<'a>(seen: &Seen<'a>) -> Option<(&'a str, Vec<super::extracting::Ask>)> {
    if !replied(seen) || seen.to_a_job {
        return None;
    }
    let (ended, said) = seen.turn_end?;
    let asks = match seen.extracted.and_then(|extracted| extracted(said)) {
        Some(extracted) => extracted.asks,
        None => (seen.asks)(said)
            .map(|line| super::extracting::Ask { sentence: first_line(&line), index: 0, act: super::extracting::Act::Answer, options: Vec::new() })
            .into_iter()
            .collect(),
    };
    (!asks.is_empty()).then_some((ended, asks))
}

/// The reply that turns a Fleet tell down: the item's id, when the reply ended, and the sentence that says no.
/// A reply that asks is the person's already, and is not read.
fn refusing<'a>(seen: &Seen<'a>) -> Option<(String, &'a str, String)> {
    if !replied(seen) || asking(seen).is_some() {
        return None;
    }
    let (ended, said) = seen.turn_end?;
    let told = seen.tell.as_ref()?;
    (told.refused)(said).map(|line| (format!("refused:{}", told.at), ended, first_line(&line)))
}

/// The done the agent stated, if it still stands: `(item id, since)`.
fn done<'a>(seen: &Seen<'a>) -> Option<(String, &'a str)> {
    if seen.running.is_some() {
        return None;
    }
    let since = seen.done?;
    let id = format!("done:{since}");
    (!seen.dismissed.contains(&id)).then_some((id, since))
}

/// How the Session stands. A running turn is working, or stuck once nothing has been heard from it for
/// `stuck_after` (never while it waits on the person); between turns a subagent at work is working,
/// and a done wins over a reply. A reply that asks is no unread mark: it is an item, or the agent
/// asked through a tool.
pub fn standing(seen: &Seen, stuck_after: Duration) -> SessionStanding {
    if let Some(quiet) = seen.running {
        return if quiet > stuck_after && !seen.held {
            SessionStanding::Stuck
        } else {
            SessionStanding::Working
        };
    }
    if seen.subagents {
        SessionStanding::Working
    } else if done(seen).is_some() {
        SessionStanding::Done
    } else if replied(seen) && asking(seen).is_none() && refusing(seen).is_none() {
        SessionStanding::Replied
    } else {
        SessionStanding::Idle
    }
}

/// How a Session stands between turns with a background command or a Check of its own running: working,
/// where it would be resting. **An ask in its reply still raises its item**, which [`derived`] reads apart.
pub fn beside_the_turn(standing: SessionStanding, running: bool) -> SessionStanding {
    match standing {
        SessionStanding::Idle | SessionStanding::Replied if running => SessionStanding::Working,
        other => other,
    }
}

/// The items Fleet derives from the turn: the done, a reply that asks, and one that turns a Fleet tell down.
pub fn derived(seen: &Seen) -> Vec<WaitingItem> {
    let mut items = Vec::new();
    let done = done(seen);
    if let Some((id, since)) = &done {
        items.push(item(id.clone(), "Done", since, WaitingSource::Done));
    }
    // A done outranks a reply, a subagent at work means the turn is not over for the person, and
    // an agent that asked through a tool has asked once already.
    if done.is_none() && !seen.subagents && !seen.held && !seen.called {
        if let Some((ended, asks)) = asking(seen) {
            for ask in asks {
                // One id per ask once the readers are in force; the plain id stays while they are
                // not, so an item he dismissed does not come back under a new name.
                let id = match seen.extracted {
                    Some(_) => format!("replied:{ended}:{}", ask.index),
                    None => format!("replied:{ended}"),
                };
                if seen.dismissed.contains(&id) {
                    continue;
                }
                let mut one = item(id, &first_line(&ask.sentence), ended, WaitingSource::Replied);
                one.act = seen.extracted.map(|_| match ask.act {
                    super::extracting::Act::Run(command) => WaitingAct { kind: WaitingActKind::Run, target: command, on: None },
                    super::extracting::Act::ApprovePr(number) => WaitingAct { kind: WaitingActKind::ApprovePr, target: number, on: None },
                    super::extracting::Act::Answer => WaitingAct { kind: WaitingActKind::Answer, target: String::new(), on: None },
                });
                one.options = ask.options.into_iter().map(|label| WaitingOption { label, description: None, picture: None }).collect();
                items.push(one);
            }
        } else if let Some((id, ended, line)) = refusing(seen) {
            if !seen.dismissed.contains(&id) {
                items.push(item(id, &line, ended, WaitingSource::Replied));
            }
        }
    }
    items
}

fn item(id: String, text: &str, since: &str, source: WaitingSource) -> WaitingItem {
    WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id,
        text: text.to_string(),
        since: Instant::carried(since),
        source,
        act: None,
        options: Vec::new(),
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: None,
        create_refused: None,
        artifact: None,
        goal_met: None,
        done: None,
        quiz: None,
        read: None,
        about_jobs: Vec::new(),
        area: None,
        check_leftovers: None,
        check_ask: None,
        first_mate: None,
    }
}

/// How much of the end of a reply is kept. A reply asks at its close, so this is the part read.
const TAIL: usize = 1500;

/// The end of what the agent said, from the start of a line, for [`Seen::asks`] to read.
pub fn tail(said: &str) -> String {
    let said = said.trim();
    let count = said.chars().count();
    if count <= TAIL {
        return said.to_string();
    }
    let cut = said.char_indices().nth(count - TAIL).map_or(0, |(at, _)| at);
    let kept = &said[cut..];
    match kept.split_once('\n') {
        Some((_, rest)) if !rest.trim().is_empty() => rest.trim_start().to_string(),
        _ => kept.to_string(),
    }
}

/// The first line of what the agent said, as the item's text: trimmed, and no longer than a line of a
/// card can hold.
pub fn first_line(said: &str) -> String {
    let line = said.lines().map(str::trim).find(|one| !one.is_empty()).unwrap_or("");
    if line.chars().count() <= 200 {
        return line.to_string();
    }
    let cut: String = line.chars().take(199).collect();
    format!("{}…", cut.trim_end())
}
