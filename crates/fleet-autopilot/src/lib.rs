//! Autopilot: a repository works its own backlog from one instruction until a person pauses or
//! stops it. #2092, `docs/concepts/autopilot.md`, which has the parts and the rules.
//!
//! **Nothing here publishes, starts a Session or reaches a repository, a tracker or the forge.**
//! [`bounds`] says what an Autopilot may do, [`sentence`], [`picking`] and [`deciding`] are the three
//! questions put to a model and the reading of each answer, and [`AutopilotBook`] reads and writes
//! what the store keeps of it. Fleet's `autopilot` is the glue: it passes, publishes and starts.
//!
//! **Only a sure pick starts unasked.** [`picking::SurePick`] has no public constructor: only
//! reading the picker's answer makes one, and only a sure pick starts a Session with no person
//! pressing. The owner's call of 11 Oct 2026, `2026-10-11-autopilots-clear-picks-start-unasked.md`.

pub mod acts;
pub mod bounds;
pub mod deciding;
pub mod decisions;
pub mod destructive;
pub mod editing;
pub mod pass;
pub mod picking;
pub mod reviewing;
pub mod sentence;
pub mod set_aside;
pub mod sorting;
pub mod starting;
pub mod wire;

use std::sync::Arc;

use adapter_traits::{Environment, Model, ModelClient};
use fleet_context::judging::JudgeBudget;
use fleet_context::prompts::Prompts;
use fleet_context::Context;

/// What the Autopilots keep, as the store keeps it. Fleet holds one over the same [`Context`] it holds.
pub struct AutopilotBook {
    ctx: Context,
}

impl AutopilotBook {
    pub fn new(ctx: Context) -> AutopilotBook {
        AutopilotBook { ctx }
    }
}

/// Everything one call needs in order to ask: the proposer's client, budget, model and
/// environment, and the prompts in force when the call was put together. **Each call fills its
/// own**: `prompts.autopilotSentence` for the reader and `prompts.autopilotPicker` for the picker.
#[derive(Clone)]
pub struct Asking {
    pub client: Arc<dyn ModelClient + Send + Sync>,
    pub budget: JudgeBudget,
    pub model: Model,
    pub environment: Environment,
    pub prompts: Prompts,
}

/// What a pass remembers between intervals, and nothing a restart needs. Held on
/// `crate::tracking::Tracking`, beside the issue lists it is about.
#[derive(Default)]
pub struct Remembered {
    /// Per repository, the issues the picker last said none of fit. **Not asked again until the
    /// list changes**, or every interval would pay for the same answer.
    declined: std::sync::Mutex<std::collections::BTreeMap<String, Vec<String>>>,
    /// Per repository, the Autopilot last published, so a pass publishes only what moved.
    published: std::sync::Mutex<std::collections::BTreeMap<String, ipc::Autopilot>>,
    /// Per repository, why the last pass picked nothing. **In memory**: the next pass says again.
    faults: std::sync::Mutex<std::collections::BTreeMap<String, String>>,
    /// Per repository, the picker calls failed in a row and the epoch millisecond before which it
    /// is not asked again. A failing call was asked again every pass, a call every few seconds.
    resting: std::sync::Mutex<std::collections::BTreeMap<String, (u32, i64)>>,
    /// Per decision, what it was when the helper last left it with the person. **Not asked again
    /// until it changes**, or every pass would pay for the same answer.
    left: std::sync::Mutex<std::collections::BTreeMap<String, String>>,
}

/// How long the picker rests after its first failure in a row; each further one doubles it.
const FIRST_REST_MS: i64 = 30_000;
/// The longest rest, so a picker that comes back is asked again within this.
const LONGEST_REST_MS: i64 = 15 * 60_000;

impl Remembered {
    pub fn declined(&self, manifest: &str, offered: &[String]) -> bool {
        held(&self.declined)
            .get(manifest)
            .is_some_and(|last| last == offered)
    }

    pub fn decline(&self, manifest: &str, offered: Vec<String>) {
        held(&self.declined).insert(manifest.to_string(), offered);
    }

    /// Keep why a pass failed, or clear it where it went through.
    pub fn faulted(&self, manifest: &str, why: Option<String>) {
        match why {
            Some(why) => held(&self.faults).insert(manifest.to_string(), why),
            None => held(&self.faults).remove(manifest),
        };
    }

    pub fn fault(&self, manifest: &str) -> Option<String> {
        held(&self.faults).get(manifest).cloned()
    }

    /// Clear what the picker declined, for a start whose instruction may cover it.
    pub fn forget(&self, manifest: &str) {
        held(&self.declined).remove(manifest);
    }

    /// True while the picker rests after failing.
    pub fn picker_resting(&self, manifest: &str, now_ms: i64) -> bool {
        held(&self.resting)
            .get(manifest)
            .is_some_and(|(_, until)| now_ms < *until)
    }

    /// A picker call failed: rest, twice as long as the last time where the one before failed too.
    pub fn picker_failed(&self, manifest: &str, now_ms: i64) {
        let mut resting = held(&self.resting);
        let failed = resting.get(manifest).map_or(1, |(failed, _)| failed + 1);
        let rest = FIRST_REST_MS
            .saturating_mul(1 << (failed - 1).min(10))
            .min(LONGEST_REST_MS);
        resting.insert(manifest.to_string(), (failed, now_ms.saturating_add(rest)));
    }

    pub fn picker_answered(&self, manifest: &str) {
        held(&self.resting).remove(manifest);
    }

    /// True where the helper already left this decision as it stands.
    pub fn left_as_it_is(&self, decision: &str, what: &str) -> bool {
        held(&self.left).get(decision).is_some_and(|last| last == what)
    }

    pub fn leave(&self, decision: &str, what: String) {
        held(&self.left).insert(decision.to_string(), what);
    }

    /// True where `now` differs from what was last published for its repository.
    pub fn moved(&self, now: &ipc::Autopilot) -> bool {
        let mut published = held(&self.published);
        let key = now.manifest_id.as_str().to_string();
        if published.get(&key) == Some(now) {
            return false;
        }
        published.insert(key, now.clone());
        true
    }
}

fn held<T>(lock: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
