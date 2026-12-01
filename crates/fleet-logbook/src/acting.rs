//! The Logbook as the wire has it: read as entries of every state, and a person's acts on one.
//! `get_logbook`, `edit_logbook_entry`, `lock_logbook_entry`, `forget_logbook_entry` and
//! `teach_logbook_entry`, and `tidy_logbook`. `docs/concepts/logbook.md`.
//!
//! Fleet's `logbook` glue answers `api::Logbook`: it finds the repository or project an act names
//! and writes the files after it, and calls [`Logbooks`] for the store.
//!
//! **The `From` step is where a store row becomes a wire entry.** An entry the machine note keeps is
//! read in beside the learnt ones with an id of a word and a hash, and no act takes it.

use std::collections::HashMap;
use std::future::Future;

use api::Refusal;
use fleet_context::clock::rfc3339_utc;
use ipc::{
    EditLogbookEntry, Instant, LogbookEarlier, LogbookEntry, LogbookEvidence, LogbookKind,
    LogbookReplacedBy, LogbookSection, LogbookState, LogbookTopic, LockLogbookEntry, WireError,
    AppliedOrganizeLogbook, ApplyOrganizeLogbook, OrganizeAction, OrganizedLogbook,
};
use store::{logbook_words, LogEntry, LogEvidence, LogHistory, LogHow, LogKind, LogRewrite, LogSection, LogState, LogTopic};

use super::answer::MOST_CHARS;
use super::organizing;
use super::sorting;
use crate::{Logbooks, Logged, Source};

/// An id that names no entry. A 404.
pub const NO_SUCH_ENTRY: &str = "fleet.no_such_logbook_entry";
/// An entry the machine note keeps, which no act takes. A 422.
pub const NOT_KEPT: &str = "fleet.logbook_entry_not_kept";
/// Text that is empty or over [`MOST_CHARS`]. A 422.
pub const TEXT_REFUSED: &str = "fleet.logbook_text_refused";
/// Text the person forgot. A 422.
pub const TEXT_FORGOTTEN: &str = "fleet.logbook_text_forgotten";
/// A `repo` entry that names no repository. A 422.
pub const REPOSITORY_MISSING: &str = "fleet.logbook_repository_missing";
pub const PROJECT_MISSING: &str = "fleet.logbook_project_missing";
/// The store would not read or keep it. A 500.
pub const FAILED: &str = "fleet.logbook_failed";

fn section_of(section: LogSection) -> LogbookSection {
    match section {
        LogSection::Repo => LogbookSection::Repo,
        LogSection::Project => LogbookSection::Project,
        LogSection::Habits => LogbookSection::Habits,
        LogSection::Machine => LogbookSection::Machine,
    }
}

/// A wire section as the store keeps it.
pub fn section_in(section: LogbookSection) -> LogSection {
    match section {
        LogbookSection::Repo => LogSection::Repo,
        LogbookSection::Project => LogSection::Project,
        LogbookSection::Habits => LogSection::Habits,
        LogbookSection::Machine => LogSection::Machine,
    }
}

fn kind_of(kind: LogKind) -> LogbookKind {
    match kind {
        LogKind::Command => LogbookKind::Command,
        LogKind::Gotcha => LogbookKind::Gotcha,
        LogKind::Convention => LogbookKind::Convention,
        LogKind::Environment => LogbookKind::Environment,
        LogKind::Habit => LogbookKind::Habit,
    }
}

fn kind_in(kind: LogbookKind) -> LogKind {
    match kind {
        LogbookKind::Command => LogKind::Command,
        LogbookKind::Gotcha => LogKind::Gotcha,
        LogbookKind::Convention => LogKind::Convention,
        LogbookKind::Environment => LogKind::Environment,
        LogbookKind::Habit => LogKind::Habit,
    }
}

fn state_of(state: LogState) -> LogbookState {
    match state {
        LogState::Candidate => LogbookState::Candidate,
        LogState::Standing => LogbookState::Standing,
        LogState::Faded => LogbookState::Faded,
    }
}

fn topic_of(topic: LogTopic) -> LogbookTopic {
    match topic {
        LogTopic::Git => LogbookTopic::Git,
        LogTopic::Slots => LogbookTopic::Slots,
        LogTopic::Testing => LogbookTopic::Testing,
        LogTopic::Tools => LogbookTopic::Tools,
        LogTopic::Mac => LogbookTopic::Mac,
    }
}

fn instant(millis: u64) -> Instant {
    Instant::carried(rfc3339_utc(i64::try_from(millis).unwrap_or(i64::MAX)))
}

/// FNV-1a over a text's words, so an entry folded in from elsewhere keeps its id between reads.
fn hashed(text: &str) -> u64 {
    logbook_words(text).bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// What an id is for an entry: its number where Fleet keeps it, a word and a hash where the
/// machine note does.
fn id_of(logged: &Logged) -> String {
    match (logged.from, logged.entry.id) {
        (Source::Learnt, Some(id)) => id.to_string(),
        (from, _) => {
            let word = match from {
                Source::Learnt => "learnt",
                Source::Machine => "machine",
            };
            format!("{word}-{:016x}", hashed(&logged.entry.text))
        }
    }
}

/// Whether an id is one [`id_of`] gives an entry Fleet does not keep.
fn is_folded(id: &str) -> bool {
    id.starts_with("machine-")
}

/// A store row as the wire reads it. `root` is the repository's root, where a `repo` entry's is
/// known; `titles` holds the Jobs' titles by id.
fn wired(logged: &Logged, root: Option<&str>, titles: &HashMap<String, String>) -> LogbookEntry {
    let entry = &logged.entry;
    let learnt = logged.from == Source::Learnt;
    let evidence = entry
        .evidence
        .iter()
        .filter(|one| one.how != LogHow::Contradicted)
        .flat_map(|one| {
            let cites = if one.cites.is_empty() { vec![String::new()] } else { one.cites.clone() };
            cites.into_iter().map(move |cite| (one, cite))
        })
        .map(|(one, cite)| LogbookEvidence {
            job_id: one.session_id.clone(),
            job_title: titles.get(&one.session_id).cloned().unwrap_or_else(|| one.session_id.clone()),
            cite,
            says: None,
            at: instant(one.at),
        })
        .collect();
    LogbookEntry {
        id: id_of(logged),
        section: section_of(entry.section),
        repository: (entry.section == LogSection::Repo)
            .then(|| root.map(str::to_string).unwrap_or_else(|| entry.repository.clone()))
            .filter(|repository| !repository.is_empty()),
        project: (entry.section == LogSection::Project).then(|| entry.repository.clone()).filter(|project| !project.is_empty()),
        kind: kind_of(entry.kind),
        topic: entry.topic.map(topic_of),
        title: entry.title.clone(),
        text: entry.text.clone(),
        paths: entry.paths.clone(),
        evidence,
        confirmed_by: if learnt { entry.confirmations() as u32 } else { 1 },
        first_seen: instant(entry.first_seen),
        last_confirmed: instant(entry.last_confirmed),
        last_served: entry.last_served.map(instant),
        last_tripped: entry.evidence.iter().filter(|one| one.how == LogHow::Tripped).map(|one| one.at).max().map(instant),
        state: state_of(entry.state),
        locked: entry.locked,
        edited: entry.edited_by_person,
        history: entry
            .history
            .iter()
            .rev()
            .map(|was| LogbookEarlier {
                text: was.text.clone(),
                until: instant(was.replaced_at),
                by: match was.why {
                    LogRewrite::Person => LogbookReplacedBy::Person,
                    LogRewrite::Contradicted | LogRewrite::Tripped => LogbookReplacedBy::Distil,
                    LogRewrite::Merged => LogbookReplacedBy::Merged,
                },
            })
            .collect(),
    }
}

impl Logbooks {
    /// A person's act refused for what it said. A 422.
    pub fn refused(&self, code: &'static str, said: String) -> Refusal {
        Refusal::Unacceptable(WireError::raised(code, said, self.ctx.run_id()))
    }

    /// An id that names no entry. A 404.
    pub fn missing(&self, said: String) -> Refusal {
        Refusal::NotFound(WireError::raised(NO_SUCH_ENTRY, said, self.ctx.run_id()))
    }

    /// The store would not read or keep it. A 500.
    pub fn fault(&self, why: impl std::fmt::Display) -> Refusal {
        Refusal::Fault(WireError::raised(FAILED, why.to_string(), self.ctx.run_id()))
    }

    /// Text as an entry keeps it: trimmed, and neither empty nor past [`MOST_CHARS`].
    pub fn text(&self, text: &str) -> Result<String, Refusal> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > MOST_CHARS {
            return Err(self.refused(
                TEXT_REFUSED,
                format!("An entry says one or two lines, up to {MOST_CHARS} characters. Shorten the text and send it again."),
            ));
        }
        Ok(text.to_string())
    }

    /// The entry an id names, as the store keeps it.
    async fn held(&self, id: &str) -> Result<LogEntry, Refusal> {
        if is_folded(id) {
            return Err(self.refused(
                NOT_KEPT,
                format!("{id} comes from what Jobs ran or what this Mac lacks, and Armada rebuilds it on every read. Drop a run from the repository's runs instead."),
            ));
        }
        let missing = || self.missing(format!("No entry has the id {id}. It may have been forgotten."));
        let number: i64 = id.parse().map_err(|_| missing())?;
        self.ctx.store().lock().await.logbook_entry(number).map_err(|why| self.fault(why))?.ok_or_else(missing)
    }

    /// An entry as the wire reads it after an act. `root` is the root of the repository its key
    /// names, where Fleet holds one.
    pub async fn entry_wired(&self, entry: LogEntry, root: Option<&str>) -> LogbookEntry {
        let titles = self.titles(std::slice::from_ref(&entry)).await;
        wired(&Logged { entry, from: Source::Learnt }, root, &titles)
    }

    /// The Jobs' titles that entries cite, by id.
    async fn titles(&self, entries: &[LogEntry]) -> HashMap<String, String> {
        let mut titles = HashMap::new();
        let store = self.ctx.store().lock().await;
        for one in entries.iter().flat_map(|entry| entry.evidence.iter()) {
            if titles.contains_key(&one.session_id) {
                continue;
            }
            if let Some(title) = store.session(&one.session_id).ok().flatten().and_then(|session| session.title) {
                titles.insert(one.session_id.clone(), title);
            }
        }
        titles
    }

    /// Whether a tidy is running, and what the last finished one did.
    fn tidy_state(&self) -> ipc::LogbookTidy {
        let last = *self.distils.tidy_last.lock().expect("the last tidy is not held across a panic");
        ipc::LogbookTidy {
            running: self.distils.tidying.load(std::sync::atomic::Ordering::Acquire),
            last: last.map(|(merged, at, failed)| ipc::LogbookTidyLast { merged, at: instant(at), failed }),
        }
    }

    /// Whether an Organize look is running, and what the last one that finished found.
    fn organize_state(&self) -> ipc::LogbookOrganize {
        ipc::LogbookOrganize {
            running: self.distils.organizing.load(std::sync::atomic::Ordering::Acquire),
            last: self.distils.organize_last.lock().expect("the organize result is not held across a panic").clone(),
        }
    }

    /// `get_logbook`'s answer over `all`, everything Fleet read for the repository at `root` or
    /// for none, kept to the `section` and `state` asked for.
    pub async fn book(&self, mut all: Vec<Logged>, root: Option<&str>, section: Option<LogbookSection>, state: Option<LogbookState>) -> ipc::Logbook {
        all.retain(|one| section.is_none_or(|asked| section_of(one.entry.section) == asked));
        all.retain(|one| state.is_none_or(|asked| state_of(one.entry.state) == asked));
        let learnt: Vec<LogEntry> = all.iter().filter(|one| one.from == Source::Learnt).map(|one| one.entry.clone()).collect();
        let titles = self.titles(&learnt).await;
        ipc::Logbook { entries: all.iter().map(|one| wired(one, root, &titles)).collect(), tidy: self.tidy_state(), organize: self.organize_state() }
    }

    /// A person's edit to an entry's text, kept. Fleet writes the files after it.
    pub async fn edited(&self, entry_id: &str, edit: EditLogbookEntry) -> Result<LogEntry, Refusal> {
        let text = self.text(&edit.text)?;
        let mut entry = self.held(entry_id).await?;
        if entry.text != text {
            let was = std::mem::replace(&mut entry.text, text);
            entry.history.push(LogHistory { text: was, replaced_at: self.now_millis(), why: LogRewrite::Person });
        }
        entry.edited_by_person = true;
        let kept = self.ctx.store().lock().await.save_logbook_entry(&entry).map_err(|why| self.fault(why))?;
        if kept.is_none() {
            return Err(self.refused(
                TEXT_FORGOTTEN,
                "You forgot that text. Teach it to bring it back.".to_string(),
            ));
        }
        Ok(entry)
    }

    /// A person's lock on an entry, or its release, kept.
    pub async fn locked(&self, entry_id: &str, lock: LockLogbookEntry) -> Result<LogEntry, Refusal> {
        let mut entry = self.held(entry_id).await?;
        let number = entry.id.unwrap_or_default();
        self.ctx.store().lock().await.lock_logbook_entry(number, lock.locked).map_err(|why| self.fault(why))?;
        entry.locked = lock.locked;
        Ok(entry)
    }

    /// Forget an entry, and run `effects` under the same lock of the store: Fleet takes the mods a
    /// teaching made from it there. The entry as it was, and what `effects` gave.
    pub async fn forgotten<T>(&self, entry_id: &str, effects: impl FnOnce() -> T) -> Result<(LogEntry, T), Refusal> {
        let entry = self.held(entry_id).await?;
        let now = self.now_millis();
        let mut store = self.ctx.store().lock().await;
        let forgot = store
            .forget_logbook_entry(entry.id.unwrap_or_default(), now)
            .map_err(|why| self.fault(why))?;
        if !forgot {
            return Err(self.missing(format!("No entry has the id {entry_id}. It may have been forgotten.")));
        }
        let taken = effects();
        drop(store);
        Ok((entry, taken))
    }

    /// Keep what a person taught in `section` under `key`: a repository's key, a project's id, or
    /// empty for the habits and this Mac's. Fleet found the place, and checked `text` with
    /// [`Self::text`].
    pub async fn taught(
        &self,
        section: LogSection,
        key: &str,
        kind: LogbookKind,
        text: &str,
        paths: &[String],
        source: Option<ipc::TeachSource>,
    ) -> Result<LogEntry, Refusal> {
        let now = self.now_millis();
        let evidence = source.map(|from| LogEvidence {
            session_id: from.session_id,
            cites: vec![from.cite],
            how: LogHow::First,
            hard: false,
            at: now,
        });
        let mut store = self.ctx.store().lock().await;
        let words = logbook_words(text);
        let held = match section {
            LogSection::Project => store.logbook_of_projects(&[key.to_string()]),
            _ => store.logbook_of(key),
        };
        let said = held
            .map_err(|why| self.fault(why))?
            .into_iter()
            .find(|one| one.section == section && one.repository == key && logbook_words(&one.text) == words);
        // Teaching what an entry already says stands that entry, as a new one would stand.
        let id = match said {
            Some(mut one) => {
                one.state = LogState::Standing;
                one.last_confirmed = now;
                store.save_logbook_entry(&one).map_err(|why| self.fault(why))?;
                one.id
            }
            None => Some(
                store
                    .teach_logbook_entry(section, key, kind_in(kind), text, paths, evidence, now)
                    .map_err(|why| self.fault(why))?,
            ),
        };
        store
            .logbook_entry(id.unwrap_or_default())
            .map_err(|why| self.fault(why))?
            .ok_or_else(|| self.fault("the entry was not kept"))
    }

    /// Claim the one Organize look that runs at a time: `false` where one is already going.
    /// [`Self::organize`] frees it.
    pub fn organize_claimed(&self) -> bool {
        !self.distils.organizing.swap(true, std::sync::atomic::Ordering::AcqRel)
    }

    /// Run the Organize look [`Self::organize_claimed`] claimed over the repositories' `keys`, the
    /// first sharing the habits and this Mac's, and hold what it found. `sorts` places topics
    /// first, which needs the model. The result replaces a held one only when the look finishes.
    pub async fn organize<F, Fut>(&self, action: OrganizeAction, keys: &[String], sorts: bool, ask: &F)
    where
        F: Fn(String) -> Fut,
        Fut: Future<Output = Result<String, String>>,
    {
        let found = self.organized(action, keys, sorts, ask).await;
        // A look that could not read the store changes nothing and leaves the held result as it was.
        if let Ok(found) = found {
            *self.distils.organize_last.lock().expect("the organize result is not held across a panic") = Some(found);
        }
        self.distils.organizing.store(false, std::sync::atomic::Ordering::Release);
    }

    async fn organized<F, Fut>(&self, action: OrganizeAction, keys: &[String], sorts: bool, ask: &F) -> Result<OrganizedLogbook, Refusal>
    where
        F: Fn(String) -> Fut,
        Fut: Future<Output = Result<String, String>>,
    {
        let now = self.now_millis();
        let (mut proposals, mut failed) = (Vec::new(), false);
        for (at, key) in keys.iter().enumerate() {
            let shared = at == 0;
            // Topics first, so the page can group what comes back. Quiet: a failed sort changes nothing.
            if sorts {
                let _ = sorting::pass(self.ctx.store(), key, shared, ask).await;
            }
            let held = self.ctx.store().lock().await.logbook_of(key).map_err(|why| self.fault(why))?;
            let held = organizing::in_scope(held, shared);
            let found = match action {
                OrganizeAction::Stale => Ok(organizing::stale(&held, now)),
                OrganizeAction::Merge => organizing::merges(&held, ask).await,
                OrganizeAction::Bugs => organizing::bugs(&held, ask).await,
            };
            match found {
                Ok(more) => proposals.extend(more),
                Err(_) => failed = true,
            }
        }
        Ok(OrganizedLogbook { action, proposals, failed })
    }

    /// Drop the held Organize result.
    pub fn organize_dismissed(&self) {
        *self.distils.organize_last.lock().expect("the organize result is not held across a panic") = None;
    }

    /// Carry out the proposals a person pressed, and take them from the held result. The keys
    /// whose entries changed, for Fleet to write the files of.
    pub async fn organize_applied(&self, apply: ApplyOrganizeLogbook, stands_at: usize) -> Result<(AppliedOrganizeLogbook, std::collections::BTreeSet<String>), Refusal> {
        let taken: Vec<String> = apply.proposals.iter().map(|one| one.id.clone()).collect();
        let (applied, keys) = organizing::apply(self.ctx.store(), apply.action, apply.proposals, self.now_millis(), stands_at)
            .await
            .map_err(|why| self.fault(why))?;
        // Only what was carried out leaves the held result; the cards not pressed stay for later.
        let mut held = self.distils.organize_last.lock().expect("the organize result is not held across a panic");
        if let Some(last) = held.as_mut() {
            last.proposals.retain(|one| !taken.contains(&one.id));
            if last.proposals.is_empty() {
                *held = None;
            }
        }
        drop(held);
        Ok((applied, keys))
    }
}
