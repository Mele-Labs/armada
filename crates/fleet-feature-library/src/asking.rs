//! Asking the librarian: his words from the Ask box, one model call, and at most one act, which Undo takes back.
//! `docs/concepts/feature-catalog.md`, *Librarian*.
//!
//! **Only on his press, and spent from a night of its own** (`features.librarianAskShare`), counted in the store so a
//! restart does not reset it. What Undo needs is held here in memory for the last asks of each project, and a restart
//! forgets it: the act stays as it was done.

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Mutex, PoisonError};

use api::Refusal;
use ipc::{BoardLayout, Instant, LibrarianAct, LibrarianAnswered};
use store::{feature_link_kind, KeptFeatureLink};

use super::asking_rank::Ranking;
use crate::Library;

/// Blank words and no files.
pub const BLANK: &str = "fleet.librarian_ask_blank";
/// The night's asks are spent.
pub const SPENT: &str = "fleet.librarian_asks_spent";
/// An ask Fleet does not hold, or one with nothing to undo or move.
pub const ASK_UNKNOWN: &str = "fleet.librarian_ask_unknown";
/// How many asks of a project Undo reaches back to.
pub const MOST_HELD: usize = 20;
/// How a link the librarian filed was found, as `feature_links.via` holds it.
pub const FILED_VIA: &str = "librarian";

/// What taking an ask back puts back.
#[derive(Clone, Debug)]
pub enum Undo {
    /// The layout kept before, or `None` where the preset was drawn, so the kept one is forgotten.
    Board { before: Option<BoardLayout> },
    /// The read it keeps, under the feature it is under now.
    Filed { feature_id: String, feature_title: String, target: String, title: String },
    /// The ranking it made, by when.
    Ranked { at: Instant },
    /// The pending features it drafted, by slug, and the area it made where the project kept none.
    Drafted { slugs: Vec<String>, area: Option<String> },
}

#[derive(Default)]
pub struct OfProject {
    asks: VecDeque<(String, Undo)>,
    ranking: Option<Ranking>,
}

/// Each project's last asks, for Undo and Move, and the librarian's ranking of its might-lists. In memory.
#[derive(Default)]
pub struct Asks(Mutex<BTreeMap<String, OfProject>>);

impl Asks {
    pub fn with<T>(&self, project: &str, act: impl FnOnce(&mut OfProject) -> T) -> T {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        act(held.entry(project.to_string()).or_default())
    }

    pub fn keep(&self, project: &str, at: &str, undo: Undo) {
        self.with(project, |held| {
            held.asks.retain(|(one, _)| one != at);
            held.asks.push_back((at.to_string(), undo));
            while held.asks.len() > MOST_HELD {
                held.asks.pop_front();
            }
        });
    }

    pub fn held(&self, project: &str, at: &str) -> Option<Undo> {
        self.with(project, |held| held.asks.iter().find(|(one, _)| one == at).map(|(_, undo)| undo.clone()))
    }

    pub fn let_go(&self, project: &str, at: &str) {
        self.with(project, |held| held.asks.retain(|(one, _)| one != at));
    }

    pub fn replace(&self, project: &str, at: &str, undo: Undo) {
        self.with(project, |held| {
            if let Some((_, kept)) = held.asks.iter_mut().find(|(one, _)| one == at) {
                *kept = undo;
            }
        });
    }

    /// The ranking held for `project`, where one is.
    pub fn ranking(&self, project: &str) -> Option<Ranking> {
        self.with(project, |held| held.ranking.clone())
    }

    pub fn rank(&self, project: &str, ranking: Ranking) {
        self.with(project, |held| held.ranking = Some(ranking));
    }

    /// Let go of `project`'s ranking, or only the one made `at` where it is given.
    pub fn forget(&self, project: &str, at: Option<&Instant>) {
        self.with(project, |held| {
            if at.is_none_or(|at| held.ranking.as_ref().is_some_and(|ranking| ranking.at == *at)) {
                held.ranking = None;
            }
        });
    }
}

/// The reply where the model did not answer.
pub const NO_ANSWER: &str = "The librarian did not answer.";

impl Library {
    /// The calls `project`'s asks may still make on `night`, refused where none is left.
    pub async fn ask_calls_left(&self, project: &str, night: &str, limit: u32) -> Result<u32, Refusal> {
        let spent = self.ctx.store().lock().await.librarian_ask_calls(project, night).map_err(|why| self.ctx.unwritten(why))?;
        if spent >= limit {
            let message = format!("Asks of the librarian are spent for tonight: {limit} model calls. They reset at local midnight.");
            return Err(Refusal::IllegalMove(ipc::WireError::raised(SPENT, message, self.ctx.run_id())));
        }
        Ok(limit - spent)
    }
}

impl Library {
    pub async fn ask_call_spent(&self, project: &str, night: &str) -> Result<u32, Refusal> {
        self.ctx.store().lock().await.spend_librarian_ask_call(project, night).map_err(|why| self.ctx.unwritten(why))
    }
}

impl Library {
    pub async fn librarian_answered(&self, project: &str, asked_at: Instant, reply: String, act: Option<LibrarianAct>, night: &str, limit: u32) -> Result<LibrarianAnswered, Refusal> {
        let calls = self.ctx.store().lock().await.librarian_ask_calls(project, night).map_err(|why| self.ctx.unwritten(why))?;
        Ok(LibrarianAnswered { project: project.to_string(), asked_at, reply, act, calls, limit })
    }
}

impl Library {
    /// The read a filed ask keeps, as a doc of its feature.
    pub async fn filed_kept(&self, filed: &Undo, at: &str) -> Result<(), Refusal> {
        let Undo::Filed { feature_id, target, title, .. } = filed else { return Ok(()) };
        let link = KeptFeatureLink {
            feature_id: feature_id.clone(),
            kind: feature_link_kind::DOC.to_string(),
            target: target.clone(),
            job: String::new(),
            title: title.clone(),
            state: String::new(),
            via: FILED_VIA.to_string(),
            at: at.to_string(),
            gist: String::new(),
            gist_by: String::new(),
        };
        self.ctx.store().lock().await.put_feature_link(&link).map(drop).map_err(|why| self.ctx.unwritten(why))
    }
}

impl Library {
    pub async fn filed_dropped(&self, feature_id: &str, target: &str) -> Result<(), Refusal> {
        self.ctx.store().lock().await.drop_feature_link(feature_id, feature_link_kind::DOC, target, "").map(drop).map_err(|why| self.ctx.unwritten(why))
    }
}

impl Library {
    pub fn ask_unknown(&self, project: &str, at: &Instant) -> Refusal {
        Refusal::NotFound(ipc::WireError::raised(ASK_UNKNOWN, format!("no ask of project `{project}` at {} to undo", at.as_str()), self.ctx.run_id()))
    }
}
