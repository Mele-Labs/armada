//! The Logbook: what Fleet learns from every Session of a repository, with no person's press, so
//! the next agent does not learn it again. `docs/concepts/logbook.md`.
//!
//! **Distil reads, Curate decides.** A Session's record is distilled into claims as it ends and
//! before it hands on ([`distilling`]); plain rules merge them ([`curating`]). The machine note
//! keeps its own detector and is read in beside. Run memory is not: it keeps every command that
//! worked, word for word, and folded in it buried what Sessions learnt.
//!
//! **Over the store alone.** [`Logbooks`] holds the [`Context`] and the passes' running state;
//! whatever reaches repositories served, projects, a hosted Session, the machine note or the mods
//! is Fleet's, in its `logbook` glue, which reads it and hands it in.

pub mod acting;
pub mod answer;
pub mod backlog;
pub mod curating;
pub mod distilling;
pub mod kept;
pub mod noting;
pub mod organizing;
pub mod recalling;
pub mod serving;
pub mod sorting;
pub mod tidying;

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use fleet_context::Context;
use store::LogState;

pub use distilling::QUESTION;
pub use serving::{Logged, Source};

/// The Sessions waiting to be distilled, and whether one is being. Never written down: a Fleet
/// that stops loses the queue, and a Session's next distil reads from where its last one ended.
#[derive(Default)]
struct Distils {
    waiting: Mutex<VecDeque<String>>,
    running: AtomicBool,
    /// Whether this process already started the pass over the open lessons.
    backlog: AtomicBool,
    /// Whether a tidy is running, and when each repository's last call was asked, so one that
    /// failed waits a day.
    tidying: AtomicBool,
    tried: Mutex<BTreeMap<String, u64>>,
    /// What the last tidy that ended folded, when (epoch millis), and whether a call failed. Lost on a restart.
    tidy_last: Mutex<Option<(u32, u64, bool)>>,
    /// Whether an Organize look is running, and what the last one that finished found, held until
    /// it is applied or dismissed. Lost on a restart.
    organizing: AtomicBool,
    organize_last: Mutex<Option<ipc::OrganizedLogbook>>,
}

/// The Logbook over the store, and the state of its passes. Fleet holds one over the same
/// [`Context`] it holds.
pub struct Logbooks {
    ctx: Context,
    distils: Distils,
}

impl Logbooks {
    pub fn new(ctx: Context) -> Logbooks {
        Logbooks { ctx, distils: Distils::default() }
    }

    /// Put a Session in the distil queue, once.
    pub fn queue(&self, session: &str) {
        let mut waiting = self.distils.waiting.lock().expect("the distil queue is not held across a panic");
        if !waiting.iter().any(|one| one == session) {
            waiting.push_back(session.to_string());
        }
    }

    /// The next Session to distil, where none is being. [`Self::distil_ended`] frees the next.
    pub fn next_distil(&self) -> Option<String> {
        if self.distils.running.swap(true, Ordering::AcqRel) {
            return None;
        }
        let next = self.distils.waiting.lock().expect("the distil queue is not held across a panic").pop_front();
        if next.is_none() {
            self.distils.running.store(false, Ordering::Release);
        }
        next
    }

    /// The distil [`Self::next_distil`] handed out has ended, kept or not.
    pub fn distil_ended(&self) {
        self.distils.running.store(false, Ordering::Release);
    }

    /// The milliseconds since the epoch now, as the Logbook keeps times.
    pub fn now_millis(&self) -> u64 {
        self.ctx.now().epoch_millis().unwrap_or(0).max(0) as u64
    }

    /// The entries a repository's key and the projects holding it keep, with the habits and this
    /// Mac's, as learnt. Forgotten entries are not in it.
    pub async fn learnt(&self, key: &str, projects: &[String]) -> Vec<Logged> {
        let store = self.ctx.store().lock().await;
        let mut learnt = store.logbook_of(key).unwrap_or_default();
        // A project's entries are told to every repository it holds, and read by id apart from `logbook_of`.
        learnt.extend(store.logbook_of_projects(projects).unwrap_or_default());
        drop(store);
        learnt.into_iter().map(|entry| Logged { entry, from: Source::Learnt }).collect()
    }

    /// Mark the learnt standing entries among `served` as served now.
    pub async fn marked(&self, served: &[Logged]) {
        let ids: Vec<i64> = served
            .iter()
            .filter(|one| one.from == Source::Learnt && one.entry.state == LogState::Standing)
            .filter_map(|one| one.entry.id)
            .collect();
        let now = self.now_millis();
        let _ = self.ctx.store().lock().await.logbook_served(&ids, now);
    }
}
