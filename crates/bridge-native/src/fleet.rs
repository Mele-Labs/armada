//! The Fleet connection as an entity: the one owner of what Fleet has said.
//!
//! Views read from this entity and none opens a connection of its own. A task drains the link's
//! channel, folds **a whole batch** into [`Held`] and notifies once; the Electron Bridge's slowness
//! was redraw volume, one per event (#3356).

use std::collections::{BTreeMap, BTreeSet};

use gpui::{Context, EventEmitter, Task};

use ipc::{
    CallArrival, Cursor, Event, FleetBuildReport, Instant, JobThread, JobThreadTail, MergeLineView, ModKind, ModSummary, NeedsYou, SessionRecord,
    Projects, RepositorySummary, SettingValue, SettingsList, StandingCalls, StreamMessage, ThreadHead, ThreadItem, WaitingItem,
    WorkflowChange, WorkflowChanges,
    WatchList, WatchSummary,
    GraphList, GraphsChanged, JobMap,
};

use crate::graph::feeds::{FeedBook, Graphs, Taken};
use crate::link::{self, LinkState, Signal};
use crate::log::Note;
use crate::refusal::Failed;

/// A Job's thread as Fleet last served it, kept current by `job_thread.tail`. Plain data: the folding
/// is Fleet's, and this only replaces what the tail says changed.
#[derive(Clone, Debug, PartialEq)]
pub struct HeldThread {
    pub head: ThreadHead,
    /// Oldest first.
    pub items: Vec<ThreadItem>,
    /// Older items exist: this is the `before` that reads them.
    pub older: Option<String>,
    /// Moves on every change, so a view redraws a thread only when this is not the one it drew.
    pub version: u64,
    /// A change reached further back than a tail carries, or a stream gap lost some: read it again.
    pub stale: bool,
    /// The first item that changed since a view last took this (`Held::take_dirty`), so it
    /// measures again from there and no earlier.
    dirty_from: Option<usize>,
    /// How many items were put before the first since a view last took this (`Held::take_prepended`),
    /// so it keeps the place the person is reading.
    prepended: usize,
}

impl HeldThread {
    pub fn from_read(read: JobThread, version: u64) -> Self {
        HeldThread { head: read.head, items: read.items, older: read.older, version, stale: false, dirty_from: Some(0), prepended: 0 }
    }

    /// The thread changed from item `at` on: a view measures again from there.
    pub fn mark_dirty(&mut self, at: usize) {
        self.dirty_from = Some(self.dirty_from.map_or(at, |held| held.min(at)));
    }

    /// Older items, read by `before`, go in front of those held.
    fn older_read(&mut self, read: JobThread) {
        self.prepended += read.items.len();
        self.items.splice(0..0, read.items);
        self.older = read.older;
        self.dirty_from = Some(0);
        self.version += 1;
    }

    /// `items` replace what is held from the item `from` to the end. A client that does not hold
    /// `from` holds only items after it, so it replaces everything with `items`. No `from` is an append.
    fn tailed(&mut self, tail: JobThreadTail) {
        let at = match tail.from {
            Some(from) => self.items.iter().position(|item| item.id() == from).unwrap_or(0),
            None => self.items.len(),
        };
        self.items.truncate(at);
        self.dirty_from = Some(self.dirty_from.map_or(at, |held| held.min(at)));
        self.items.extend(tail.items);
        self.head = tail.head;
        self.version += 1;
    }
}

/// What a Job's Needs you was read for: the Job's own `waiting_for`, and the `waiting_for` of each Job below
/// that a row of the view held names in `from`. Fleet joins those Jobs' asks into the starter's view, so a round
/// settling below moves only the lower Job's list, and the starter's view is read again all the same.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NeedsKey {
    pub own: Vec<WaitingItem>,
    /// The Jobs below, by id in order, each with its list; empty where no row of the view is another Job's.
    pub below: Vec<(String, Vec<WaitingItem>)>,
}

impl NeedsKey {
    /// The key for a Job with no Job below.
    pub fn of(own: &[WaitingItem]) -> Self {
        Self { own: own.to_vec(), below: Vec::new() }
    }
}

/// The Jobs below that rows of this view stand for, by id in order, each once.
pub fn jobs_below(view: &NeedsYou) -> Vec<String> {
    let mut named: Vec<String> = view.sections.iter().flat_map(|section| section.rows.iter()).filter_map(|row| row.from.as_ref().map(|from| from.session_id.as_str().to_string())).collect();
    named.sort();
    named.dedup();
    named
}

/// A Job's Needs you as Fleet grouped it (`GET /sessions/needs_you`), with the key it was read for: when the
/// key now is not this one, the view is read again.
#[derive(Clone, Debug, PartialEq)]
pub struct HeldNeeds {
    pub view: NeedsYou,
    pub read_for: NeedsKey,
}

/// What Fleet has said, folded. Plain data, so a fold is tested without a window.
pub struct Held {
    pub state: LinkState,
    pub jobs: Vec<SessionRecord>,
    pub cursor: Option<Cursor>,
    /// The theme word, once Fleet has been read for it. `None` until then.
    pub theme: Option<String>,
    /// The person's saved key changes, as the JSON Settings wrote them; empty while he has made none.
    /// `None` until Fleet has been read for them.
    pub key_bindings: Option<String>,
    /// Whether he has answered how he works with Jobs. `None` until Fleet has been read for it, so the first-run
    /// screen is not drawn for a preference nobody has read.
    pub first_run_answered: Option<bool>,
    /// The mods on this machine, as Fleet last listed them. `None` until the first list.
    pub mods: Option<Vec<ModSummary>>,
    /// The build Fleet runs, as it last reported. **Held across a drop**, since a restart is the
    /// commonest reason Fleet does not answer. `None` until the first read, and where this Fleet serves none.
    pub build: Option<FleetBuildReport>,
    /// The disk under the first served repository, as `GET /health` last said it: read on connect and each time the
    /// Fleet popover opens. **Cleared when the connection drops**, since free space held across one reads as live.
    /// `None` until read, and where Fleet reports none.
    pub disk: Option<ipc::DiskHealth>,
    /// The branches Jobs offered for the preview and the Refresh row, as Fleet last said them, **held across a
    /// drop** as the build is. `None` until Fleet has answered.
    pub offers: Option<ipc::PreviewOffers>,
    /// The note of each branch the running preview build holds, as Fleet last said, **held across a drop** as the
    /// offers are. `None` until Fleet has answered.
    pub build_notes: Option<ipc::BuildNotes>,
    /// Every send waiting for another of his Macs, as Fleet last listed them, oldest first (`crate::waiting_sends`).
    /// `None` until Fleet has answered.
    pub queued: Option<ipc::QueuedList>,
    /// Every call standing, as Fleet last said. `None` until Fleet has answered once, so an empty
    /// first reading cannot be mistaken for a count that stands.
    pub calls: Option<StandingCalls>,
    /// Every repository Fleet serves, the one it was started in first. `None` until Fleet has answered.
    pub repositories: Option<Vec<RepositorySummary>>,
    /// His projects as Fleet last said, whole. `None` until Fleet has answered.
    pub projects: Option<Projects>,
    /// Every served repository's merge line, in Fleet's order, as Fleet last read it. `None` until Fleet has answered.
    pub merge_lines: Option<Vec<MergeLineView>>,
    /// The plan's windows as Fleet last read them, **held across a drop**, as Electron keeps the rings. `None` until Fleet has answered.
    pub plan_usage: Option<ipc::PlanUsage>,
    /// Where the step down stands, as Fleet last said, held across a drop. `None` until Fleet has answered.
    pub downshift: Option<ipc::ModelDownshiftState>,
    /// Whether the agents' account is signed out for every Job, and whether Fleet is signing it in, held across a drop.
    /// `None` until Fleet has answered.
    pub agent_sign_in: Option<ipc::AgentSignIn>,
    /// Each harness Fleet installs and signs in, where that stands, held across a drop. `None` until Fleet has answered.
    pub harness_setup: Option<Vec<ipc::HarnessSetup>>,
    /// Every standing write clash, as Fleet last said. `None` until Fleet has answered, and again once the
    /// connection drops, as Electron clears its marks: a clash Fleet cannot vouch for is not drawn.
    pub clashes: Option<ipc::AllWriteClashes>,
    /// What Fleet asks him itself, in no Job and oldest first, as `list_to_review` last said in `fleet`. `None` until Fleet has
    /// answered, and again once the connection drops: a row Fleet cannot vouch for is not drawn.
    pub fleet_asks: Option<Vec<ipc::FleetAsk>>,
    /// The asks are to be read again: `fleet_asks.changed` came, the link came up or a gap may have lost one. Taken once.
    fleet_asks_due: bool,
    /// What the runtime file said on the last attempt, with its path. `None` until it has been read.
    pub presence: Option<(crate::runtime_file::Presence, String)>,
    /// When the link last went unreachable, when Fleet last sent anything, and when a connection last dropped.
    pub silent_since: Option<std::time::Instant>,
    pub read_at: Option<std::time::Instant>,
    pub dropped: Option<std::time::Instant>,
    /// Whether `features.notifications` is on. On until Fleet's settings say false, as Electron reads it.
    pub notifications: bool,
    /// Whether `features.uiSounds` is on: a press on a control clicks. On until Fleet's settings say false, as Electron reads it.
    pub ui_sounds: bool,
    /// Whether `features.deepLinks` is on: `None` until Fleet's settings have answered, as Electron's `DeepLinks` waits.
    pub deep_links: Option<bool>,
    /// Whether `features.workflows` is off, so Jobs follow no workflow (`workflowsOffIn`). Off only once
    /// Fleet's settings say so.
    pub workflows_off: bool,
    /// How many times Fleet's settings have been read or have changed, so Settings reads them again when they do.
    pub settings_stamp: u64,
    /// Whether `bridge.openGroup` is on: a Job's open work is drawn as one group after its last step.
    /// On until Fleet's settings say false, as Classic reads it (`useOpenGroupShown`).
    pub open_group: bool,
    /// Every workflow Fleet holds, as `GET /workflows` answered on connect. `None` until then.
    pub workflows: Option<Vec<ipc::WorkflowSummary>>,
    /// The subagents whose own thread moved, folded since the last take, oldest first.
    subagents_moved: Vec<ipc::SessionSubagentChanged>,
    /// The Jobs whose For you moved, folded since the last take, oldest first.
    for_you_moved: Vec<ipc::ForYouChanged>,
    /// The Jobs whose sorting, asks or questions moved (`session.story`), folded since the last take, oldest first.
    story_moved: Vec<ipc::StoryChanged>,
    /// The steps of a librarian run that started or ended (`librarian.step`), folded since the last take, oldest first.
    librarian_moved: Vec<ipc::LibrarianStepMoved>,
    /// The notes a feature's Jobs sent were taken by one (`note.claimed`), folded since the last take, oldest first.
    notes_claimed: Vec<ipc::NoteClaimed>,
    /// The asides that moved (`session.aside`), each whole, folded since the last take, oldest first.
    asides_moved: Vec<ipc::Aside>,
    /// The machine's readings and limit changes (`vitals.changed`), folded since the last take, oldest first.
    vitals_moved: Vec<ipc::VitalsChanged>,
    /// A gap in the stream since the last take may have lost a `vitals.changed`, which Fleet does not replay.
    vitals_lost: bool,
    /// News since the last time it was taken: a thing that began to wait on him. Told once.
    arrived: Vec<CallArrival>,
    /// A Job's shells that opened, ended or were brought to the front since the last take. Told once.
    shells: Vec<ShellNews>,
    /// The acts an agent asked of a Job's browser (`browser.request`), and the page asks the owner answered in Needs you
    /// (`browser.ask_answered`), since the last take, oldest first. Told once: Fleet replays neither.
    browser: BrowserNews,
    /// The Jobs `session.removed` took away since the last take. Told once, so a screen drops what it held for each.
    removed: Vec<String>,
    /// The review runs `review_run.changed` carried since the last take, oldest first. Told once.
    review_runs: Vec<ipc::ReviewRun>,
    /// A gap in the stream since the last take may have lost a `review_run.changed`, which Fleet does not replay.
    review_runs_lost: bool,
    /// The review lists `review_lists.changed` carried since the last take, one for each project, the last it said.
    review_lists: Vec<ipc::ReviewListsChanged>,
    /// A gap in the stream since the last take may have lost a `review_lists.changed`, which Fleet does not replay.
    review_lists_lost: bool,
    /// The port of the Fleet last connected to, so a command goes where the events come from.
    port: Option<u16>,
    /// The stylesheet Fleet checked for a mod, with the `changed_at` of the row it was checked for.
    sheets: BTreeMap<String, (Option<Instant>, String)>,
    /// The threads a view has read, by Job id. Fleet sends a tail for each of these and no other.
    pub threads: BTreeMap<String, HeldThread>,
    /// The Needs you of each Job a view has read, by Job id.
    pub needs: BTreeMap<String, HeldNeeds>,
    /// Each Job's watches, live and ended, newest first, as `watches.changed` last carried them or
    /// `list_watches` answered when a view first asked. By Job id.
    pub watches: BTreeMap<String, Vec<WatchSummary>>,
    /// The Jobs whose watches a view has asked for since the connection, so each is read once.
    watches_asked: BTreeSet<String>,
    /// The Jobs `watches.changed` has spoken for since the connection: an older read must not land over it.
    watches_spoken: BTreeSet<String>,
    /// The Jobs whose graphs a view has asked for since the connection or the last gap, so each is read once.
    graphs_asked: BTreeSet<String>,
    /// The `graphs.changed` folded since the last take, oldest first: the connection puts each in its Job's book.
    graphs_moved: Vec<GraphsChanged>,
    /// The map of the Jobs below each Job a view asked about, as `get_job_map` last answered, by the Job's id.
    pub job_maps: BTreeMap<String, JobMap>,
    /// The Jobs whose map a view has asked for since the connection or the last gap, so each is read once.
    job_maps_asked: BTreeSet<String>,
    /// Reads of a map started so far: an answer lands only if no newer read of the same Job was started after it.
    job_map_reads: BTreeMap<String, u64>,
    /// The Jobs whose `job_map.changed` was folded since the last take, oldest first.
    job_maps_moved: Vec<String>,
    /// Moves on each `kit.changed` and each gap in the stream: Kit reads its link again.
    pub kit_moved: u64,
    /// The workflow changes a proposed workflow's card was read for, by change id. Absent until read,
    /// and where Fleet lists none by that id.
    pub workflow_changes: BTreeMap<i64, WorkflowChange>,
}

impl Held {
    pub(crate) fn new() -> Self {
        Held {
            state: LinkState::NotRunning("not yet read".into()),
            jobs: Vec::new(),
            cursor: None,
            theme: None,
            key_bindings: None,
            first_run_answered: None,
            mods: None,
            build: None,
            disk: None,
            offers: None,
            build_notes: None,
            queued: None,
            calls: None,
            repositories: None,
            projects: None,
            merge_lines: None,
            plan_usage: None,
            downshift: None,
            agent_sign_in: None,
            harness_setup: None,
            clashes: None,
            fleet_asks: None,
            fleet_asks_due: false,
            presence: None,
            silent_since: None,
            read_at: None,
            dropped: None,
            notifications: true,
            ui_sounds: true,
            deep_links: None,
            workflows_off: false,
            settings_stamp: 0,
            open_group: true,
            workflows: None,
            subagents_moved: Vec::new(),
            for_you_moved: Vec::new(),
            story_moved: Vec::new(),
            librarian_moved: Vec::new(),
            notes_claimed: Vec::new(),
            asides_moved: Vec::new(),
            vitals_moved: Vec::new(),
            vitals_lost: false,
            arrived: Vec::new(),
            shells: Vec::new(),
            browser: BrowserNews::default(),
            removed: Vec::new(),
            review_runs: Vec::new(),
            review_runs_lost: false,
            review_lists: Vec::new(),
            review_lists_lost: false,
            port: None,
            sheets: BTreeMap::new(),
            threads: BTreeMap::new(),
            needs: BTreeMap::new(),
            watches: BTreeMap::new(),
            watches_asked: BTreeSet::new(),
            watches_spoken: BTreeSet::new(),
            graphs_asked: BTreeSet::new(),
            graphs_moved: Vec::new(),
            job_maps: BTreeMap::new(),
            job_maps_asked: BTreeSet::new(),
            job_map_reads: BTreeMap::new(),
            job_maps_moved: Vec::new(),
            kit_moved: 0,
            workflow_changes: BTreeMap::new(),
        }
    }

    /// Whether the view held for this Job was read for this very list, so asking again would answer the same.
    pub fn needs_current(&self, session: &str, key: &NeedsKey) -> bool {
        self.needs.get(session).is_some_and(|held| held.read_for == *key)
    }

    /// A thread read whole replaces the one held.
    pub fn thread_read(&mut self, read: JobThread) {
        let id = read.session_id.as_str().to_string();
        let version = self.threads.get(&id).map_or(1, |held| held.version + 1);
        // A change that landed while this was being read is not in it: its mark outlives the read.
        let stale = self.threads.get(&id).is_some_and(|held| held.stale);
        self.threads.insert(id, HeldThread { stale, ..HeldThread::from_read(read, version) });
    }

    /// A read of `session`'s thread has begun: the change it marked stale is in what that read fetches, so
    /// the mark stands for the changes that come after.
    fn began_thread_read(&mut self, session: &str) {
        if let Some(held) = self.threads.get_mut(session) {
            held.stale = false;
        }
    }

    /// The Jobs whose threads must be read again, each once.
    pub fn stale_threads(&self) -> BTreeSet<String> {
        self.threads.iter().filter(|(_, held)| held.stale).map(|(id, _)| id.clone()).collect()
    }

    /// The first item of `session`'s thread that changed since this was last asked, and nothing
    /// changed since after it. A view measures its list from there.
    pub fn take_dirty(&mut self, session: &str) -> Option<usize> {
        self.threads.get_mut(session)?.dirty_from.take()
    }

    /// Older items read for a Job go before the ones held.
    pub fn thread_older(&mut self, read: JobThread) {
        if let Some(held) = self.threads.get_mut(read.session_id.as_str()) {
            held.older_read(read);
        }
    }

    /// How many items went before the first since this was last asked.
    pub fn take_prepended(&mut self, session: &str) -> usize {
        self.threads.get_mut(session).map_or(0, |held| std::mem::take(&mut held.prepended))
    }

    fn all_stale(&mut self) {
        self.threads.values_mut().for_each(|held| held.stale = true);
        self.kit_moved += 1;
        self.review_runs_lost = true;
        self.review_lists_lost = true;
        self.vitals_lost = true;
        // A gap may have lost a `watches.changed`: each Job's watches are read again when a view next asks.
        self.watches_asked.clear();
        self.watches_spoken.clear();
        // And a `graphs.changed`: each Job's graphs are read whole again when a view next asks.
        self.graphs_asked.clear();
        // And a `job_map.changed`: each map is read again when a view next asks.
        self.job_maps_asked.clear();
        // And a `fleet_asks.changed`: To review is read again.
        self.fleet_asks_due = true;
    }

    /// Whether To review is to be read again, once since the last time this was asked.
    pub fn take_fleet_asks_due(&mut self) -> bool {
        std::mem::take(&mut self.fleet_asks_due)
    }

    /// A read of a Job's watches lands unless `watches.changed` has spoken for that Job since it was asked.
    fn watches_read(&mut self, list: WatchList) {
        let id = list.session_id.as_str().to_string();
        if !self.watches_spoken.contains(&id) {
            self.watches.insert(id, list.watches);
        }
    }

    /// The checked stylesheets of the theme mods that are on and valid, by mod name. A sheet checked
    /// for an older version of a mod than the list now shows is not offered.
    pub fn theme_sheets(&self) -> BTreeMap<String, String> {
        let listed = self.mods.as_deref().unwrap_or_default();
        self.sheets
            .iter()
            .filter(|(name, (at, _))| {
                listed.iter().any(|row| {
                    &row.name == *name
                        && row.enabled
                        && row.valid
                        && row.kind.is_none_or(|kind| kind == ModKind::Theme)
                        && &row.changed_at == at
                })
            })
            .map(|(name, (_, css))| (name.clone(), css.clone()))
            .collect()
    }

    /// The port Fleet answers on while it is connected, or `None`: a command asked then has nobody to ask.
    pub fn port(&self) -> Option<u16> {
        match self.state {
            LinkState::Connected => self.port,
            _ => None,
        }
    }

    /// The live link, as the title bar reads it.
    pub fn link(&self) -> crate::titlebar::LiveLink {
        crate::titlebar::LiveLink {
            state: self.state.clone(),
            presence: self.presence.clone(),
            silent_since: self.silent_since,
            read_at: self.read_at,
            dropped: self.dropped,
        }
    }

    /// Whether the person snoozed this Job: it works on, and raises no banner, sound or Dock count until its
    /// `snoozed_until` clears. **Fleet's calls do not leave a snoozed Job out** (`standing_calls.rs` reads
    /// only a pause), so what puts a call on the OS leaves it out here. Fleet itself already holds back
    /// Pocket's pushes for it.
    pub fn snoozed(&self, session_id: &str) -> bool {
        self.jobs.iter().any(|job| job.id.as_str() == session_id && job.snoozed_until.is_some())
    }

    /// Whether this Job runs on a Mac that cannot be reached, among `macs`, asleep or frozen on another build: it stops
    /// pulling at him here, as a snoozed Job's does, and stays findable at the foot of the list.
    pub fn unreachable(&self, session_id: &str, macs: &[ipc::Mac]) -> bool {
        self.jobs.iter().any(|job| job.id.as_str() == session_id && crate::pairing::is_unreachable(macs, job.mac.as_deref()))
    }

    /// The Dock count: the calls still to be opened, one for each owner, but for a snoozed Job's or one on a Mac
    /// that cannot be reached. `None` until Fleet has answered.
    pub fn dock_count(&self, macs: &[ipc::Mac]) -> Option<usize> {
        self.calls.as_ref().map(|calls| {
            calls.unopened().into_iter().filter(|call| !call.session_id.as_ref().is_some_and(|job| self.snoozed(job.as_str()) || self.unreachable(job.as_str(), macs))).count()
        })
    }

    /// The pull requests asked of him by name that he has not opened: the figure beside Reviews. Zero until Fleet answers.
    pub fn reviews_unopened(&self) -> usize {
        self.calls.as_ref().map_or(0, StandingCalls::reviews_unopened)
    }

    /// The pull request a `review_requested` call of this key asks him to review, while the call stands.
    pub fn review_asked(&self, key: &str) -> Option<&ipc::ReviewAsked> {
        self.calls.as_ref()?.calls.iter().find(|call| call.key == key)?.review.as_ref()
    }

    /// Whether he has opened what the call of this key asks, or it no longer stands. False until Fleet answers.
    pub fn call_settled(&self, key: &str) -> bool {
        self.calls.as_ref().is_some_and(|calls| !calls.calls.iter().any(|call| call.key == key && !call.opened))
    }

    /// The news folded since the last take, oldest first, but for a snoozed Job's or one on a Mac that cannot be reached.
    pub fn take_arrived(&mut self, macs: &[ipc::Mac]) -> Vec<CallArrival> {
        let arrived = std::mem::take(&mut self.arrived);
        arrived.into_iter().filter(|one| !self.snoozed(one.session_id.as_str()) && !self.unreachable(one.session_id.as_str(), macs)).collect()
    }

    /// The subagents whose own thread moved, folded since the last take, oldest first.
    pub fn take_subagents_moved(&mut self) -> Vec<ipc::SessionSubagentChanged> {
        std::mem::take(&mut self.subagents_moved)
    }

    /// The Jobs whose For you moved, folded since the last take, oldest first.
    pub fn take_for_you_moved(&mut self) -> Vec<ipc::ForYouChanged> {
        std::mem::take(&mut self.for_you_moved)
    }

    /// The Jobs whose story moved, folded since the last take, oldest first.
    pub fn take_story_moved(&mut self) -> Vec<ipc::StoryChanged> {
        std::mem::take(&mut self.story_moved)
    }

    /// The librarian's steps that moved, folded since the last take, oldest first.
    pub fn take_librarian_moved(&mut self) -> Vec<ipc::LibrarianStepMoved> {
        std::mem::take(&mut self.librarian_moved)
    }

    /// The notes a Job took, folded since the last take, oldest first.
    pub fn take_notes_claimed(&mut self) -> Vec<ipc::NoteClaimed> {
        std::mem::take(&mut self.notes_claimed)
    }

    /// The asides that moved, each as Fleet sent it whole, folded since the last take, oldest first.
    pub fn take_asides_moved(&mut self) -> Vec<ipc::Aside> {
        std::mem::take(&mut self.asides_moved)
    }

    /// The shells' news folded since the last take, oldest first.
    pub fn take_shells(&mut self) -> Vec<ShellNews> {
        std::mem::take(&mut self.shells)
    }

    /// The `graphs.changed` folded since the last take, oldest first.
    pub fn take_graphs_moved(&mut self) -> Vec<GraphsChanged> {
        std::mem::take(&mut self.graphs_moved)
    }

    /// The `job_map.changed` folded since the last take, oldest first.
    pub fn take_job_maps_moved(&mut self) -> Vec<String> {
        std::mem::take(&mut self.job_maps_moved)
    }

    /// A Job's graph cards came or went: its thread measures again from its first `show_graph` call, whose place
    /// was drawn without a card, or with one.
    fn graphs_placed(&mut self, session: &str) {
        if let Some(held) = self.threads.get_mut(session) {
            if let Some(at) = held.items.iter().position(|item| matches!(item, ThreadItem::Graph(_))) {
                held.mark_dirty(at);
                held.version += 1;
            }
        }
    }

    /// The Job browser's news folded since the last take, oldest first.
    pub fn take_browser(&mut self) -> BrowserNews {
        std::mem::take(&mut self.browser)
    }

    /// The rows `session.removed` let go, folded since the last take.
    pub fn take_removed(&mut self) -> Vec<String> {
        std::mem::take(&mut self.removed)
    }

    /// `session.removed`: the row held from another Mac is gone, and so is everything read for it.
    fn remove(&mut self, id: &str) {
        self.jobs.retain(|held| held.id.as_str() != id);
        self.threads.remove(id);
        self.needs.remove(id);
        self.watches.remove(id);
        self.watches_asked.remove(id);
        self.watches_spoken.remove(id);
        self.graphs_asked.remove(id);
        self.job_maps.remove(id);
        self.job_maps_asked.remove(id);
        self.removed.push(id.to_string());
    }

    /// The readings and limit changes since the last take, and whether a gap may have lost one.
    pub fn take_vitals_moved(&mut self) -> (Vec<ipc::VitalsChanged>, bool) {
        (std::mem::take(&mut self.vitals_moved), std::mem::take(&mut self.vitals_lost))
    }

    /// The review runs that moved since the last take, and whether a gap may have lost one.
    pub fn take_review_runs(&mut self) -> (Vec<ipc::ReviewRun>, bool) {
        (std::mem::take(&mut self.review_runs), std::mem::take(&mut self.review_runs_lost))
    }

    /// The review lists that moved since the last take, the last for each project, and whether a gap may have lost one.
    pub fn take_review_lists(&mut self) -> (Vec<ipc::ReviewListsChanged>, bool) {
        (std::mem::take(&mut self.review_lists), std::mem::take(&mut self.review_lists_lost))
    }

    /// A read behind kept lists ended: it replaces an earlier one for the same project not yet taken.
    fn review_lists_changed(&mut self, changed: ipc::ReviewListsChanged) {
        match self.review_lists.iter_mut().find(|held| held.project == changed.project) {
            Some(held) => *held = changed,
            None => self.review_lists.push(changed),
        }
    }

    fn set_settings(&mut self, list: &SettingsList) {
        self.settings_stamp += 1;
        let switch = list.settings.iter().find(|one| one.key == "features.notifications").map(|one| &one.value);
        self.notifications = switch != Some(&SettingValue::Bool(false));
        let value = |key: &str| list.settings.iter().find(|one| one.key == key).map(|one| &one.value);
        // On unless the list says false, as `settings.ts` reads it.
        self.deep_links = Some(value("features.deepLinks") != Some(&SettingValue::Bool(false)));
        self.ui_sounds = value("features.uiSounds") != Some(&SettingValue::Bool(false));
        crate::ui_sounds::set_on(self.ui_sounds);
        crate::ui_sounds::set_volume(match value("limits.uiSoundVolume") {
            Some(SettingValue::Integer(percent)) => *percent as f32,
            _ => 100.0,
        });
        crate::dials::set(list);
        crate::diff::set_code(list);
        crate::switches::set(list);
        self.workflows_off = value("features.workflows") == Some(&SettingValue::Bool(false));
        self.open_group = value("bridge.openGroup") != Some(&SettingValue::Bool(false));
    }

    fn listed(&mut self, mods: Vec<ModSummary>) {
        self.sheets.retain(|name, _| mods.iter().any(|row| &row.name == name));
        self.mods = Some(mods);
    }

    /// Fold one batch; the notes say what it held, one for the stream and one for each other fact.
    pub fn fold(&mut self, batch: Vec<Signal>) -> Vec<Note> {
        let mut lines = Vec::new();
        let (mut events, mut resyncs, mut missed) = (0usize, 0usize, 0u64);
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for signal in batch {
            match signal {
                Signal::State(state) => {
                    if let LinkState::Connecting { port, .. } = &state {
                        self.port = Some(*port);
                    }
                    if state != self.state {
                        lines.push(describe(&state));
                        if !matches!(state, LinkState::Connected) {
                            self.clashes = None;
                            self.disk = None;
                            self.fleet_asks = None;
                        } else {
                            self.fleet_asks_due = true;
                        }
                        if matches!(self.state, LinkState::Connected) {
                            self.dropped = Some(std::time::Instant::now());
                        }
                        if matches!(state, LinkState::Unreachable(_)) && !matches!(self.state, LinkState::Unreachable(_)) {
                            self.silent_since = Some(std::time::Instant::now());
                        }
                        self.state = state;
                    }
                }
                Signal::Presence(presence, path) => self.presence = Some((presence, path)),
                Signal::Jobs(jobs) => {
                    lines.push(Note::info("jobs read on connect").field("jobs", jobs.len()));
                    self.jobs = jobs;
                }
                Signal::JobsFailed(why) => lines.push(Note::warn("jobs could not be read").field("why", why)),
                Signal::Preferences(preferences) => {
                    crate::ways::hold(&preferences);
                    crate::listen::hold(&preferences);
                    if self.theme.as_deref() != Some(preferences.theme.as_str()) {
                        lines.push(Note::info("theme preference read").field("theme", preferences.theme.as_str()));
                    }
                    self.theme = Some(preferences.theme);
                    self.key_bindings = Some(preferences.key_bindings);
                    self.first_run_answered = Some(preferences.first_run_answered);
                    crate::settings::time::hold(&preferences.time_format);
                    crate::settings::motion::hold(&preferences.motion);
                    crate::settings::layout::hold(&preferences.layout_choices);
                }
                Signal::PreferencesFailed(why) => lines.push(Note::warn("preferences could not be read").field("why", why)),
                Signal::Disk(disk) => self.disk = disk,
                Signal::DiskFailed(why) => lines.push(Note::warn("the disk could not be read").field("why", why)),
                Signal::Mods(list) => {
                    lines.push(Note::info("mods read on connect").field("mods", list.mods.len()));
                    self.listed(list.mods);
                }
                Signal::ModsFailed(why) => lines.push(Note::warn("mods could not be read").field("why", why)),
                Signal::ModChecked { checked, changed_at } => match checked.css {
                    Some(css) if checked.valid => {
                        self.sheets.insert(checked.name, (changed_at, css));
                    }
                    _ => {
                        lines.push(
                            Note::warn("a mod did not pass its checks")
                                .field("mod", checked.name.as_str())
                                .field("problems", checked.problems.join("; ")),
                        );
                        self.sheets.remove(&checked.name);
                    }
                },
                Signal::Calls(calls) => self.calls = Some(calls),
                Signal::CallsFailed(why) => lines.push(Note::warn("calls could not be read").field("why", why)),
                Signal::Settings(list) => self.set_settings(&list),
                Signal::SettingsFailed(why) => lines.push(Note::warn("settings could not be read").field("why", why)),
                Signal::Repositories(list) => self.repositories = Some(list.repositories),
                Signal::RepositoriesFailed(why) => lines.push(Note::warn("repositories could not be read").field("why", why)),
                Signal::Projects(read) => self.projects = Some(read),
                Signal::Workflows(read) => self.workflows = Some(read),
                Signal::WorkflowsFailed(why) => lines.push(Note::warn("workflows could not be read").field("why", why)),
                Signal::ProjectsFailed(why) => lines.push(Note::warn("projects could not be read").field("why", why)),
                Signal::MergeLines(view) => self.merge_lines = Some(view.lines),
                Signal::MergeLinesFailed(why) => lines.push(Note::warn("the merge line could not be read").field("why", why)),
                Signal::Clashes(all) => self.clashes = Some(all),
                Signal::ClashesFailed(why) => lines.push(Note::warn("the write clashes could not be read").field("why", why)),
                Signal::PlanUsage(usage) => self.plan_usage = Some(usage),
                Signal::PlanUsageFailed(why) => lines.push(Note::warn("the plan usage could not be read").field("why", why)),
                Signal::Downshift(state) => self.downshift = Some(state),
                Signal::DownshiftFailed(why) => lines.push(Note::warn("the step down could not be read").field("why", why)),
                Signal::AgentSignIn(state) => self.agent_sign_in = Some(state),
                Signal::AgentSignInFailed(why) => lines.push(Note::warn("the agents' sign-in could not be read").field("why", why)),
                Signal::HarnessSetups(all) => self.harness_setup = Some(all.harnesses),
                Signal::HarnessSetupsFailed(why) => lines.push(Note::warn("the harness setup could not be read").field("why", why)),
                Signal::Offers(offers) => self.offers = Some(offers),
                Signal::OffersFailed(why) => lines.push(Note::warn("the preview offers could not be read").field("why", why)),
                Signal::BuildNotes(notes) => self.build_notes = Some(notes),
                Signal::BuildNotesFailed(why) => lines.push(Note::warn("the build notes could not be read").field("why", why)),
                Signal::Queued(list) => self.queued = Some(list),
                Signal::QueuedFailed(why) => lines.push(Note::warn("the sends waiting for another Mac could not be read").field("why", why)),
                Signal::Build(report) => self.build = Some(report),
                Signal::BuildFailed(why) => lines.push(Note::warn("the build could not be read").field("why", why)),
                Signal::Stream(StreamMessage::Resync(resync)) => {
                    self.read_at = Some(std::time::Instant::now());
                    resyncs += 1;
                    self.cursor = Some(resync.cursor);
                    self.all_stale();
                }
                Signal::Stream(StreamMessage::Missed(lost)) => {
                    self.read_at = Some(std::time::Instant::now());
                    missed += lost.dropped;
                    self.all_stale();
                }
                Signal::Stream(StreamMessage::Event(delivered)) => {
                    self.read_at = Some(std::time::Instant::now());
                    events += 1;
                    self.cursor = Some(delivered.cursor);
                    *kinds.entry(delivered.event.kind()).or_default() += 1;
                    // A row arrives whole and replaces the one held, never patches it.
                    match delivered.event {
                        Event::KitChanged(_) => self.kit_moved += 1,
                        Event::ReviewRunChanged { run } => self.review_runs.push(run),
                        Event::ReviewListsChanged(changed) => self.review_lists_changed(changed),
                        Event::SessionChanged(record) => {
                            match self.jobs.iter_mut().find(|held| held.id == record.id) {
                                // The row this Mac kept of a Job that moved away never stands over the other Mac's, as `list_sessions` has it.
                                Some(held) if held.mac.is_some() && record.mac.is_none() && crate::move_to_mac::moved(&record) => {}
                                Some(held) => *held = record,
                                None => self.jobs.push(record),
                            }
                        }
                        Event::SessionRemoved(gone) => self.remove(gone.session_id.as_str()),
                        // The list arrives whole and replaces the one held.
                        Event::ModsChanged(list) => self.listed(list.mods),
                        Event::SessionSubagent(moved) => self.subagents_moved.push(moved),
                        Event::SessionForYou(moved) => self.for_you_moved.push(moved),
                        Event::SessionStory(moved) => self.story_moved.push(moved),
                        Event::LibrarianStep(moved) => self.librarian_moved.push(moved),
                        Event::NoteClaimed(claimed) => self.notes_claimed.push(claimed),
                        Event::VitalsChanged(changed) => self.vitals_moved.push(changed),
                        // An aside arrives whole: the side chat replaces the one it holds by its id.
                        Event::SessionAside(aside) => self.asides_moved.push(aside),
                        Event::JobThreadTail(tail) => {
                            if let Some(held) = self.threads.get_mut(tail.session_id.as_str()) {
                                held.tailed(tail);
                            }
                        }
                        // Further back than a tail carries. What is held runs to the thread's end, so it holds
                        // `from` or only items after it, and either way it reads again.
                        Event::JobThreadChanged(changed) => {
                            if let Some(held) = self.threads.get_mut(changed.session_id.as_str()) {
                                held.stale = true;
                            }
                        }
                        // The calls arrive whole; the news rides with them and is told once.
                        Event::CallsChanged(changed) => {
                            self.calls = Some(StandingCalls { calls: changed.calls });
                            self.arrived.extend(changed.arrived);
                        }
                        Event::SettingsChanged(list) => self.set_settings(&list),
                        Event::RepositoriesChanged(list) => self.repositories = Some(list.repositories),
                        // His projects arrive whole and replace the ones held.
                        Event::ProjectsChanged(read) => self.projects = Some(read),
                        // The merge lines arrive whole and replace the ones held.
                        Event::MergeLineViewChanged(view) => self.merge_lines = Some(view.lines),
                        Event::WriteClashesChanged(all) => self.clashes = Some(all),
                        Event::PlanUsageChanged(usage) => self.plan_usage = Some(usage),
                        Event::ModelDownshiftChanged(state) => self.downshift = Some(state),
                        Event::AgentSignInChanged(state) => self.agent_sign_in = Some(state),
                        // One harness's row, replaced by its name.
                        Event::HarnessSetupChanged(one) => {
                            let all = self.harness_setup.get_or_insert_with(Vec::new);
                            match all.iter_mut().find(|held| held.harness == one.harness) {
                                Some(held) => *held = one,
                                None => all.push(one),
                            }
                        }
                        // The offers arrive whole and replace the ones held.
                        Event::PreviewOffersChanged(offers) => self.offers = Some(offers),
                        // The notes arrive whole and replace the ones held.
                        Event::BuildNotesChanged(notes) => self.build_notes = Some(notes),
                        // The sends waiting arrive whole, every Mac's, and replace the ones held.
                        Event::QueuedChanged(list) => self.queued = Some(list),
                        // A Job's watches arrive whole and replace the ones held.
                        Event::WatchesChanged(list) => {
                            let id = list.session_id.as_str().to_string();
                            self.watches_spoken.insert(id.clone());
                            self.watches.insert(id, list.watches);
                        }
                        // A Job's cards arrive whole and its feeds' rows appended; the connection puts them in its book.
                        Event::GraphsChanged(changed) => self.graphs_moved.push(changed),
                        // Only the id is kept: the map is read again, never patched.
                        Event::JobMapChanged(changed) => self.job_maps_moved.push(changed.session_id.as_str().to_string()),
                        // The kind alone: To review is read again, as Fleet's asks are in no Job's record.
                        Event::FleetAsksChanged => self.fleet_asks_due = true,
                        Event::TerminalOpened(shell) => self.shells.push(ShellNews::Opened(shell)),
                        Event::TerminalExited(shell) => self.shells.push(ShellNews::Exited(shell)),
                        Event::TerminalShown(shell) => self.shells.push(ShellNews::Shown(shell)),
                        Event::BrowserRequest(request) => self.browser.requests.push(request),
                        Event::BrowserAskAnswered(answered) => self.browser.answered.push(answered),
                        _ => {}
                    }
                }
            }
        }
        if events + resyncs > 0 || missed > 0 {
            let kinds: Vec<String> = kinds.iter().map(|(kind, n)| format!("{kind} x{n}")).collect();
            let mut note = Note::info("stream batch folded")
                .field("events", events)
                .field("kinds", kinds.join(", "))
                .field("resyncs", resyncs)
                .field("missed", missed)
                .field("jobs_held", self.jobs.len());
            if let Some(at) = self.cursor {
                note = note.field("cursor", at.position());
            }
            lines.push(note);
        }
        lines
    }
}

fn describe(state: &LinkState) -> Note {
    match state {
        LinkState::NotRunning(why) => Note::info("Fleet is not running").field("why", why.as_str()),
        LinkState::Refused(why) => Note::warn("runtime file refused").field("why", why.as_str()),
        LinkState::ProtocolMismatch { fleet, ours } => Note::warn("protocol mismatch, not connecting")
            .field("fleet", fleet.to_string())
            .field("ours", ours.to_string()),
        LinkState::Connecting { port, pid } => {
            Note::info("connecting to Fleet").field("port", u32::from(*port)).field("pid", *pid)
        }
        LinkState::Starting => Note::info("Fleet has not answered yet and is still starting"),
        LinkState::Unreachable(why) => Note::warn("Fleet is unreachable").field("why", why.as_str()),
        LinkState::Connected => Note::info("connected to Fleet"),
    }
}

/// The book of `session`'s graphs, made empty where none is held yet.
fn graph_book(session: &str, cx: &mut gpui::App) -> gpui::Entity<FeedBook> {
    if let Some(book) = crate::graph::feeds::book(session, cx) {
        return book;
    }
    let book = gpui::AppContext::new(cx, |_| FeedBook::unread());
    cx.default_global::<Graphs>().by_job.insert(session.to_string(), book.clone());
    book
}

/// How old the merge line kept on disk may be and still draw on open (`remembered.ts`).
const MERGE_LINES_FRESH: chrono::Duration = chrono::Duration::minutes(5);

fn merge_lines_file() -> Option<std::path::PathBuf> {
    crate::jobs::deck_file().map(|deck| deck.with_file_name("native-merge-lines"))
}

/// The line as Fleet last said it, with when, so the next open can draw it before Fleet answers.
fn keep_merge_lines(lines: &[ipc::MergeLineView]) {
    let Some(path) = merge_lines_file() else { return };
    let kept = ipc::encode(&ipc::MergeLineViews { lines: lines.to_vec() })
        .map_err(|why| format!("{why:?}"))
        .and_then(|json| std::fs::write(&path, format!("{}\n{json}", chrono::Utc::now().to_rfc3339())).map_err(|why| why.to_string()));
    if let Err(why) = kept {
        Note::warn("the merge line was not kept").field("why", why).emit();
    }
}

/// The kept line, where it was kept within [`MERGE_LINES_FRESH`] of `now`.
fn kept_merge_lines(now: chrono::DateTime<chrono::Utc>) -> Option<Vec<ipc::MergeLineView>> {
    let text = std::fs::read_to_string(merge_lines_file()?).ok()?;
    let (at, json) = text.split_once('\n')?;
    let at = chrono::DateTime::parse_from_rfc3339(at).ok()?;
    (now.signed_duration_since(at) <= MERGE_LINES_FRESH).then_some(())?;
    ipc::decode::<ipc::MergeLineViews>("MergeLineViews", json.as_bytes()).ok().map(|read| read.lines)
}

/// The machine's readings and limit changes in one folded batch (`vitals.changed`), oldest first, and whether a gap in the
/// stream may have lost one, so the Vitals page reads `get_vitals` again.
pub struct VitalsMoved {
    pub changed: Vec<ipc::VitalsChanged>,
    pub lost: bool,
}

impl EventEmitter<VitalsMoved> for FleetConnection {}

/// What began to wait on him, since the last time this was said. Said once for each batch of events.
pub struct Arrived(pub Vec<CallArrival>);

impl EventEmitter<Arrived> for FleetConnection {}

/// The review runs that moved in one folded batch (`review_run.changed`), and whether a gap in the
/// stream may have lost one, so Reviews reads its runs again.
pub struct ReviewRunsMoved {
    pub runs: Vec<ipc::ReviewRun>,
    pub lost: bool,
}

impl EventEmitter<ReviewRunsMoved> for FleetConnection {}

/// The review lists a read behind kept lists ended with in one folded batch (`review_lists.changed`), one for
/// each project, and whether a gap in the stream may have lost one, so Reviews asks for the lists again.
pub struct ReviewListsMoved {
    pub changed: Vec<ipc::ReviewListsChanged>,
    pub lost: bool,
}

impl EventEmitter<ReviewListsMoved> for FleetConnection {}

/// The subagents whose own thread moved in one folded batch (`session.subagent`), for a view holding
/// one open to read it again.
pub struct SubagentsMoved(pub Vec<ipc::SessionSubagentChanged>);

impl EventEmitter<SubagentsMoved> for FleetConnection {}

/// The Jobs whose For you moved in one folded batch (`session.for_you`), for a view holding one to read it again.
pub struct ForYouMoved(pub Vec<ipc::ForYouChanged>);

impl EventEmitter<ForYouMoved> for FleetConnection {}

/// The Jobs whose story moved in one folded batch (`session.story`): his questions among it, for a view holding them to read again.
pub struct StoryMoved(pub Vec<ipc::StoryChanged>);

impl EventEmitter<StoryMoved> for FleetConnection {}

/// The librarian's steps that moved in one folded batch (`librarian.step`), for the Features screen to tick them off.
pub struct LibrarianStepsMoved(pub Vec<ipc::LibrarianStepMoved>);

impl EventEmitter<LibrarianStepsMoved> for FleetConnection {}

/// The notes sent to a feature's Jobs that one of them took, in one folded batch (`note.claimed`), for the layer's cards.
pub struct NotesClaimed(pub Vec<ipc::NoteClaimed>);

impl EventEmitter<NotesClaimed> for FleetConnection {}

/// The asides that moved in one folded batch (`session.aside`), each whole, for a side chat to replace the one it holds.
pub struct AsidesMoved(pub Vec<ipc::Aside>);

impl EventEmitter<AsidesMoved> for FleetConnection {}

/// One of a Job's shells, as `terminal.opened`, `terminal.exited` and `terminal.shown` tell it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellNews {
    Opened(ipc::JobTerminal),
    Exited(ipc::JobTerminal),
    /// The agent asked for it in front (`show_terminal`).
    Shown(ipc::JobTerminal),
}

/// What happened in the Jobs' browsers in one folded batch: the acts agents asked for, which Bridge answers, and the page asks the
/// owner answered in Needs you.
#[derive(Default)]
pub struct BrowserNews {
    pub requests: Vec<ipc::BrowserRequest>,
    pub answered: Vec<ipc::BrowserAskAnswered>,
}

impl EventEmitter<BrowserNews> for FleetConnection {}

/// The Jobs `session.removed` took away in one folded batch, for the list and the open Job to let go of.
pub struct Removed(pub Vec<String>);

impl EventEmitter<Removed> for FleetConnection {}

/// The shells' news in one folded batch, for a Job's terminal tabs to follow.
pub struct Shells(pub Vec<ShellNews>);

impl EventEmitter<Shells> for FleetConnection {}

pub struct FleetConnection {
    held: Held,
    /// The Jobs whose thread is being read now, so one read is not asked twice.
    reading: BTreeSet<String>,
    /// The Jobs whose older items are being read now.
    earlier: BTreeSet<String>,
    /// The Jobs whose last read failed: not asked again until a view asks with `retry`, or the
    /// redraw a failure causes would ask for ever.
    failed: BTreeSet<String>,
    /// The Jobs in `failed` whose Mac could not be reached when the read failed: no toast, and a read again once it can.
    asleep_failed: BTreeSet<String>,
    /// The Jobs whose Needs you is being read now, by the `waiting_for` asked for.
    needs_reading: BTreeMap<String, NeedsKey>,
    /// The Jobs whose last Needs you read failed, by the `waiting_for` asked for: not asked again until
    /// the list changes, or the redraw a failure causes would ask for ever.
    needs_failed: BTreeMap<String, NeedsKey>,
    /// The build read every [`FOLLOW`] after an act, until the report stops saying a change is under way.
    following: Option<Task<()>>,
    /// The workflow changes asked for, by id and the definition the card showed, so one is asked
    /// once per text and a send back that redrafts it is asked again.
    changes_asked: BTreeSet<(i64, u64)>,
    /// Reads of To review started so far: an answer lands only if no newer read was started after it.
    fleet_ask_reads: u64,
    /// Kept, or the drain is cancelled with it.
    _drain: Task<()>,
}

/// How often the build is read while a restart, revert, swap or snapshot is under way (`FOLLOW_MS`).
const FOLLOW: std::time::Duration = std::time::Duration::from_secs(2);
/// A change still under way after this is a script that died, and the follow stops (`FOLLOW_FOR_MS`).
const FOLLOW_FOR: std::time::Duration = std::time::Duration::from_secs(20 * 60);

/// What the build switcher asks of Fleet, as Electron's `FleetBuilds` asks it.
#[derive(Clone, Debug, PartialEq)]
pub enum BuildAct {
    Change(ipc::ChangeFleetBuild),
    /// `POST /macs/update`: this Mac and another onto one build, from [`crate::pairing::refresh_act`].
    Macs(ipc::UpdateMac),
    Revert,
    Swap,
    Keep,
    Pick(ipc::PickFleetBuildJob),
}

impl BuildAct {
    pub(crate) fn route(&self) -> &'static str {
        match self {
            BuildAct::Change(_) => "/fleet/build/change",
            BuildAct::Macs(_) => "/macs/update",
            BuildAct::Revert => "/fleet/build/revert",
            BuildAct::Swap => "/fleet/build/swap",
            BuildAct::Keep => "/fleet/build/keep",
            BuildAct::Pick(_) => "/fleet/build/pick",
        }
    }

    pub(crate) fn body(&self) -> Option<Result<String, String>> {
        let encoded = |body: Result<String, ipc::Unencodable>| body.map_err(|why| format!("{why:?}"));
        match self {
            BuildAct::Change(change) => Some(encoded(ipc::encode(change))),
            BuildAct::Macs(update) => Some(encoded(ipc::encode(update))),
            BuildAct::Pick(pick) => Some(encoded(ipc::encode(pick))),
            BuildAct::Revert | BuildAct::Swap | BuildAct::Keep => None,
        }
    }
}

/// Where the Refresh row is skipped.
const SKIP_OFFERS: &str = "/fleet/build/offers/skip";

/// The body that skips the Refresh row with this id.
fn skip_body(id: &str) -> Result<String, String> {
    ipc::encode(&ipc::SkipPreviewRefresh { id: id.to_string() }).map_err(|why| format!("{why:?}"))
}

/// A restart, revert, swap or snapshot is under way, so the build is followed.
fn changing(report: &FleetBuildReport) -> bool {
    report.restarting.is_some() || report.refresh.is_some() || report.reverting || report.swapping || report.snapshot.as_ref().is_some_and(|kept| kept.state == ipc::SnapshotState::Building)
}

impl FleetConnection {
    /// A build change Fleet said yes to from a press outside `build_act`, marked restarting at once as `build_act` marks it,
    /// so every Refresh preview reads the rebuild until Fleet's report says it ended.
    pub fn restarting(&mut self, build: ipc::BuildSource, cx: &mut Context<Self>) {
        if let Some(report) = self.held.build.as_mut() {
            report.failed = None;
            report.restarting = Some(build);
            cx.notify();
        }
    }

    /// The readings and limit changes folded since the last batch, told to the Vitals page once.
    fn tell_vitals(&mut self, cx: &mut Context<Self>) {
        let (changed, lost) = self.held.take_vitals_moved();
        if !changed.is_empty() || lost {
            cx.emit(VitalsMoved { changed, lost });
        }
    }

    /// The build report as Fleet would say it, for a test.
    #[cfg(test)]
    pub fn build_said(&mut self, report: FleetBuildReport, cx: &mut Context<Self>) {
        self.held.build = Some(report);
        cx.notify();
    }

    /// What Fleet has said, folded. Read it in an `observe` handler; it moves once per batch.
    pub fn held(&self) -> &Held {
        &self.held
    }

    /// Whether a read of Job `session`'s Needs you for `key` is under way now: the view for that key is still to come.
    pub fn needs_coming(&self, session: &str, key: &NeedsKey) -> bool {
        self.needs_reading.get(session) == Some(key)
    }

    /// `POST /preferences/save` answered with every preference as it now stands. Preferences are read once a
    /// connection, so a save made here is folded in as that read would be, and what observes them applies it.
    pub fn preferences_saved(&mut self, answer: ipc::Preferences, cx: &mut Context<Self>) {
        for line in self.held.fold(vec![Signal::Preferences(answer)]) {
            line.emit();
        }
        cx.notify();
    }

    /// See [`Held::take_dirty`]. No redraw: the view that asks is already drawing.
    pub fn take_dirty(&mut self, session: &str) -> Option<usize> {
        self.held.take_dirty(session)
    }

    /// See [`Held::take_prepended`].
    pub fn take_prepended(&mut self, session: &str) -> usize {
        self.held.take_prepended(session)
    }

    /// Whether older items of this Job's thread are being read.
    /// Whether the Job's thread is being read again now, as Electron's `refreshing` reads its `reading` list.
    pub fn reading(&self, session: &str) -> bool {
        self.reading.contains(session)
    }

    pub fn reading_older(&self, session: &str) -> bool {
        self.earlier.contains(session)
    }

    /// Read the items before the first one held (`GET /sessions/thread?before=`) off the main thread and
    /// put them in front. A read already under way is not asked twice; a refusal is noted.
    pub fn read_older(&mut self, session: &str, cx: &mut Context<Self>) {
        let Some(port) = self.held.port() else { return };
        let Some(before) = self.held.threads.get(session).and_then(|held| held.older.clone()) else { return };
        if !self.earlier.insert(session.to_string()) {
            return;
        }
        let id = session.to_string();
        let path = format!("/sessions/thread?session_id={session}&before={before}");
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    let (status, bytes) = runtime.block_on(crate::transport::get(port, &path))?;
                    if !(200..300).contains(&status) {
                        return Err(format!("Fleet answered {status}: {}", String::from_utf8_lossy(&bytes)));
                    }
                    ipc::decode::<JobThread>("JobThread", &bytes).map_err(|why| why.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.earlier.remove(&id);
                match answer {
                    Ok(read) => this.held.thread_older(read),
                    Err(why) => Note::warn("older items of a Job's thread could not be read").field("job", id.as_str()).field("why", why).emit(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// A revert has been asked and Fleet took it: the report says so until the next read, as Electron's
    /// `FleetBuilds.revert` marks it, so the menu's item goes off at once. The old failure is gone.
    pub fn mark_reverting(&mut self, cx: &mut Context<Self>) {
        if let Some(build) = self.held.build.as_mut() {
            build.reverting = true;
            build.failed = None;
            cx.notify();
        }
        self.follow(false, cx);
    }

    /// Ask Fleet for a build act off the main thread. A change, revert or swap Fleet took is marked on the
    /// report at once and followed; one it refused is said on the report's `failed` line, where a failed
    /// restart is said. A pick or a keep is read again at once, and a refusal of one is noted, as Electron
    /// leaves it to the row pressed.
    pub fn build_act(&mut self, act: BuildAct, cx: &mut Context<Self>) {
        let Some(port) = self.held.port() else {
            Note::warn("not sent: no Fleet is connected").field("route", act.route()).emit();
            return;
        };
        let route = act.route();
        let body = act.body();
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    match body {
                        Some(body) => runtime.block_on(crate::transport::post(port, route, body?)),
                        None => runtime.block_on(crate::transport::post_bare(port, route)),
                    }
                })
                .await;
            let outcome = crate::revert::outcome_of(route, read);
            let _ = this.update(cx, |this, cx| {
                let took = outcome == crate::revert::Outcome::Started;
                let marks = matches!(act, BuildAct::Change(_) | BuildAct::Macs(_) | BuildAct::Revert | BuildAct::Swap);
                match (took, this.held.build.as_mut()) {
                    (true, Some(build)) if marks => {
                        build.failed = None;
                        match &act {
                            BuildAct::Change(change) => build.restarting = Some(change.build),
                            BuildAct::Macs(update) => build.restarting = Some(update.build.unwrap_or(ipc::BuildSource::Main)),
                            BuildAct::Revert => build.reverting = true,
                            _ => build.swapping = true,
                        }
                    }
                    // Both Macs are asked from places with no failed line, so Fleet's words go to a toast.
                    (false, _) if matches!(act, BuildAct::Macs(_)) => match &outcome {
                        crate::revert::Outcome::Refused(refusal) => crate::toasts::tell_refused("The Macs were not updated", refusal.clone(), cx),
                        _ => crate::toasts::tell(crate::revert::why_not(&outcome), cx),
                    },
                    (false, Some(build)) if marks => build.failed = Some(crate::revert::why_not(&outcome)),
                    (false, _) => Note::warn("Fleet refused a build act").field("route", route).field("why", crate::revert::why_not(&outcome)).emit(),
                    _ => {}
                }
                cx.notify();
                if took {
                    this.follow(!marks, cx);
                }
            });
        })
        .detach();
    }

    /// Fleet's answer to a take-back: every send still waiting, which replaces the list held.
    pub fn hold_queued(&mut self, list: ipc::QueuedList, cx: &mut Context<Self>) {
        self.held.queued = Some(list);
        cx.notify();
    }

    /// Skip the Refresh row (`POST /fleet/build/offers/skip`) off the main thread. Fleet's answer takes the row out
    /// of the offers held; a refusal is a toast in Fleet's words, and the bar draws the row as Fleet last said it.
    pub fn skip_offers(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(port) = self.held.port() else {
            Note::warn("not sent: no Fleet is connected").field("route", SKIP_OFFERS).emit();
            cx.defer(|cx| crate::titlebar::offers_refused(cx));
            return;
        };
        let sent = id.clone();
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    runtime.block_on(crate::transport::post(port, SKIP_OFFERS, skip_body(&sent)?))
                })
                .await;
            let outcome = crate::revert::outcome_of(SKIP_OFFERS, read);
            let _ = this.update(cx, |this, cx| {
                if outcome == crate::revert::Outcome::Started {
                    if let Some(offers) = this.held.offers.as_mut() {
                        if offers.refresh.as_ref().is_some_and(|refresh| refresh.id == id) {
                            offers.refresh = None;
                        }
                    }
                } else {
                    let why = crate::revert::why_not(&outcome);
                    Note::warn("Fleet refused the skip").field("route", SKIP_OFFERS).field("why", why.as_str()).emit();
                    cx.defer(move |cx| {
                        match outcome {
                            crate::revert::Outcome::Refused(refusal) => crate::toasts::tell_refused("The refresh was not skipped", refusal, cx),
                            _ => crate::toasts::tell(why, cx),
                        }
                        crate::titlebar::offers_refused(cx);
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Read the disk again (`GET /health`), as the Fleet popover opens, so the figure it shows is fresh. A read
    /// that failed leaves what is held, and says so in the log.
    pub fn read_disk(&mut self, cx: &mut Context<Self>) {
        let Some(port) = self.held.port() else { return };
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    runtime.block_on(crate::link::read_disk(port))
                })
                .await;
            let _ = this.update(cx, |this, cx| match read {
                Ok(disk) => {
                    if this.held.disk != disk {
                        this.held.disk = disk;
                        cx.notify();
                    }
                }
                Err(why) => Note::warn("the disk could not be read").field("why", why).emit(),
            });
        })
        .detach();
    }

    /// Read the build every [`FOLLOW`] (the first at once where `now`) while a change is under way, or while
    /// Fleet is down in the middle of one, for at most [`FOLLOW_FOR`]. A later act starts it over.
    fn follow(&mut self, now: bool, cx: &mut Context<Self>) {
        let until = std::time::Instant::now() + FOLLOW_FOR;
        self.following = Some(cx.spawn(async move |this, cx| {
            let mut wait = !now;
            loop {
                if wait {
                    cx.background_executor().timer(FOLLOW).await;
                }
                wait = true;
                let Ok(port) = this.read_with(cx, |this, _| this.held.port()) else { return };
                if let Some(port) = port {
                    let read = cx
                        .background_executor()
                        .spawn(async move {
                            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                            let (status, bytes) = runtime.block_on(crate::transport::get(port, "/fleet/build"))?;
                            if !(200..300).contains(&status) {
                                return Err(format!("Fleet answered {status}"));
                            }
                            ipc::decode::<FleetBuildReport>("FleetBuildReport", &bytes).map_err(|why| why.to_string())
                        })
                        .await;
                    // A read that failed leaves the report held, as the minute's watch does.
                    if let Ok(report) = read {
                        let _ = this.update(cx, |this, cx| {
                            if this.held.build.as_ref() != Some(&report) {
                                this.held.build = Some(report);
                                cx.notify();
                            }
                        });
                    }
                }
                let Ok(going) = this.read_with(cx, |this, _| port.is_none() || this.held.build.as_ref().is_some_and(changing)) else { return };
                if !going || std::time::Instant::now() >= until {
                    return;
                }
            }
        }));
    }

    /// Read a Job's thread (`GET /sessions/thread`) off the main thread and hold it. Fleet follows the
    /// Job from this first read and sends its changes as `job_thread.tail`. A read already under
    /// way is not asked again; a refused one is a toast in Fleet's words, the view draws nothing for
    /// it, and it is asked again only with `retry`, which is the person opening the Job.
    /// Whether the last read of this Job's thread was refused, and none has been answered since.
    pub fn thread_refused(&self, session: &str) -> bool {
        self.failed.contains(session)
    }

    /// Read again the threads that failed while their Mac could not be reached, for each Mac that can be now.
    pub fn retry_woken(&mut self, cx: &mut Context<Self>) {
        if self.asleep_failed.is_empty() {
            return;
        }
        let macs = crate::pairing::macs(cx);
        let woken: Vec<String> = self.asleep_failed.iter().filter(|id| !self.held.unreachable(id, macs)).cloned().collect();
        for id in woken {
            self.asleep_failed.remove(&id);
            self.read_thread(&id, true, cx);
        }
    }

    pub fn read_thread(&mut self, session: &str, retry: bool, cx: &mut Context<Self>) {
        let Some(port) = self.held.port() else { return };
        if retry {
            self.failed.remove(session);
            self.asleep_failed.remove(session);
        } else if self.failed.contains(session) {
            return;
        }
        if !self.reading.insert(session.to_string()) {
            return;
        }
        self.held.began_thread_read(session);
        let id = session.to_string();
        let path = format!("/sessions/thread?session_id={session}");
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| Failed::from(why.to_string()))?;
                    let (status, bytes) = runtime.block_on(crate::transport::get(port, &path))?;
                    let bytes = crate::refusal::answered("GET", &path, None, status, bytes)?;
                    ipc::decode::<JobThread>("JobThread", &bytes).map_err(|why| Failed::from(why.to_string()))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.reading.remove(&id);
                match answer {
                    Ok(read) => {
                        this.held.thread_read(read);
                        // A change that came while it was read is marked still: read it now it can be.
                        if this.held.stale_threads().contains(&id) {
                            this.read_thread(&id, true, cx);
                        }
                    }
                    Err(failed) => {
                        this.failed.insert(id.clone());
                        let why = failed.to_string();
                        Note::warn("a Job's thread could not be read").field("job", id.as_str()).field("why", why.as_str()).emit();
                        // A Mac that cannot be reached is no fault to tell him of: the Job's panel says so quietly.
                        if this.held.unreachable(&id, crate::pairing::macs(cx)) {
                            this.asleep_failed.insert(id.clone());
                        } else {
                            cx.defer(move |cx| match failed {
                                Failed::Refused(refusal) => crate::toasts::tell_refused("The Job's thread was not read", refusal, cx),
                                Failed::Unanswered(why) => crate::toasts::tell(why, cx),
                            });
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Read a Job's Needs you (`GET /sessions/needs_you`) off the main thread and hold it, for the
    /// key the Job's record and the Jobs below it carry now. Asked again only when that key is not the one held,
    /// being read or failed for: a view calls this each time a record moves and the call is a compare.
    pub fn read_needs(&mut self, session: &str, waiting: NeedsKey, cx: &mut Context<Self>) {
        let Some(port) = self.held.port() else { return };
        if self.held.needs_current(session, &waiting)
            || self.needs_reading.get(session) == Some(&waiting)
            || self.needs_failed.get(session) == Some(&waiting)
        {
            return;
        }
        self.needs_reading.insert(session.to_string(), waiting.clone());
        let id = session.to_string();
        let path = format!("/sessions/needs_you?session_id={session}");
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    let (status, bytes) = runtime.block_on(crate::transport::get(port, &path))?;
                    if !(200..300).contains(&status) {
                        return Err(format!("Fleet answered {status}: {}", String::from_utf8_lossy(&bytes)));
                    }
                    ipc::decode::<NeedsYou>("NeedsYou", &bytes).map_err(|why| why.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.needs_reading.remove(&id);
                match answer {
                    Ok(view) => {
                        this.needs_failed.remove(&id);
                        this.held.needs.insert(id, HeldNeeds { view, read_for: waiting });
                    }
                    Err(why) => {
                        Note::warn("a Job's Needs you could not be read").field("job", id.as_str()).field("why", why).emit();
                        this.needs_failed.insert(id, waiting);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Read a Job's watches, live and ended (`GET /watches?session_id=&ended=true`), once since the
    /// connection; `watches.changed` keeps them current after. A failed read is asked again next time.
    pub fn read_watches(&mut self, session: &str, cx: &mut Context<Self>) {
        let Some(port) = self.held.port() else { return };
        if !self.held.watches_asked.insert(session.to_string()) {
            return;
        }
        let id = session.to_string();
        let path = format!("/watches?session_id={session}&ended=true");
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    let (status, bytes) = runtime.block_on(crate::transport::get(port, &path))?;
                    if !(200..300).contains(&status) {
                        return Err(ipc::decode::<ipc::WireError>("WireError", &bytes).map_or_else(|_| format!("Fleet answered {status}"), |error| error.message));
                    }
                    ipc::decode::<WatchList>("WatchList", &bytes).map_err(|why| why.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match answer {
                    Ok(list) => this.held.watches_read(list),
                    Err(why) => {
                        this.held.watches_asked.remove(&id);
                        Note::warn("a Job's watches could not be read").field("job", id.as_str()).field("why", why).emit();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Read a Job's graphs and every row their feeds keep (`GET /sessions/graphs?session_id=`) into its book, once since
    /// the connection or the last gap; `graphs.changed` keeps the book current after. A failed read is asked again next time.
    pub fn read_graphs(&mut self, session: &str, cx: &mut Context<Self>) {
        let Some(port) = self.held.port() else { return };
        if !self.held.graphs_asked.insert(session.to_string()) {
            return;
        }
        // The book is there from the ask, so a page the Job opens meanwhile watches the one the answer fills.
        let book = graph_book(session, cx);
        let id = session.to_string();
        let path = format!("/sessions/graphs?session_id={session}");
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    let (status, bytes) = runtime.block_on(crate::transport::get(port, &path))?;
                    if !(200..300).contains(&status) {
                        return Err(ipc::decode::<ipc::WireError>("WireError", &bytes).map_or_else(|_| format!("Fleet answered {status}"), |error| error.message));
                    }
                    ipc::decode::<GraphList>("GraphList", &bytes).map_err(|why| why.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match answer {
                    Ok(list) => {
                        book.update(cx, |book, cx| {
                            book.read_list(list);
                            cx.notify();
                        });
                        this.held.graphs_placed(&id);
                    }
                    Err(why) => {
                        this.held.graphs_asked.remove(&id);
                        Note::warn("a Job's graphs could not be read").field("job", id.as_str()).field("why", why).emit();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Read the map of the Jobs below a Job (`GET /sessions/job_map?session_id=`) off the main thread, once since the
    /// connection or the last gap; `job_map.changed` reads it again, and so does a failed read's next change.
    pub fn read_job_map(&mut self, session: &str, cx: &mut Context<Self>) {
        if self.held.job_maps_asked.contains(session) {
            return;
        }
        self.fetch_job_map(session, cx);
    }

    /// Read the map now, whether or not it was read before: the newest read started is the one that lands.
    fn fetch_job_map(&mut self, session: &str, cx: &mut Context<Self>) {
        let Some(port) = self.held.port() else { return };
        self.held.job_maps_asked.insert(session.to_string());
        let read = self.held.job_map_reads.entry(session.to_string()).or_insert(0);
        *read += 1;
        let read = *read;
        let id = session.to_string();
        let path = format!("/sessions/job_map?session_id={session}");
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    let (status, bytes) = runtime.block_on(crate::transport::get(port, &path))?;
                    if !(200..300).contains(&status) {
                        return Err(ipc::decode::<ipc::WireError>("WireError", &bytes).map_or_else(|_| format!("Fleet answered {status}"), |error| error.message));
                    }
                    ipc::decode::<JobMap>("JobMap", &bytes).map_err(|why| why.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.held.job_map_reads.get(&id) != Some(&read) {
                    return;
                }
                match answer {
                    Ok(map) => {
                        this.held.job_maps.insert(id, map);
                    }
                    Err(why) => {
                        // Kept asked: every draw asks again, so clearing it here re-reads in a tight loop. A
                        // `job_map.changed` or a new connection asks again.
                        Note::warn("a Job's map could not be read").field("job", id.as_str()).field("why", why).emit();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Each `job_map.changed` folded: a map a view holds or asked for is read again, once per Job however many came.
    fn job_maps_moved(&mut self, cx: &mut Context<Self>) {
        let mut moved = self.held.take_job_maps_moved();
        moved.sort();
        moved.dedup();
        for id in moved {
            if self.held.job_maps_asked.contains(&id) {
                self.fetch_job_map(&id, cx);
            }
        }
    }

    /// Read To review (`GET /sessions/to_review`) off the main thread and hold what Fleet asks him itself. The newest read
    /// started is the one that lands, and a read that failed leaves what is held and says so in the log.
    fn read_fleet_asks(&mut self, cx: &mut Context<Self>) {
        let Some(port) = self.held.port() else { return };
        self.fleet_ask_reads += 1;
        let read = self.fleet_ask_reads;
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    let (status, bytes) = runtime.block_on(crate::transport::get(port, "/sessions/to_review"))?;
                    if !(200..300).contains(&status) {
                        return Err(ipc::decode::<ipc::WireError>("WireError", &bytes).map_or_else(|_| format!("Fleet answered {status}"), |error| error.message));
                    }
                    ipc::decode::<ipc::ToReview>("ToReview", &bytes).map_err(|why| why.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.fleet_ask_reads != read {
                    return;
                }
                match answer {
                    Ok(list) => {
                        if this.held.fleet_asks.as_deref() != Some(list.fleet.as_slice()) {
                            this.held.fleet_asks = Some(list.fleet);
                            cx.notify();
                        }
                    }
                    Err(why) => Note::warn("what Fleet asks him could not be read").field("why", why).emit(),
                }
            });
        })
        .detach();
    }

    /// Each `graphs.changed` folded, into its Job's book. A Job no view asked for has no book and is read whole when
    /// one does; a book whose rows went by unseen is read again.
    fn graphs_moved(&mut self, cx: &mut Context<Self>) {
        for changed in self.held.take_graphs_moved() {
            let id = changed.session_id.as_str().to_string();
            let Some(book) = crate::graph::feeds::book(&id, cx) else { continue };
            let (taken, placed) = book.update(cx, |book, cx| {
                let before: Vec<String> = book.cards().iter().map(|card| card.id.clone()).collect();
                let taken = book.take_changed(changed);
                let placed = book.cards().iter().map(|card| card.id.as_str()).ne(before.iter().map(String::as_str));
                if taken != Taken::Unread {
                    cx.notify();
                }
                (taken, placed)
            });
            if placed {
                self.held.graphs_placed(&id);
            }
            if taken == Taken::Missed {
                self.held.graphs_asked.remove(&id);
                self.read_graphs(&id, cx);
            }
        }
    }

    /// Read workflow change `change` (`GET /workflows/changes`) off the main thread and hold it, for
    /// a proposed workflow's card to draw its steps. The thread row names the workflow but not where
    /// it is kept, so the repository's list is read, then Kit's. `after` is the definition the card
    /// shows: the same text is asked once, and one Fleet lists nowhere leaves the card on its text.
    pub fn read_workflow_change(&mut self, change: i64, workflow: &str, manifest: Option<&str>, after: &str, cx: &mut Context<Self>) {
        let Some(port) = self.held.port() else { return };
        let asked = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            after.hash(&mut hasher);
            (change, hasher.finish())
        };
        if !self.changes_asked.insert(asked) {
            return;
        }
        let workflow = crate::link::percent_encoded(workflow);
        let manifest = manifest.map(|manifest| format!("&manifest_id={}", crate::link::percent_encoded(manifest))).unwrap_or_default();
        let paths: Vec<String> =
            ["repository", "kit"].iter().map(|source| format!("/workflows/changes?workflow_id={workflow}&source={source}{manifest}")).collect();
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    for path in &paths {
                        let (status, bytes) = runtime.block_on(crate::transport::get(port, path))?;
                        if !(200..300).contains(&status) {
                            return Err(format!("Fleet answered {status}: {}", String::from_utf8_lossy(&bytes)));
                        }
                        let listed = ipc::decode::<WorkflowChanges>("WorkflowChanges", &bytes).map_err(|why| why.to_string())?;
                        if let Some(found) = listed.changes.into_iter().find(|one| one.id == change) {
                            return Ok(Some(found));
                        }
                    }
                    Ok(None)
                })
                .await;
            let _ = this.update(cx, |this, cx| match answer {
                Ok(Some(found)) => {
                    this.held.workflow_changes.insert(change, found);
                    cx.notify();
                }
                Ok(None) => {}
                Err(why) => Note::warn("a workflow change could not be read").field("change", change.to_string()).field("why", why).emit(),
            });
        })
        .detach();
    }

    pub fn new(cx: &mut Context<Self>) -> Self {
        let (tx, rx) = async_channel::unbounded();
        let home = std::env::var("HOME").ok();
        Note::info("native Bridge started").field("protocol", ipc::ProtocolId::current().to_string()).emit();
        // Its own thread and runtime: nothing here waits on the network. The thread ends when the
        // drain below is dropped and the channel closes.
        let spawned = std::thread::Builder::new().name("fleet-link".into()).spawn(move || {
            match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => runtime.block_on(link::run(tx, home)),
                Err(why) => Note::error("the Fleet link could not start its runtime").field("why", why.to_string()).emit(),
            }
        });
        if let Err(why) = spawned {
            Note::error("the Fleet link could not start its thread").field("why", why.to_string()).emit();
        }
        let drain = cx.spawn(async move |this, cx| {
            while let Ok(first) = rx.recv().await {
                let mut batch = vec![first];
                while let Ok(more) = rx.try_recv() {
                    batch.push(more);
                }
                let folded = this.update(cx, |this, cx| {
                    let lines_were = this.held.merge_lines.clone();
                    let lines = this.held.fold(batch);
                    if this.held.merge_lines != lines_were {
                        if let Some(read) = &this.held.merge_lines {
                            keep_merge_lines(read);
                        }
                    }
                    this.graphs_moved(cx);
                    this.job_maps_moved(cx);
                    if this.held.take_fleet_asks_due() {
                        this.read_fleet_asks(cx);
                    }
                    // A change that reached too far back, or a gap in the stream: read those again.
                    for id in this.held.stale_threads() {
                        this.read_thread(&id, true, cx);
                    }
                    let subagents = this.held.take_subagents_moved();
                    let for_you = this.held.take_for_you_moved();
                    let story = this.held.take_story_moved();
                    let librarian = this.held.take_librarian_moved();
                    let claimed = this.held.take_notes_claimed();
                    let asides = this.held.take_asides_moved();
                    let arrived = this.held.take_arrived(crate::pairing::macs(cx));
                    let shells = this.held.take_shells();
                    let browser = this.held.take_browser();
                    let removed = this.held.take_removed();
                    let (review_runs, review_runs_lost) = this.held.take_review_runs();
                    let (review_lists, review_lists_lost) = this.held.take_review_lists();
                    cx.notify();
                    this.tell_vitals(cx);
                    if !review_lists.is_empty() || review_lists_lost {
                        cx.emit(ReviewListsMoved { changed: review_lists, lost: review_lists_lost });
                    }
                    if !review_runs.is_empty() || review_runs_lost {
                        cx.emit(ReviewRunsMoved { runs: review_runs, lost: review_runs_lost });
                    }
                    if !removed.is_empty() {
                        cx.emit(Removed(removed));
                    }
                    if !arrived.is_empty() {
                        cx.emit(Arrived(arrived));
                    }
                    if !shells.is_empty() {
                        cx.emit(Shells(shells));
                    }
                    if !browser.requests.is_empty() || !browser.answered.is_empty() {
                        cx.emit(browser);
                    }
                    if !subagents.is_empty() {
                        cx.emit(SubagentsMoved(subagents));
                    }
                    if !for_you.is_empty() {
                        cx.emit(ForYouMoved(for_you));
                    }
                    if !story.is_empty() {
                        cx.emit(StoryMoved(story));
                    }
                    if !librarian.is_empty() {
                        cx.emit(LibrarianStepsMoved(librarian));
                    }
                    if !claimed.is_empty() {
                        cx.emit(NotesClaimed(claimed));
                    }
                    if !asides.is_empty() {
                        cx.emit(AsidesMoved(asides));
                    }
                    lines
                });
                match folded {
                    Ok(lines) => lines.iter().for_each(Note::emit),
                    Err(_) => return,
                }
            }
        });
        let mut held = Held::new();
        // The strip draws at once on open from the last line read, as Electron's does, while it is fresh.
        held.merge_lines = kept_merge_lines(chrono::Utc::now());
        FleetConnection {
            held,
            reading: BTreeSet::new(),
            earlier: BTreeSet::new(),
            failed: BTreeSet::new(),
            asleep_failed: BTreeSet::new(),
            needs_reading: BTreeMap::new(),
            needs_failed: BTreeMap::new(),
            following: None,
            changes_asked: BTreeSet::new(),
            fleet_ask_reads: 0,
            _drain: drain,
        }
    }
}

/// A connection with no link behind it, for a test that emits its events itself.
#[cfg(test)]
impl FleetConnection {
    pub fn idle(_: &mut Context<Self>) -> Self {
        FleetConnection {
            held: Held::new(),
            reading: BTreeSet::new(),
            earlier: BTreeSet::new(),
            failed: BTreeSet::new(),
            asleep_failed: BTreeSet::new(),
            needs_reading: BTreeMap::new(),
            needs_failed: BTreeMap::new(),
            following: None,
            changes_asked: BTreeSet::new(),
            fleet_ask_reads: 0,
            _drain: Task::ready(()),
        }
    }

    /// A Job's record, as a read of the list would hold it.
    pub fn hold_job(&mut self, record: SessionRecord) {
        self.held.jobs.push(record);
    }

    /// Fleet's calls, as a read of them would hold them.
    pub fn hold_calls(&mut self, calls: StandingCalls) {
        self.held.calls = Some(calls);
    }

    /// The preview offers, as a read of them would hold them.
    pub fn hold_offers(&mut self, offers: ipc::PreviewOffers) {
        self.held.offers = Some(offers);
    }

    /// The merge lines and repositories, as a read of them would hold them.
    pub fn hold_merge_lines(&mut self, lines: Vec<MergeLineView>, repositories: Vec<RepositorySummary>) {
        self.held.merge_lines = Some(lines);
        self.held.repositories = Some(repositories);
    }

    /// A Job's Needs you, as read for the key its record and the Jobs below it hold.
    pub fn hold_needs(&mut self, job: &str, view: NeedsYou, read_for: NeedsKey) {
        self.held.needs.insert(job.to_string(), HeldNeeds { view, read_for });
    }

    /// What Fleet asks him, as a read of To review would hold it.
    pub fn hold_fleet_asks(&mut self, asks: Vec<ipc::FleetAsk>) {
        self.held.fleet_asks = Some(asks);
    }

    /// Connected to a stand-in Fleet on `port`, as the link says it once the socket opens.
    pub fn connect_at(&mut self, port: u16, cx: &mut Context<Self>) {
        self.held.fold(vec![Signal::State(LinkState::Connecting { port, pid: 1 }), Signal::State(LinkState::Connected)]);
        cx.notify();
    }

    /// Events folded as the drain folds a batch, and each `graphs.changed` put in its Job's book.
    pub fn fold_events(&mut self, events: Vec<Event>, cx: &mut Context<Self>) {
        let batch = events.into_iter().enumerate().map(|(at, event)| Signal::Stream(StreamMessage::Event(ipc::Delivered { cursor: Cursor::at(at as u64 + 1), event }))).collect();
        self.held.fold(batch);
        self.graphs_moved(cx);
        self.job_maps_moved(cx);
        if self.held.take_fleet_asks_due() {
            self.read_fleet_asks(cx);
        }
        cx.notify();
        self.tell_vitals(cx);
    }

    /// Threads as a read of each would hold them: a view over a connection draws these, never the mock's.
    pub fn hold_threads(&mut self, threads: impl IntoIterator<Item = JobThread>) {
        for read in threads {
            self.held.thread_read(read);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_model::FieldValue;
    use ipc::{Missed, ModChecked, ModList, Preferences, Resync};

    fn event(cursor: u64) -> Signal {
        let wire = format!(
            r#"{{"message":"event","cursor":{cursor},"event":{{"kind":"repositories.changed","repositories":[]}}}}"#
        );
        Signal::Stream(crate::frames::decode(&wire).expect("an event"))
    }

    fn lists_event(cursor: u64, changed: ipc::ReviewListsChanged) -> Signal {
        Signal::Stream(StreamMessage::Event(ipc::Delivered { cursor: Cursor::at(cursor), event: Event::ReviewListsChanged(changed) }))
    }

    fn read_lists(fetched_at: &str) -> ipc::PullReviewLists {
        ipc::PullReviewLists {
            me: "nick".into(),
            fetched_at: fetched_at.into(),
            requested: Vec::new(),
            team: Vec::new(),
            assigned: Vec::new(),
            mine: Vec::new(),
            reviewing: Vec::new(),
            silent: Vec::new(),
            rate_limited: None,
            refreshing: false,
        }
    }

    #[test]
    fn review_lists_fold_to_the_last_for_each_project_and_a_gap_says_one_may_be_lost() {
        let mut held = Held::new();
        held.fold(vec![
            lists_event(1, ipc::ReviewListsChanged::read(None, read_lists("2026-11-18T10:00:00Z"))),
            lists_event(2, ipc::ReviewListsChanged::read(Some("harbor".into()), read_lists("2026-11-18T10:00:01Z"))),
            lists_event(3, ipc::ReviewListsChanged::read(None, read_lists("2026-11-18T10:00:02Z"))),
        ]);
        let (changed, lost) = held.take_review_lists();
        let said: Vec<(Option<&str>, &str)> = changed.iter().map(|one| (one.project.as_deref(), one.lists.as_ref().map_or("", |lists| lists.fetched_at.as_str()))).collect();
        assert_eq!(said, [(None, "2026-11-18T10:00:02Z"), (Some("harbor"), "2026-11-18T10:00:01Z")]);
        assert!(!lost);
        assert!(held.take_review_lists().0.is_empty(), "told once");
        held.fold(vec![Signal::Stream(StreamMessage::Missed(Missed { dropped: 2 }))]);
        assert!(held.take_review_lists().1, "a gap may have lost the event, which Fleet does not replay");
    }

    fn mods(wire: &str) -> ModList {
        ipc::decode("mods", wire.as_bytes()).expect("a mod list")
    }

    fn checked(wire: &str) -> ModChecked {
        ipc::decode("a mod check", wire.as_bytes()).expect("a mod check")
    }

    #[test]
    fn a_batch_of_events_is_one_note_and_moves_the_cursor() {
        let mut held = Held::new();
        let lines = held.fold(vec![event(1), event(2), event(3)]);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].get("events"), Some(&FieldValue::Int(3)));
        assert_eq!(lines[0].get("kinds"), Some(&FieldValue::Str("repositories.changed x3".into())));
        assert_eq!(held.cursor, Some(Cursor::at(3)));
    }

    #[test]
    fn to_review_is_read_again_once_for_a_change_a_gap_or_the_link_coming_up_and_is_dropped_with_the_link() {
        let mut held = Held::new();
        assert!(!held.take_fleet_asks_due());
        held.fold(vec![event(1)]);
        assert!(!held.take_fleet_asks_due(), "an event that is not about Fleet's asks asks nothing");
        let changed = |at| Signal::Stream(StreamMessage::Event(ipc::Delivered { cursor: Cursor::at(at), event: Event::FleetAsksChanged }));
        held.fold(vec![changed(2), changed(3)]);
        assert!(held.take_fleet_asks_due(), "a change reads To review again");
        assert!(!held.take_fleet_asks_due(), "once, however many came");
        held.fold(vec![Signal::State(LinkState::Connecting { port: 1, pid: 1 }), Signal::State(LinkState::Connected)]);
        held.fleet_asks = Some(Vec::new());
        assert!(held.take_fleet_asks_due(), "a link that comes up reads it");
        held.all_stale();
        assert!(held.take_fleet_asks_due(), "a gap may have lost a change");
        held.fold(vec![Signal::State(LinkState::NotRunning("gone".into()))]);
        assert_eq!(held.fleet_asks, None, "a row Fleet cannot vouch for is not drawn");
    }

    #[test]
    fn a_state_that_did_not_change_says_nothing() {
        let mut held = Held::new();
        assert_eq!(held.fold(vec![Signal::State(LinkState::Connected)]).len(), 1);
        assert!(held.fold(vec![Signal::State(LinkState::Connected)]).is_empty());
    }

    #[test]
    fn resync_and_missed_are_counted_in_the_batch_note() {
        let mut held = Held::new();
        let resync = Signal::Stream(StreamMessage::Resync(Resync {
            protocol_id: ipc::ProtocolId::current(),
            cursor: Cursor::at(9),
        }));
        let lost = Signal::Stream(StreamMessage::Missed(Missed { dropped: 4 }));
        let lines = held.fold(vec![lost, resync]);
        assert_eq!(lines[0].get("resyncs"), Some(&FieldValue::Int(1)));
        assert_eq!(lines[0].get("missed"), Some(&FieldValue::Int(4)));
        assert_eq!(lines[0].get("cursor"), Some(&FieldValue::Int(9)));
    }

    #[test]
    fn jobs_on_connect_replace_what_was_held() {
        let mut held = Held::new();
        let lines = held.fold(vec![Signal::Jobs(Vec::new())]);
        assert_eq!(lines[0].msg(), "jobs read on connect");
        assert_eq!(lines[0].get("jobs"), Some(&FieldValue::Int(0)));
    }

    #[test]
    fn session_removed_drops_the_row_and_what_was_read_for_it_and_says_so_once() {
        let mut held = Held::new();
        let mut jobs = crate::mock::jobs("jobs-many").expect("the fixture decodes");
        let (gone, kept) = (jobs[0].id.as_str().to_string(), jobs[1].id.as_str().to_string());
        held.fold(vec![Signal::Jobs(std::mem::take(&mut jobs))]);
        held.watches.insert(gone.clone(), Vec::new());
        let wire = format!(r#"{{"message":"event","cursor":1,"event":{{"kind":"session.removed","session_id":"{gone}"}}}}"#);
        held.fold(vec![Signal::Stream(crate::frames::decode(&wire).expect("an event"))]);
        assert!(held.jobs.iter().all(|job| job.id.as_str() != gone));
        assert!(held.jobs.iter().any(|job| job.id.as_str() == kept), "the other rows stay");
        assert!(!held.watches.contains_key(&gone));
        assert_eq!(held.take_removed(), vec![gone]);
        assert!(held.take_removed().is_empty(), "told once");
    }

    #[test]
    fn this_macs_ended_row_of_a_job_that_moved_away_never_stands_over_the_other_macs() {
        let mut held = Held::new();
        let mut there = crate::mock::jobs("jobs-many").expect("the fixture decodes").remove(0);
        there.state = ipc::SessionState::Live;
        there.mac = Some("mac-air".into());
        held.fold(vec![Signal::Jobs(vec![there.clone()])]);
        let changed = |record: SessionRecord| Signal::Stream(StreamMessage::Event(ipc::Delivered { cursor: Cursor::at(1), event: Event::SessionChanged(record) }));

        let mut left = there.clone();
        left.mac = None;
        left.state = ipc::SessionState::Ended;
        left.end_reason = Some(crate::move_to_mac::ENDED_AS.into());
        held.fold(vec![changed(left)]);
        assert_eq!(held.jobs, vec![there.clone()], "the row here stood over the other Mac's");

        let mut ended = there.clone();
        ended.state = ipc::SessionState::Ended;
        ended.end_reason = Some("closed".into());
        held.fold(vec![changed(ended.clone())]);
        assert_eq!(held.jobs, vec![ended], "ended there, it ends here");
    }

    #[test]
    fn the_theme_word_is_held_once_read() {
        let mut held = Held::new();
        assert_eq!(held.theme, None);
        held.fold(vec![Signal::Preferences(Preferences { theme: "light".into(), ..Preferences::default() })]);
        assert_eq!(held.theme.as_deref(), Some("light"));
    }

    #[test]
    fn a_checked_sheet_is_offered_only_for_the_mod_version_it_was_checked_against() {
        let mut held = Held::new();
        let listed = r#"{"mods":[{"name":"dusk","kind":"theme","enabled":true,"valid":true,"changed_at":"2026-11-08T10:00:00.000Z"}]}"#;
        held.fold(vec![
            Signal::Mods(mods(listed)),
            Signal::ModChecked {
                checked: checked(r#"{"name":"dusk","valid":true,"problems":[],"css":"[data-theme=\"dusk\"] { --accent: #C1B4EC; }"}"#),
                changed_at: Some(Instant::carried("2026-11-08T10:00:00.000Z")),
            },
        ]);
        assert!(held.theme_sheets().contains_key("dusk"));

        // The mod is edited: the list moves on and the old sheet is not offered.
        let edited = r#"{"mods":[{"name":"dusk","kind":"theme","enabled":true,"valid":true,"changed_at":"2026-11-08T11:00:00.000Z"}]}"#;
        held.fold(vec![Signal::Mods(mods(edited))]);
        assert!(held.theme_sheets().is_empty());
    }

    #[test]
    fn a_mod_switched_off_or_gone_offers_no_sheet() {
        let mut held = Held::new();
        let on = r#"{"mods":[{"name":"dusk","kind":"theme","enabled":true,"valid":true}]}"#;
        let check = Signal::ModChecked {
            checked: checked(r#"{"name":"dusk","valid":true,"problems":[],"css":"x"}"#),
            changed_at: None,
        };
        held.fold(vec![Signal::Mods(mods(on)), check]);
        assert!(held.theme_sheets().contains_key("dusk"));
        held.fold(vec![Signal::Mods(mods(r#"{"mods":[{"name":"dusk","kind":"theme","enabled":false,"valid":true}]}"#))]);
        assert!(held.theme_sheets().is_empty());
        held.fold(vec![Signal::Mods(mods(r#"{"mods":[]}"#))]);
        assert!(held.sheets.is_empty());
    }

    #[test]
    fn a_mod_that_fails_its_check_loses_its_sheet_and_says_why() {
        let mut held = Held::new();
        held.fold(vec![
            Signal::Mods(mods(r#"{"mods":[{"name":"dusk","kind":"theme","enabled":true,"valid":true}]}"#)),
            Signal::ModChecked { checked: checked(r#"{"name":"dusk","valid":true,"problems":[],"css":"x"}"#), changed_at: None },
        ]);
        let lines = held.fold(vec![Signal::ModChecked {
            checked: checked(r#"{"name":"dusk","valid":false,"problems":["a theme rule outside its block"]}"#),
            changed_at: None,
        }]);
        assert!(held.theme_sheets().is_empty());
        assert_eq!(lines[0].get("mod"), Some(&FieldValue::Str("dusk".into())));
    }

    #[test]
    fn the_skip_body_reads_back_as_the_wire_type() {
        let body = skip_body("r-7f3a").expect("a body");
        let read = ipc::decode::<ipc::SkipPreviewRefresh>("SkipPreviewRefresh", body.as_bytes()).expect("the wire type");
        assert_eq!(read, ipc::SkipPreviewRefresh { id: "r-7f3a".into() });
    }

    #[test]
    fn the_offers_are_held_whole_from_the_read_and_from_the_event() {
        let offers = |id: &str| ipc::decode::<ipc::PreviewOffers>("offers", format!(r#"{{"offers":[],"refresh":{{"id":"{id}","branches":[]}}}}"#).as_bytes()).expect("offers");
        let mut held = Held::new();
        held.fold(vec![Signal::Offers(offers("a"))]);
        assert_eq!(held.offers, Some(offers("a")));
        let wire = r#"{"message":"event","cursor":2,"event":{"kind":"preview_offers.changed","offers":[]}}"#;
        let event = crate::frames::decode(wire).expect("an event");
        held.fold(vec![Signal::Stream(event)]);
        assert_eq!(held.offers.as_ref().and_then(|held| held.refresh.as_ref()), None);
    }

    #[test]
    fn a_batch_of_kit_changed_moves_kits_count_once_for_each_and_a_gap_moves_it_too() {
        let mut held = Held::new();
        let event = |cursor: u64| crate::frames::decode(&format!(r#"{{"message":"event","cursor":{cursor},"event":{{"kind":"kit.changed"}}}}"#)).expect("an event");
        held.fold(vec![Signal::Stream(event(1)), Signal::Stream(event(2))]);
        assert_eq!(held.kit_moved, 2);
        held.all_stale();
        assert_eq!(held.kit_moved, 3, "a gap may have lost one, so Kit reads its link again");
    }

    #[test]
    fn the_build_notes_are_held_whole_from_the_read_and_from_the_event() {
        let notes = |commit: &str| ipc::decode::<ipc::BuildNotes>("BuildNotes", format!(r#"{{"commit":"{commit}","notes":[]}}"#).as_bytes()).expect("notes");
        let mut held = Held::new();
        assert_eq!(held.build_notes, None, "nothing is held before Fleet answers");
        held.fold(vec![Signal::BuildNotes(notes("a"))]);
        assert_eq!(held.build_notes, Some(notes("a")));
        let wire = r#"{"message":"event","cursor":2,"event":{"kind":"build_notes.changed","commit":"b","notes":[]}}"#;
        let event = crate::frames::decode(wire).expect("an event");
        held.fold(vec![Signal::Stream(event)]);
        assert_eq!(held.build_notes, Some(notes("b")), "the event replaces the notes whole");
    }

    #[test]
    fn the_sends_waiting_are_held_whole_from_the_read_and_from_the_event() {
        let list = |id: &str| {
            let raw = format!(r#"{{"queued":[{{"id":"{id}","mac":"air","act":{{"kind":"stop","body":{{"session_id":"mock-01"}}}},"since":1}}]}}"#);
            ipc::decode::<ipc::QueuedList>("QueuedList", raw.as_bytes()).expect("the list")
        };
        let mut held = Held::new();
        assert_eq!(held.queued, None, "nothing is held before Fleet answers");
        held.fold(vec![Signal::Queued(list("a"))]);
        assert_eq!(held.queued, Some(list("a")));
        let wire = r#"{"message":"event","cursor":2,"event":{"kind":"queued.changed","queued":[]}}"#;
        let event = crate::frames::decode(wire).expect("an event");
        held.fold(vec![Signal::Stream(event)]);
        assert_eq!(held.queued, Some(ipc::QueuedList::default()), "the event replaces the list whole");
    }

    #[test]
    fn the_build_report_is_held_through_a_drop_and_a_failed_read_leaves_it() {
        let mut held = Held::new();
        let report = ipc::decode::<FleetBuildReport>("build", br#"{"on":"main"}"#).expect("a report");
        held.fold(vec![Signal::Build(report.clone())]);
        let lines = held.fold(vec![Signal::State(LinkState::Unreachable("gone".into())), Signal::BuildFailed("Fleet answered 500".into())]);
        assert_eq!(held.build, Some(report));
        assert_eq!(lines.iter().filter(|line| line.msg() == "the build could not be read").count(), 1);
    }

    fn calls(opened: &[bool]) -> ipc::StandingCalls {
        let rows: Vec<String> = opened
            .iter()
            .enumerate()
            .map(|(at, opened)| {
                format!(
                    r#"{{"key":"session:s{at}:item","owner":"session:s{at}","kind":"job","session_id":"s{at}","title":"T","text":"x","since":"2026-11-09T10:0{at}:00.000Z","tone":"waiting","opened":{opened}}}"#
                )
            })
            .collect();
        ipc::decode("calls", format!(r#"{{"calls":[{}]}}"#, rows.join(",")).as_bytes()).expect("calls")
    }

    fn changed(wire_calls: &str, arrived: &str) -> Signal {
        let wire = format!(
            r#"{{"message":"event","cursor":1,"event":{{"kind":"calls.changed","calls":{wire_calls},"arrived":{arrived}}}}}"#
        );
        Signal::Stream(crate::frames::decode(&wire).expect("an event"))
    }

    #[test]
    fn the_dock_count_waits_for_fleet_and_then_counts_the_unopened_once_for_each_owner() {
        let mut held = Held::new();
        assert_eq!(held.dock_count(&[]), None, "nothing is badged before Fleet has answered");
        held.fold(vec![Signal::Calls(ipc::StandingCalls::default())]);
        assert_eq!(held.dock_count(&[]), Some(0), "an empty answer is a count of none");
        held.fold(vec![Signal::Calls(calls(&[false, true, false]))]);
        assert_eq!(held.dock_count(&[]), Some(2));
    }

    fn snoozed_job(id: &str) -> SessionRecord {
        let mut job = crate::mock::jobs("jobs-many").expect("the fixture decodes").remove(0);
        job.id = ipc::SessionId::carried(id);
        job.snoozed_until = Some(Instant::carried("2026-11-13T16:30:00.000Z"));
        job
    }

    #[test]
    fn a_snoozed_jobs_calls_are_not_counted_on_the_dock_and_the_rest_still_are() {
        let mut held = Held::new();
        held.fold(vec![Signal::Calls(calls(&[false, false, false])), Signal::Jobs(vec![snoozed_job("s1")])]);
        assert!(held.snoozed("s1") && !held.snoozed("s0"));
        assert_eq!(held.dock_count(&[]), Some(2), "s1 stays out of the count");
        held.jobs[0].snoozed_until = None;
        assert_eq!(held.dock_count(&[]), Some(3), "woken, it is counted again");
    }

    #[test]
    fn a_snoozed_jobs_news_is_not_handed_over() {
        let mut held = Held::new();
        let arrival = |job: &str| format!(r#"{{"session_id":"{job}","title":"Fix it","text":"Pick a slot","tone":"blocked","kind":"needs"}}"#);
        held.fold(vec![Signal::Jobs(vec![snoozed_job("s1")]), changed("[]", &format!("[{},{}]", arrival("s1"), arrival("s2")))]);
        let news = held.take_arrived(&[]);
        assert_eq!(news.iter().map(|one| one.session_id.as_str()).collect::<Vec<_>>(), ["s2"]);
    }

    fn job_on(id: &str, mac: &str) -> SessionRecord {
        let mut job = crate::mock::jobs("jobs-many").expect("the fixture decodes").remove(0);
        job.id = ipc::SessionId::carried(id);
        job.mac = Some(mac.to_string());
        job
    }

    fn air(link: ipc::MacLink) -> Vec<ipc::Mac> {
        vec![ipc::Mac { id: "air".into(), name: "Air".into(), link: Some(link), ..Default::default() }]
    }

    #[test]
    fn a_job_on_a_mac_asleep_is_not_counted_on_the_dock_and_the_rest_still_are() {
        let mut held = Held::new();
        held.fold(vec![Signal::Calls(calls(&[false, false, false])), Signal::Jobs(vec![job_on("s1", "air")])]);
        let asleep = air(ipc::MacLink::Asleep { since: 5 });
        assert!(held.unreachable("s1", &asleep) && !held.unreachable("s0", &asleep));
        assert_eq!(held.dock_count(&asleep), Some(2), "s1 stays out of the count");
        assert_eq!(held.dock_count(&air(ipc::MacLink::Linked)), Some(3), "a Mac that is linked is counted as before");
        for frozen in [ipc::MacLink::OlderBuild, ipc::MacLink::NewerBuild] {
            assert_eq!(held.dock_count(&air(frozen)), Some(2), "a Mac frozen on another build is left out the same way");
        }
    }

    #[test]
    fn a_job_on_a_mac_asleeps_news_is_not_handed_over() {
        let arrival = |job: &str| format!(r#"{{"session_id":"{job}","title":"Fix it","text":"Pick a slot","tone":"blocked","kind":"needs"}}"#);
        let fold = |held: &mut Held| held.fold(vec![Signal::Jobs(vec![job_on("s1", "air")]), changed("[]", &format!("[{},{}]", arrival("s1"), arrival("s2")))]);
        let mut held = Held::new();
        fold(&mut held);
        let news = held.take_arrived(&air(ipc::MacLink::Asleep { since: 5 }));
        assert_eq!(news.iter().map(|one| one.session_id.as_str()).collect::<Vec<_>>(), ["s2"]);
        let mut held = Held::new();
        fold(&mut held);
        assert_eq!(held.take_arrived(&air(ipc::MacLink::Linked)).len(), 2, "linked, both are told");
        let mut held = Held::new();
        fold(&mut held);
        let news = held.take_arrived(&air(ipc::MacLink::OlderBuild));
        assert_eq!(news.iter().map(|one| one.session_id.as_str()).collect::<Vec<_>>(), ["s2"], "so is one on an older build");
    }

    #[test]
    fn a_subagent_whose_thread_moved_is_handed_over_once_in_the_order_it_came() {
        let moved = |job: &str, subagent: &str| {
            let wire = format!(r#"{{"message":"event","cursor":1,"event":{{"kind":"session.subagent","session_id":"{job}","subagent_id":"{subagent}"}}}}"#);
            Signal::Stream(crate::frames::decode(&wire).expect("an event"))
        };
        let mut held = Held::new();
        held.fold(vec![moved("s0", "a1"), moved("s1", "a2")]);
        let told: Vec<(String, String)> = held.take_subagents_moved().into_iter().map(|one| (one.session_id.as_str().to_string(), one.subagent_id)).collect();
        assert_eq!(told, [("s0".to_string(), "a1".to_string()), ("s1".to_string(), "a2".to_string())]);
        assert!(held.take_subagents_moved().is_empty(), "news is told once");
    }

    #[test]
    fn a_job_whose_for_you_moved_is_handed_over_once_in_the_order_it_came() {
        let moved = |job: &str| {
            let wire = format!(r#"{{"message":"event","cursor":1,"event":{{"kind":"session.for_you","session_id":"{job}"}}}}"#);
            Signal::Stream(crate::frames::decode(&wire).expect("an event"))
        };
        let mut held = Held::new();
        held.fold(vec![moved("s0"), moved("s1")]);
        let told: Vec<String> = held.take_for_you_moved().into_iter().map(|one| one.session_id.as_str().to_string()).collect();
        assert_eq!(told, ["s0", "s1"]);
        assert!(held.take_for_you_moved().is_empty(), "news is told once");
    }

    #[test]
    fn a_job_whose_story_moved_is_handed_over_once_as_fleet_sends_it() {
        let moved = |job: &str| {
            let wire = format!(r#"{{"message":"event","cursor":1,"event":{{"kind":"session.story","session_id":"{job}"}}}}"#);
            Signal::Stream(crate::frames::decode(&wire).expect("an event"))
        };
        let mut held = Held::new();
        held.fold(vec![moved("df1ea0bd-adbe-4e29-aa04-50716fbeeeae"), moved("s1")]);
        let told: Vec<String> = held.take_story_moved().into_iter().map(|one| one.session_id.as_str().to_string()).collect();
        assert_eq!(told, ["df1ea0bd-adbe-4e29-aa04-50716fbeeeae", "s1"]);
        assert!(held.take_story_moved().is_empty(), "news is told once");
    }

    #[test]
    fn an_aside_that_moved_is_handed_over_whole_once_in_the_order_it_came() {
        let moved = |id: &str, state: &str, answer: &str| {
            let wire = format!(
                r#"{{"message":"event","cursor":1,"event":{{"kind":"session.aside","aside_id":"{id}","session_id":"s0","question":"why","answer":"{answer}","state":"{state}","asked_at":"2026-11-16T10:00:00Z","reads":["Read a.rs"]}}}}"#
            );
            Signal::Stream(crate::frames::decode(&wire).expect("an event"))
        };
        let mut held = Held::new();
        held.fold(vec![moved("a1", "asking", "The"), moved("a1", "answered", "The whole answer")]);
        let told: Vec<(String, String)> = held.take_asides_moved().into_iter().map(|one| (one.aside_id, one.answer)).collect();
        assert_eq!(told, [("a1".to_string(), "The".to_string()), ("a1".to_string(), "The whole answer".to_string())]);
        assert!(held.take_asides_moved().is_empty(), "news is told once");
    }

    #[test]
    fn calls_changed_replaces_the_calls_and_hands_over_its_news_once() {
        let mut held = Held::new();
        let arrival = r#"{"session_id":"s0","title":"Fix it","text":"Pick a slot","tone":"blocked","kind":"needs"}"#;
        held.fold(vec![changed("[]", &format!("[{arrival}]"))]);
        assert_eq!(held.dock_count(&[]), Some(0));
        let news = held.take_arrived(&[]);
        assert_eq!(news.len(), 1);
        assert_eq!(news[0].title, "Fix it");
        assert!(held.take_arrived(&[]).is_empty(), "news is told once");
        held.fold(vec![changed("[]", "[]")]);
        assert!(held.take_arrived(&[]).is_empty());
    }

    #[test]
    fn a_jobs_shells_news_is_handed_over_once_in_the_order_it_came() {
        let shell = |kind: &str, terminal: &str| {
            let wire = format!(
                r#"{{"message":"event","cursor":1,"event":{{"kind":"{kind}","session_id":"s0","terminal":"{terminal}","run_id":"r-{terminal}"}}}}"#
            );
            Signal::Stream(crate::frames::decode(&wire).expect("an event"))
        };
        let mut held = Held::new();
        held.fold(vec![shell("terminal.opened", "t2"), shell("terminal.shown", "t2"), shell("terminal.exited", "t1")]);
        let news = held.take_shells();
        let told: Vec<(&str, &str)> = news
            .iter()
            .map(|one| match one {
                ShellNews::Opened(at) => ("opened", at.terminal.as_str()),
                ShellNews::Shown(at) => ("shown", at.terminal.as_str()),
                ShellNews::Exited(at) => ("exited", at.terminal.as_str()),
            })
            .collect();
        assert_eq!(told, [("opened", "t2"), ("shown", "t2"), ("exited", "t1")]);
        assert_eq!(news[0].clone(), ShellNews::Opened(ipc::JobTerminal { session_id: ipc::SessionId::carried("s0"), terminal: "t2".into(), run_id: "r-t2".into() }));
        assert!(held.take_shells().is_empty(), "news is told once");
    }

    #[test]
    fn an_agents_browser_acts_and_the_owners_answers_to_a_pages_asks_are_handed_over_once_in_the_order_they_came() {
        let event = |body: &str| Signal::Stream(crate::frames::decode(&format!(r#"{{"message":"event","cursor":1,"event":{body}}}"#)).expect("an event"));
        let mut held = Held::new();
        held.fold(vec![
            event(r#"{"kind":"browser.request","session_id":"s0","request_id":"browser-1","act":{"kind":"snapshot"}}"#),
            event(r#"{"kind":"browser.ask_answered","session_id":"s0","ask_id":"tab-7","choice":null}"#),
            event(r#"{"kind":"browser.request","session_id":"s1","request_id":"browser-2","act":{"kind":"open","url":"https://example.com/"}}"#),
        ]);
        let news = held.take_browser();
        let asked: Vec<(&str, &str)> = news.requests.iter().map(|one| (one.session_id.as_str(), one.request_id.as_str())).collect();
        assert_eq!(asked, [("s0", "browser-1"), ("s1", "browser-2")]);
        assert_eq!(news.requests[1].act, ipc::BrowserAct::Open { url: "https://example.com/".into() });
        assert_eq!(news.answered.len(), 1);
        assert_eq!(news.answered[0].choice, None, "null is a dismissal");
        let again = held.take_browser();
        assert!(again.requests.is_empty() && again.answered.is_empty(), "news is told once");
    }

    #[test]
    fn the_repositories_are_read_on_connect_and_replaced_when_fleet_says_they_changed() {
        let mut held = Held::new();
        assert_eq!(held.repositories, None, "nothing is listed before Fleet has answered");
        let list: ipc::RepositoryList =
            ipc::decode("repositories", br#"{"repositories":[{"root":"/r/one","records_root":"/x/one"}]}"#).expect("a list");
        held.fold(vec![Signal::Repositories(list)]);
        assert_eq!(held.repositories.as_ref().map(|all| all[0].root.as_str()), Some("/r/one"));
        let wire = r#"{"message":"event","cursor":2,"event":{"kind":"repositories.changed","repositories":[]}}"#;
        held.fold(vec![Signal::Stream(crate::frames::decode(wire).expect("an event"))]);
        assert_eq!(held.repositories, Some(Vec::new()));
    }

    #[test]
    fn the_projects_are_read_on_connect_and_replaced_whole_when_fleet_says_they_changed() {
        let mut held = Held::new();
        assert_eq!(held.projects, None, "nothing is listed before Fleet has answered");
        let one = r#"{"id":"p1","name":"Storefront","rows":[],"members":[],"place":{"place":"this_mac"}}"#;
        let read: ipc::Projects = ipc::decode("projects", format!(r#"{{"projects":[{one}],"loose":[],"left_out":[]}}"#).as_bytes()).expect("projects");
        held.fold(vec![Signal::Projects(read)]);
        assert_eq!(held.projects.as_ref().map(|all| all.projects[0].name.as_str()), Some("Storefront"));
        let wire = r#"{"message":"event","cursor":2,"event":{"kind":"projects.changed","projects":[],"loose":[],"left_out":[]}}"#;
        held.fold(vec![Signal::Stream(crate::frames::decode(wire).expect("an event"))]);
        assert_eq!(held.projects.as_ref().map(|all| all.projects.len()), Some(0));
    }

    #[test]
    fn a_read_of_calls_carries_no_news() {
        let mut held = Held::new();
        held.fold(vec![Signal::Calls(calls(&[false]))]);
        assert!(held.take_arrived(&[]).is_empty());
    }

    #[test]
    fn notifications_are_on_until_the_settings_say_false() {
        let list = |value: &str| -> SettingsList {
            let wire = format!(
                r#"{{"path":"/x","refused":null,"settings":[{{"key":"features.notifications","group":"Features","section":"s","title":"t","description":"d","tip":null,"kind":{{"kind":"boolean"}},"default":true,"value":{value},"saved":null,"applies":"live","pending_restart":false,"overridden_by_env":null}}]}}"#
            );
            ipc::decode("settings", wire.as_bytes()).expect("settings")
        };
        let mut held = Held::new();
        assert!(held.notifications, "on before Fleet has answered, as Electron reads it");
        held.fold(vec![Signal::Settings(list("false"))]);
        assert!(!held.notifications);
        held.fold(vec![Signal::Settings(list("true"))]);
        assert!(held.notifications);
    }

    #[test]
    fn a_command_has_a_port_only_while_fleet_is_connected() {
        let mut held = Held::new();
        assert_eq!(held.port(), None);
        held.fold(vec![Signal::State(LinkState::Connecting { port: 4100, pid: 7 })]);
        assert_eq!(held.port(), None, "connecting is not connected");
        held.fold(vec![Signal::State(LinkState::Connected)]);
        assert_eq!(held.port(), Some(4100));
        held.fold(vec![Signal::State(LinkState::Starting)]);
        assert_eq!(held.port(), None);
    }

    fn thread(items: &[&str]) -> JobThread {
        let rows: Vec<String> = items
            .iter()
            .map(|id| format!(r#"{{"kind":"row","row":{{"kind":"message","id":"{id}","at":"2026-11-09T10:00:00Z","from":{{"kind":"you"}},"text":"{id}"}}}}"#))
            .collect();
        let wire = format!(
            r#"{{"session_id":"job-1","head":{{"trail":{{"started":"2026-11-09T09:00:00Z"}}}},"items":[{}]}}"#,
            rows.join(",")
        );
        ipc::decode("JobThread", wire.as_bytes()).expect("a thread")
    }

    fn tail(from: Option<&str>, items: &[&str]) -> Signal {
        let from = from.map_or(String::new(), |from| format!(r#""from":"{from}","#));
        let rows: Vec<String> = items
            .iter()
            .map(|id| format!(r#"{{"kind":"row","row":{{"kind":"message","id":"{id}","at":"2026-11-09T10:00:00Z","from":{{"kind":"agent"}},"text":"{id}"}}}}"#))
            .collect();
        let wire = format!(
            r#"{{"message":"event","cursor":5,"event":{{"kind":"job_thread.tail","session_id":"job-1",{from}"head":{{"trail":{{"started":"2026-11-09T09:00:00Z"}}}},"items":[{}]}}}}"#,
            rows.join(",")
        );
        Signal::Stream(crate::frames::decode(&wire).expect("a tail"))
    }

    fn ids(held: &Held) -> Vec<String> {
        held.threads["job-1"].items.iter().map(|item| item.id().to_string()).collect()
    }

    #[test]
    fn a_tail_without_from_appends_and_one_with_from_replaces_to_the_end() {
        let mut held = Held::new();
        held.thread_read(thread(&["a", "b", "c"]));
        held.fold(vec![tail(None, &["d"])]);
        assert_eq!(ids(&held), ["a", "b", "c", "d"]);
        held.fold(vec![tail(Some("c"), &["c2", "d2", "e"])]);
        assert_eq!(ids(&held), ["a", "b", "c2", "d2", "e"]);
        assert_eq!(held.threads["job-1"].version, 3, "a read and two tails");
    }

    #[test]
    fn a_tail_from_an_item_not_held_replaces_everything() {
        let mut held = Held::new();
        held.thread_read(thread(&["a", "b"]));
        held.fold(vec![tail(Some("zzz"), &["x", "y"])]);
        assert_eq!(ids(&held), ["x", "y"]);
    }

    #[test]
    fn a_tail_for_a_thread_nobody_read_is_dropped() {
        let mut held = Held::new();
        held.fold(vec![tail(None, &["d"])]);
        assert!(held.threads.is_empty());
    }

    /// armada-nb3l: a change further back than the window held, such as a subagent's row settled, left
    /// the window's own copy of a later row as it was.
    #[test]
    fn a_change_from_before_the_items_held_marks_the_thread_to_be_read_again() {
        let mut held = Held::new();
        held.thread_read(thread(&["c", "d"]));
        let wire = r#"{"message":"event","cursor":6,"event":{"kind":"job_thread.changed","session_id":"job-1","from":"a"}}"#;
        held.fold(vec![Signal::Stream(crate::frames::decode(wire).expect("a change"))]);
        assert_eq!(held.stale_threads().into_iter().collect::<Vec<_>>(), ["job-1"]);
    }

    #[test]
    fn a_gap_in_the_stream_marks_every_held_thread_to_be_read_again() {
        let mut held = Held::new();
        held.thread_read(thread(&["a"]));
        assert!(held.stale_threads().is_empty());
        held.fold(vec![Signal::Stream(StreamMessage::Missed(ipc::Missed { dropped: 2 }))]);
        assert_eq!(held.stale_threads().into_iter().collect::<Vec<_>>(), ["job-1"]);
        held.began_thread_read("job-1");
        held.thread_read(thread(&["a", "b"]));
        assert!(held.stale_threads().is_empty(), "a whole read clears it");
    }

    /// armada-nytl: a change that landed while the thread was being read cleared its mark and asked for no
    /// second read, so the thread stayed as it was before that change.
    #[test]
    fn a_change_that_lands_during_a_read_is_still_marked_when_the_read_ends() {
        let mut held = Held::new();
        held.thread_read(thread(&["c", "d"]));
        let wire = r#"{"message":"event","cursor":6,"event":{"kind":"job_thread.changed","session_id":"job-1","from":"a"}}"#;
        held.fold(vec![Signal::Stream(crate::frames::decode(wire).expect("a change"))]);
        held.began_thread_read("job-1");
        assert!(held.stale_threads().is_empty(), "the read that began has the change it was asked for");
        let again = r#"{"message":"event","cursor":7,"event":{"kind":"job_thread.changed","session_id":"job-1","from":"a"}}"#;
        held.fold(vec![Signal::Stream(crate::frames::decode(again).expect("a change"))]);
        held.thread_read(thread(&["a", "b", "c", "d"]));
        assert_eq!(held.stale_threads().into_iter().collect::<Vec<_>>(), ["job-1"], "the read that ended began before it");
        held.began_thread_read("job-1");
        held.thread_read(thread(&["a", "b", "c", "d", "e"]));
        assert!(held.stale_threads().is_empty(), "a read that began after it has it");
    }

    #[test]
    fn a_job_map_event_names_the_job_whose_map_is_read_again_and_a_gap_lets_every_map_be_asked_for_again() {
        let mut held = Held::new();
        let moved = |job: &str| Signal::Stream(StreamMessage::Event(ipc::Delivered { cursor: Cursor::at(1), event: Event::JobMapChanged(ipc::JobMapChanged { session_id: ipc::SessionId::carried(job) }) }));
        held.fold(vec![moved("job-1"), moved("job-2"), moved("job-1")]);
        assert_eq!(held.take_job_maps_moved(), ["job-1", "job-2", "job-1"], "the ids are kept, never a patch of the map");
        assert!(held.take_job_maps_moved().is_empty(), "taken once");
        held.job_maps_asked.insert("job-1".to_string());
        held.fold(vec![Signal::Stream(StreamMessage::Missed(ipc::Missed { dropped: 2 }))]);
        assert!(held.job_maps_asked.is_empty(), "after a gap each map is asked for when a view next shows it");
    }
}
