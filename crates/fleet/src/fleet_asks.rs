//! What Fleet asks the person itself, of a repository and in no Job's list: a red main nobody is on, a short disk, a
//! new pull request and a repository in no project, each a row of To review's `fleet` (`list_to_review`) answered by `answer_fleet_ask`.
//! [`crate::due_asks`] decides when each is due; this raises it, closes it when it is over, and carries out his pick.
//! `docs/practices/protocol/fleet-asks-in-to-review.md`.
//!
//! **A key stands once** (`store::NewFleetAsk::key`): a red is asked once for its commit, a disk once while it is under
//! the hold, a pull request once. A pick takes the row away; a disk answered stays standing, unseen, until free is back
//! over the hold, so the next shortage is asked again. **A repository in no project is asked once ever**: its key is
//! never raised again once any row of it was kept, answered, closed or not.

use std::path::Path;
use std::sync::Arc;

use api::Refusal;
use ipc::{AnswerFleetAsk, FleetAsk, FleetAskAnswered, FleetAskKind, Instant, SessionId, WaitingItem, WaitingOption, WaitingSource, WireError};
use store::{KeptFleetAsk, NewFleetAsk};

use crate::daemon::Fleet;
use crate::due_asks::{repository_named, DiskDue, RedDue, ReviewDue};
use crate::main_ci::MainChanged;
use crate::repositories::Served;
use crate::session_host::needs_you::needs_you_of;
use crate::sweeping::Looked;

/// Nothing stands by that id, or he answered it already.
const UNHELD: &str = "fleet.fleet_ask_unheld";
/// The choice is not one the row offers.
const NOT_OFFERED: &str = "fleet.fleet_ask_not_offered";
/// The pick could not be carried out, and the row stays.
const NOT_DONE: &str = "fleet.fleet_ask_not_done";

const RED: &str = "red:";
const DISK: &str = "disk:";
const REVIEW: &str = "review:";
const LONE: &str = "lone:";

pub const START_A_FIX: &str = "Start a fix";
pub const DROP_THEM: &str = "Drop them";
pub const LEAVE_THEM: &str = "Leave them";
pub const RUN_REVIEW: &str = "Run review";
pub const NOT_NOW: &str = "Not now";
/// Before a project's name, as it stood when the ask was raised; the answer finds the project by that name.
pub const ADD_TO: &str = "Add to ";
pub const NEW_PROJECT: &str = "New project";
pub const KEEP_IT_ALONE: &str = "Keep it alone";

/// How the store spells a kind.
fn spelled(kind: FleetAskKind) -> &'static str {
    match kind {
        FleetAskKind::RedMain => "red_main",
        FleetAskKind::ShortDisk => "short_disk",
        FleetAskKind::NewPullRequest => "new_pull_request",
        FleetAskKind::RepositoryInNoProject => "repository_in_no_project",
    }
}

fn kind_of(spelling: &str) -> Option<FleetAskKind> {
    [FleetAskKind::RedMain, FleetAskKind::ShortDisk, FleetAskKind::NewPullRequest, FleetAskKind::RepositoryInNoProject]
        .into_iter().find(|kind| spelled(*kind) == spelling)
}

/// The row as a question row of a Job's Needs you is drawn, through the same rule.
fn row_of(ask: &NewFleetAsk) -> ipc::NeedsYouRow {
    let item = WaitingItem {
        id: ask.key.clone(),
        text: ask.text.clone(),
        since: Instant::carried(&ask.raised_at),
        source: WaitingSource::FleetAsk,
        act: None,
        options: ask.options.iter().map(|label| WaitingOption { label: label.clone(), description: None, picture: None }).collect(),
        approves: false,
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
        check_leftovers: None,
        check_ask: None,
        order: 0,
        why: ask.why.clone(),
        read: None,
        about_jobs: Vec::new(),
        area: None,
        first_mate: None,
    };
    let drawn = needs_you_of("", std::slice::from_ref(&item));
    drawn.sections.into_iter().flat_map(|section| section.rows).next().expect("every item is one row")
}

impl Fleet {
    fn fleet_ask_new(&self, kind: FleetAskKind, key: String, manifest: &str, text: String, why: String, options: &[&str]) -> NewFleetAsk {
        NewFleetAsk {
            key,
            kind: spelled(kind).to_string(),
            manifest_id: manifest.to_string(),
            text,
            why,
            options: options.iter().map(|label| label.to_string()).collect(),
            raised_at: self.now().as_str().to_string(),
        }
    }

    /// Raise each of `asks` whose key does not stand, and say so once where any was.
    async fn fleet_asks_raised(&self, asks: Vec<NewFleetAsk>) -> Vec<String> {
        let mut raised = Vec::new();
        for ask in &asks {
            match self.store().lock().await.raise_fleet_ask(ask) {
                Ok(true) => raised.push(ask.key.clone()),
                Ok(false) => {}
                Err(why) => self.warned("an ask of Fleet's was not kept", why),
            }
        }
        if !raised.is_empty() {
            self.publish(ipc::Event::FleetAsksChanged);
        }
        raised
    }

    /// Each key of `keys` no longer stands, and say so once where any stood.
    async fn fleet_asks_closed(&self, keys: Vec<String>) {
        let at = self.now().as_str().to_string();
        let mut closed = false;
        for key in &keys {
            match self.store().lock().await.fleet_ask_left(key, &at) {
                Ok(left) => closed |= left,
                Err(why) => self.warned("an ask of Fleet's was not closed", why),
            }
        }
        if closed {
            self.publish(ipc::Event::FleetAsksChanged);
        }
    }

    fn fleet_asks_standing(&self, store: &store::Store, prefix: &str) -> Vec<KeptFleetAsk> {
        match store.fleet_asks_standing() {
            Ok(all) => all.into_iter().filter(|kept| kept.ask.key.starts_with(prefix)).collect(),
            Err(why) => {
                self.warned("the asks of Fleet's that stand were not read", why);
                Vec::new()
            }
        }
    }

    /// What main's CI just did: each red now due is asked, and each red asked that is green now, or has a Job on it, closes.
    pub async fn red_asks_kept(self: &Arc<Self>, changes: &[MainChanged]) {
        let due: Vec<NewFleetAsk> = self.reds_due(changes).await.into_iter().map(|RedDue { manifest, commit, text }| {
            self.fleet_ask_new(FleetAskKind::RedMain, format!("{RED}{manifest}:{commit}"), &manifest, "Main is red".to_string(), text, &[START_A_FIX])
        }).collect();
        self.fleet_asks_raised(due).await;
        let standing = { let store = self.store().lock().await; self.fleet_asks_standing(&store, RED) };
        let mut over = Vec::new();
        for kept in standing {
            let (manifest, commit) = kept.ask.key[RED.len()..].rsplit_once(':').unwrap_or_default();
            if !self.red_is_standing(manifest, commit).await {
                over.push(kept.ask.key);
            }
        }
        self.fleet_asks_closed(over).await;
    }

    /// What a look at the disk found: a served root under the hold is asked, and one back over it closes its ask.
    pub async fn disk_asks_kept(self: &Arc<Self>, looked: &Looked) {
        let mut due = Vec::new();
        let mut over = Vec::new();
        let mut short = Vec::new();
        for seen in &looked.seen {
            match self.disk_due(seen) {
                Some(DiskDue { manifest, text, droppable }) => {
                    let options: &[&str] = if droppable { &[DROP_THEM, LEAVE_THEM] } else { &[LEAVE_THEM] };
                    short.push((format!("{DISK}{manifest}"), seen.root.clone()));
                    due.push(self.fleet_ask_new(FleetAskKind::ShortDisk, format!("{DISK}{manifest}"), &manifest, "The disk is short".to_string(), text, options));
                }
                None if seen.free.is_some() => {
                    let served = self.repositories().served().into_iter().find(|served| Path::new(served.root()) == seen.root);
                    over.extend(served.map(|served| format!("{DISK}{}", served.manifest().id().as_str())));
                }
                None => {}
            }
        }
        let raised = self.fleet_asks_raised(due).await;
        self.fleet_asks_closed(over).await;
        // Once a shortage, as the ask is: its key is new only after free space was back over the hold.
        for (_, root) in short.into_iter().filter(|(key, _)| raised.contains(key)) {
            if let Some(served) = self.repositories().served().into_iter().find(|served| Path::new(served.root()) == root) {
                self.slots_told_disk_short(&served).await;
            }
        }
    }

    /// What a look at `served`'s open pull requests found: each new one with review tools named is asked, and an ask of
    /// one no longer open closes, since there is nothing to review.
    pub async fn review_asks_kept(&self, served: &Served, open: &[u64]) {
        let due: Vec<NewFleetAsk> = self.reviews_due(served, open).await.into_iter().map(|ReviewDue { manifest, number, tools }| {
            let why = format!("Run review starts {} on it.", tools.join(", "));
            self.fleet_ask_new(FleetAskKind::NewPullRequest, format!("{REVIEW}{manifest}:{number}"), &manifest, format!("New pull request #{number}"), why, &[RUN_REVIEW, NOT_NOW])
        }).collect();
        self.fleet_asks_raised(due).await;
        let prefix = format!("{REVIEW}{}:", served.manifest().id().as_str());
        let standing = { let store = self.store().lock().await; self.fleet_asks_standing(&store, &prefix) };
        let gone = standing
            .into_iter()
            .filter(|kept| kept.ask.key[prefix.len()..].parse::<u64>().is_ok_and(|number| !open.contains(&number)))
            .map(|kept| kept.ask.key)
            .collect();
        self.fleet_asks_closed(gone).await;
    }

    /// What the served repositories and his projects are now: each repository no project holds and never asked of is
    /// asked, with `Add to` each of his own projects, and an ask of one a project holds now closes unanswered.
    pub async fn lone_asks_kept(&self) {
        let (Some(seen), Some(projects)) = (self.repositories_held().await, self.own_projects_named().await) else { return };
        let standing = { let store = self.store().lock().await; self.fleet_asks_standing(&store, LONE) };
        let mut due = Vec::new();
        let mut joined = Vec::new();
        for (served, held) in seen {
            let manifest = served.manifest().id().as_str().to_string();
            let key = format!("{LONE}{manifest}");
            if held {
                joined.extend(standing.iter().filter(|kept| kept.ask.key == key).map(|kept| kept.ask.key.clone()));
                continue;
            }
            match self.store().lock().await.fleet_ask_ever(&key) {
                Ok(false) => {}
                Ok(true) => continue,
                Err(why) => {
                    self.warned("whether Fleet asked of a repository before was not read", why);
                    continue;
                }
            }
            let mut options: Vec<String> = projects.iter().map(|(_, name)| format!("{ADD_TO}{name}")).collect();
            options.extend([NEW_PROJECT.to_string(), KEEP_IT_ALONE.to_string()]);
            let options: Vec<&str> = options.iter().map(String::as_str).collect();
            let text = format!("{} is in no project", repository_named(&served));
            let why = "Add it to a project, make it one, or keep it alone.".to_string();
            due.push(self.fleet_ask_new(FleetAskKind::RepositoryInNoProject, key, &manifest, text, why, &options));
        }
        self.fleet_asks_raised(due).await;
        self.fleet_asks_closed(joined).await;
    }

    /// To review's `fleet`: each ask that stands and is not answered, oldest first. With `project`, only those of the
    /// repositories it holds.
    pub async fn fleet_asks_listed(&self, project: Option<&str>) -> Result<Vec<FleetAsk>, Refusal> {
        let standing = self.store().lock().await.fleet_asks_standing().map_err(|why| self.ledger_fault(why))?;
        let projects = self.projects_held();
        let mut listed = Vec::new();
        for kept in standing.into_iter().filter(|kept| !kept.answered) {
            let Some(kind) = kind_of(&kept.ask.kind) else { continue };
            let manifest = core_model::ManifestId::carried(core_model::Ulid::carried(kept.ask.manifest_id.as_str()));
            let holding: Vec<String> = projects
                .running()
                .filter(|one| one.holds(&manifest))
                .map(|one| one.id().as_str().to_string())
                .collect();
            let filed = match project {
                Some(asked) if holding.iter().any(|one| one == asked) => Some(asked.to_string()),
                Some(_) => continue,
                None => holding.into_iter().next(),
            };
            listed.push(FleetAsk { kind, row: row_of(&kept.ask), why: kept.ask.why.clone(), manifest: kept.ask.manifest_id.clone(), project: filed });
        }
        Ok(listed)
    }

    fn fleet_ask_refusal(&self, code: &'static str, said: impl Into<String>) -> Refusal {
        let error = WireError::raised(code, said.into(), self.run_id());
        match code {
            NOT_OFFERED => Refusal::Unacceptable(error),
            _ => Refusal::IllegalMove(error),
        }
    }

    /// `answer_fleet_ask`: his pick on a standing ask, carried out by the press the ask's kind keeps. **A pick that
    /// could not be carried out leaves the ask standing** and says why.
    pub async fn fleet_ask_answered(self: &Arc<Self>, said: AnswerFleetAsk) -> Result<FleetAskAnswered, Refusal> {
        let open = self.store().lock().await.fleet_asks_standing().map_err(|why| self.ledger_fault(why))?;
        let kept = open
            .into_iter()
            .find(|kept| kept.ask.key == said.id && !kept.answered)
            .ok_or_else(|| self.fleet_ask_refusal(UNHELD, format!("Nothing of Fleet's asks {} now.", said.id)))?;
        let pick = usize::try_from(said.choice).ok().and_then(|at| kept.ask.options.get(at)).cloned();
        let pick = pick.ok_or_else(|| self.fleet_ask_refusal(NOT_OFFERED, format!("Choice {} is not one this asks.", said.choice)))?;
        let manifest = kept.ask.manifest_id.as_str();
        let not_done = |why: String| self.fleet_ask_refusal(NOT_DONE, why);
        let mut answered = FleetAskAnswered::default();
        match (kind_of(&kept.ask.kind), pick.as_str()) {
            (Some(FleetAskKind::RedMain), START_A_FIX) => {
                let commit = kept.ask.key.rsplit_once(':').map(|(_, commit)| commit).unwrap_or_default();
                let job = self.red_fix_pressed(manifest, commit).await.map_err(not_done)?;
                answered.started = Some(SessionId::carried(job));
            }
            (Some(FleetAskKind::ShortDisk), DROP_THEM) => self.disk_dropped(manifest).await.map_err(not_done)?,
            (Some(FleetAskKind::NewPullRequest), RUN_REVIEW) => {
                let number = kept.ask.key.rsplit_once(':').and_then(|(_, number)| number.parse().ok()).unwrap_or_default();
                self.review_run_pressed(manifest, number).await.map_err(not_done)?;
            }
            (Some(FleetAskKind::RepositoryInNoProject), NEW_PROJECT) => self.lone_made(manifest).await.map_err(not_done)?,
            (Some(FleetAskKind::RepositoryInNoProject), added) if added.starts_with(ADD_TO) => {
                self.lone_added(manifest, &added[ADD_TO.len()..]).await.map_err(not_done)?;
            }
            (Some(FleetAskKind::ShortDisk), LEAVE_THEM)
            | (Some(FleetAskKind::NewPullRequest), NOT_NOW)
            | (Some(FleetAskKind::RepositoryInNoProject), KEEP_IT_ALONE) => {}
            _ => return Err(self.fleet_ask_refusal(NOT_OFFERED, format!("{pick} is not a pick Fleet carries out."))),
        }
        let at = self.now().as_str().to_string();
        self.store().lock().await.answer_fleet_ask(&kept.ask.key, &pick, &at).map_err(|why| self.ledger_fault(why))?;
        self.publish(ipc::Event::FleetAsksChanged);
        Ok(answered)
    }
}
