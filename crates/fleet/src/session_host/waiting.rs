//! What a session waits on the person for: the agent's own list, kept whole, with
//! what Fleet already knows merged in on every read, and the one route that
//! settles an item. `docs/concepts/session.md`.
//!
//! **Derived items are never kept.** An open card, a permission or a walk window
//! is read off the session as it stands, so it cannot go stale.
//!
//! **Every walk window he has not approved since it was last shown waits.** It stops once he
//! approves it or any take of it, once a newer window shows one of its pages (on any port, since a
//! dev server started again takes another), or once its page cannot load (`window_failed` spends
//! it, and showing it again brings it back). A newer window of another page, a message, a note or
//! closing the window settles nothing: that is his call. A page changed after it was shown waits
//! again only once it is shown again.
//!
//! **So does every sketch he has not answered**, `sketch:<title>`, until he approves it, sends it back
//! or dismisses it; drawing it again lifts a dismissal. `sketching::sketch_items` reads it.
//!
//! **So does the newest revision of every page a Job wrote under `.armada/documents/`**,
//! `document:<path>`; a new revision asks again and lifts a dismissal. `document_answers` reads it.
//!
//! **Every end a step waits on him for has its item**, named in `rail_ends::End::waits_on`, where an
//! end with no wait does not build. A step that ends on his reply waits at every turn end, a reply that
//! only reports included: `rail_drawn` adds [`step_reply_item`] where nothing else waits.
//!
//! **An agent item that asks him to walk is refused, and one kept is dropped.** The window is the
//! one record of a walk, so the agent's item is a call with nothing behind it before `show_window`
//! and a second one after, which outlives his Approve. `walk_asks.rs` refuses an item with a `walk` act.
//!
//! **So is one that repeats a question that lapsed**, nobody answered it in time or it was kept for a walk:
//! it is already in his Needs you from the `AskUserQuestion` call and his answer comes as a message.
//! `lapsed_asks.rs` reads it, and a read leaves off one kept before the rule.
//!
//! **A question asked in the walk window waits until answered**, read off its row as `window_ask:<row>`.
//!
//! **A dismissed id never comes back**, save a walk the job shows again, which `show_window` lifts.
//! `dismiss_waiting` keeps the id; a derived item with it is
//! left off every read and an agent item with it is dropped from the kept list. **Removing an agent
//! item tells the agent** (`Owner removed "<item>"`, and his reason after it). **So does putting away a
//! walk or a pull request it asked about** (`Owner dismissed "<item>"`), so it does not show or ask
//! again for want of knowing. Any other derived item is only dropped.
//!
//! **A reply is a wait only where it asks.** The turn ending on a message that only reports makes the
//! Session read as `replied` (an unread mark under Idle) and raises no item. One whose close asks him
//! something raises `replied:<turn ended at>`, unless the agent already asked through a tool, a question
//! card put to him in the same turn included; dismissing
//! it tells the agent nothing. A done raises an item too, and stays.

use std::sync::Arc;

use api::Refusal;
use ipc::{
    AllDone, AnswerSessionAsk, AnswerWaiting, AnswerWaitingParts, ConfirmWaiting, DismissWaiting, DoneWaiting, ReopenWaiting, CallAnswer, CallInFlight, Instant,
    QuestionAnswer, SendSessionMessage, SessionRecord, SessionRow, SessionVoice, SetWaitingFor,
    DraftHow, WaitingAct, WaitingActKind, WaitingItem, WaitingOption, WaitingSource, WireError,
};
use store::{KeptApproval, KeptClosed, KeptSession, KeptWaiting, Store};

use crate::daemon::Fleet;
use crate::feature_library::deciding::{Decided, ASKED_FOR_CHANGES};
use crate::session_host::approval_items::artifact_asks_refusal;
use crate::session_host::asking_in_window::WINDOW_ASK_PREFIX;
use crate::session_host::drafting::{self, DRAFT_PREFIX, FIXED_NOT_A_DRAFT};
use crate::session_host::handoff_answers::{self, lapsed_question, HANDOFF_PREFIX};
use crate::session_host::lapsed_asks::{lapsed_asks, lapsed_item_refusal, repeats_lapsed, LapsedOne};
use crate::session_host::look_asks::{look_ask_of, look_item_refusal, pull_of, OwnChange};
use crate::session_host::merge_waits::{merge_item_refusal, merge_wait_of, merging_of};
use crate::session_host::run_macs::{on_settled, KnownMac};
use crate::session_host::walk_asks::{asks_to_walk, walk_item_refusal};
use crate::session_host::FIRST_MESSAGE_ITEM;

pub(super) const SESSION_WAITING_UNNAMED: &str = "fleet.session_waiting_unnamed";
pub const SESSION_WAITING_EMPTY: &str = "fleet.session_waiting_empty";
const SESSION_WAITING_UNHELD: &str = "fleet.session_waiting_unheld";
const SESSION_WAITING_UNREOPENABLE: &str = "fleet.session_waiting_unreopenable";
const SESSION_WAITING_WALK: &str = "fleet.session_waiting_walk";
const SESSION_WAITING_FLEET_ACT: &str = "fleet.session_waiting_fleet_act";
const SESSION_WAITING_ASKED: &str = "fleet.session_waiting_asked";
const SESSION_WAITING_MERGING: &str = "fleet.session_waiting_merging";
const SESSION_WAITING_LOOK: &str = "fleet.session_waiting_look";
const SESSION_WAITING_ARTIFACT_ASKS: &str = "fleet.session_waiting_artifact_asks";
const SESSION_WAITING_MAC: &str = "fleet.session_waiting_mac";
pub(crate) const SESSION_WAITING_JOB: &str = "fleet.session_waiting_job";
pub(super) const HELD_CHILD_SETTLED_BY: &str = "a held Job is settled by pressing Start on it, or ending it";

/// The last line of a message answering an agent item: it need not say the item again. It says the
/// item is settled outright, since a bare "took this off" read as a removal to undo, and agents
/// stated the item again. Bridge leaves the line off the person's row, so keep it in step there.
/// The two options of an agent item that asks for his approval, which replace any it passed. Only
/// [`APPROVE`], pressed by him, closes a `you_approved` gate.
pub const APPROVE: &str = "Approve";
pub const ASK_FOR_CHANGES: &str = "Ask for changes";

/// Who pressed an answer: an Approve closes a `you_approved` gate when it was him or a Job above the one asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answerer<'a> {
    /// The person, through a client's route.
    Him,
    /// Autopilot, answering in his place.
    InHisPlace,
    /// A Job above the one asked, through `command_started_sessions`. Kept as that Job's answer, not his.
    Job(&'a str),
}

/// `make`'s future, built in this function's frame and boxed. In a debug build each await in an async fn holds a stack
/// slot the size of the future it awaits, even one boxed in place, so the press arms of `settle_answer_picking` (15 to
/// 22 KB each) overflowed a 2 MiB test thread; awaited through this, an arm's slot is a pointer.
fn framed<'a, T, F>(make: impl FnOnce() -> F) -> std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send + 'a>>
where
    F: std::future::Future<Output = T> + Send + 'a,
{
    Box::pin(make())
}

/// The pictures a list of options is offered as, the way the store keeps them: the JSON of an array as long as
/// the options, each entry null or one picture. Empty where no option has one.
fn pictures_kept(options: &[WaitingOption]) -> String {
    match options.iter().any(|one| one.picture.is_some()) {
        true => ipc::encode(&options.iter().map(|one| &one.picture).collect::<Vec<_>>()).unwrap_or_default(),
        false => String::new(),
    }
}

/// The options as served: the labels the store kept, each with the picture kept for it.
fn options_served(labels: Vec<String>, pictures: &str) -> Vec<WaitingOption> {
    let mut pictures: Vec<Option<ipc::OptionPicture>> = ipc::decode("an item's pictures", pictures.as_bytes()).unwrap_or_default();
    pictures.resize(labels.len(), None);
    labels.into_iter().zip(pictures).map(|(label, picture)| WaitingOption { label, description: None, picture }).collect()
}

pub const TAKEN_OFF: &str = "This settles the item, so Fleet took it off your waiting list. Do not add it back.";

/// A walk window a session showed, as the merge reads it.
pub struct Window {
    pub url: String,
    pub title: String,
    pub since: String,
    /// When its build began, while it is still building: it asks nothing of him until it is built.
    pub building_since: Option<String>,
}

/// What [`Fleet::waiting_from`] needs from the store: SQL only, taken under the lock.
#[derive(Clone)]
pub struct WaitingReads {
    kept: Vec<KeptWaiting>,
    rows: Vec<String>,
    dismissed: Vec<String>,
    /// The items the person closed, kept whole, newest first.
    closed: Vec<store::KeptClosed>,
    /// When the agent said it was done, if that still stands.
    pub done: Option<String>,
    /// What the agent said the Job achieved, with the done.
    pub done_summary: Option<String>,
    /// The line the agent signed off with, with the done.
    pub done_sign_off: Option<String>,
    /// The running summary of what the Job has done.
    pub so_far: Option<String>,
    /// How the last turn ended while nothing has followed it: when, and the end of what the agent said.
    turn_end: Option<(String, String)>,
    /// That turn put a question card to him, which was its ask.
    carded: bool,
    /// The last Fleet tell it was sent whose refusal is read.
    tell: Option<store::KeptTell>,
    /// The version, recording time and walk of the plan the person has not approved, and the sketch titles
    /// it names.
    plan: Option<(u32, String, Option<String>, Vec<String>)>,
    /// Every sentence read from a reply that he marked Not a question, in any Session.
    misreads: Vec<String>,
    /// Every sentence read from a reply that he confirmed with thumbs up, in any Session.
    confirmed: Vec<String>,
    /// The questions about where taught words open that were put to this Session.
    word_asks: Vec<store::KeptWordAsk>,
    /// The notices a Fleet rule raised as calls on this Session.
    calls: Vec<store::KeptCall>,
    /// The Job waits on its start card.
    start_held: bool,
    /// The Job is paused, and raises nothing until it is resumed.
    paused: bool,
    /// A Check of its own is running.
    checks_running: bool,
    /// The project tasks it finished and nobody has said are done.
    asked_tasks: Vec<store::KeptAsked>,
    /// Its watches that ended not ours.
    not_ours: Vec<store::KeptWatchWhole>,
    /// Every workflow change that is ready now: a proposal waits only while its change is among them.
    ready_changes: Vec<i64>,
    /// The Jobs its agent started that wait on their start cards.
    held_children: Vec<super::agent_starting::HeldChild>,
    /// The acts its rules planned that wait on the owner.
    rule_acts: Vec<store::KeptRuleAct>,
    /// The commands a Requests environment's secrets run, asked of him from its sends.
    secret_commands: Vec<store::KeptSecretCommands>,
    /// A command or a write it asked him for as a UAT round's session.
    uat_asks: Vec<store::KeptUatAsk>,
    /// The test accounts it asked him to sign in once, until he answers.
    sign_in_asks: Vec<store::KeptSignIn>,
    /// The rounds of its quizzes that wait on him, and its margin threads, which hold each question's talk.
    quiz_rounds: Vec<store::KeptQuizRound>,
    quiz_threads: Vec<store::KeptMarginThread>,
    /// The asks it made about another Job that stand on its Needs you.
    job_asks: Vec<store::KeptJobAsk>,
    /// The clashes it is one of two in, whether settled or waiting on him.
    pub clashes: Vec<store::KeptClash>,
    /// The notes it offered, which its Ready to try cards are.
    ready: Vec<store::KeptBuildNote>,
    /// The branches it has on the preview list.
    offered: Vec<String>,
    /// Each offer still being checked or that failed, by branch and tip: its card raises no Ready to try.
    unready: Vec<(String, String)>,
    /// The order it set on its asks with `order_waiting`.
    order: Vec<store::KeptWaitingPlace>,
    /// The open sub project it orchestrates, read for its Goal met? card.
    goal: Option<crate::feature_library::sub_projects::GoalAsk>,
    /// The cards of what its review tools left on its pull requests.
    check_cards: Vec<store::KeptCheckCard>,
    /// The asks of its review checks set to Ask me, waiting for his OK.
    check_asks: Vec<store::KeptCheckAsk>,
    /// The components it proposed for its project's design library.
    component_proposals: Vec<store::KeptComponentProposal>,
}

impl WaitingReads {
    /// A Check of its own is running, and its thread holds a row: what the row's mark reads beside the record.
    pub fn thread_facts(&self) -> (bool, bool) {
        (self.checks_running, !self.rows.is_empty())
    }
}

/// What [`Fleet::waiting_from`] read: the items, and how the Session stands.
pub struct Waited {
    pub items: Vec<WaitingItem>,
    /// The items the person closed, newest first, and whether each would wait again.
    pub closed: Vec<ipc::ClosedWaiting>,
    pub standing: ipc::SessionStanding,
    /// How it stands with its background commands left out: a watch or a pull request holding it reads over them.
    pub resting: ipc::SessionStanding,
    /// When the person last wrote to it. A Fleet word typed into a terminal reads back as his, and is left out.
    pub spoke: Option<String>,
    /// When anything but the agent last said something to it: his words, a Poke, another Job's.
    pub told: Option<String>,
    /// The last thing a process of it said as it ended, from Fleet's note in the thread.
    pub died_saying: Option<String>,
    /// It waits on its start card.
    pub start_held: bool,
    /// It is paused.
    pub paused: bool,
    /// The windows holding back the plan he has not approved.
    pub plan_held: Vec<ipc::PlanHold>,
    /// A question that lapsed still stands for him: it is no item, but it waits on him all the same.
    pub lapsed: bool,
    /// The sketches drawn in the turn still running, read off the one look at the turn the items took: not raised
    /// until it ends, and answered on their cards meanwhile.
    pub held: Vec<WaitingItem>,
    /// Every message sent to the agent, oldest first: when, and whether the person wrote it himself rather than
    /// Fleet, another Job or a side chat. What a Job with a parent asks in reply to his own words is his.
    pub incoming: Vec<(String, bool)>,
}

pub fn waiting_reads(
    store: &Store,
    session: &KeptSession,
) -> Result<WaitingReads, store::WriteError> {
    let offered = store.preview_offered_branches_of(&session.id)?;
    let mut unready = Vec::new();
    for branch in &offered {
        if let Some(offer) = store.preview_offered_of(&session.id, branch)?.filter(|offer| offer.state != crate::previewing::READY) {
            unready.push((offer.branch, offer.tip));
        }
    }
    Ok(WaitingReads {
        kept: store.waiting_for(&session.id)?,
        rows: store.session_rows(&session.id)?,
        dismissed: store.dismissed_waiting(&session.id)?,
        closed: store.closed_waiting(&session.id)?,
        done: store.done_since(&session.id)?,
        done_summary: store.done_summary(&session.id)?,
        done_sign_off: store.done_sign_off(&session.id)?,
        so_far: store.so_far(&session.id)?,
        turn_end: store.turn_end(&session.id)?,
        carded: store.turn_end_carded(&session.id)?,
        tell: store.tell_of(&session.id)?,
        plan: store
            .session_plan(&session.id)?
            .filter(|plan| plan.approved_at.is_none() && plan.set_aside_at.is_none())
            .map(|plan| {
                let sketches = crate::plan_record::pending_sketches(&plan);
                (plan.version, plan.recorded_at, plan.walk, sketches)
            }),
        misreads: store.misreads()?,
        confirmed: store.confirmed()?,
        word_asks: store.word_asks_of(&session.id)?,
        calls: store.calls_of(&session.id)?,
        start_held: store.hosting(&session.id)?.is_some_and(|one| one.start_held),
        paused: store.hosting(&session.id)?.is_some_and(|one| one.paused_at.is_some()),
        checks_running: !store.running_session_checks(&session.id)?.is_empty(),
        asked_tasks: store.asked_project_tasks(&session.id)?,
        not_ours: store.ended_watches_in(&session.id, core_model::WatchState::NotOurs.as_wire())?,
        ready_changes: store.ready_workflow_change_ids()?,
        held_children: super::agent_starting::held_children(store, &session.id)?,
        rule_acts: store.rule_acts_asking(&session.id)?,
        secret_commands: store.secret_command_asks(&session.id)?,
        uat_asks: store.uat_asks_of(&session.id)?,
        sign_in_asks: store.sign_in_asks(&session.id)?,
        quiz_rounds: store.quiz_rounds(&session.id, None, true)?,
        quiz_threads: match store.quiz_rounds(&session.id, None, true)?.is_empty() {
            true => Vec::new(),
            false => store.margin_threads_seen(&session.id, None)?,
        },
        job_asks: store.raised_job_asks_of(&session.id)?,
        clashes: store.job_clashes_of(&session.id)?,
        ready: store.build_notes_of_session(&session.id)?,
        offered,
        unready,
        order: store.waiting_order(&session.id)?,
        goal: crate::feature_library::sub_projects::goal_ask(store, &session.id)?,
        check_cards: store.check_cards_of(&session.id)?,
        check_asks: store.check_asks_of(&session.id)?,
        component_proposals: store.component_proposals_by(&session.id)?,
    })
}

impl WaitingReads {
    /// These reads with every closed item's id no longer dismissed and the Job not paused: what the
    /// list would be if the person reopened them all.
    fn lifted(&self) -> WaitingReads {
        let mut lifted = self.clone();
        lifted.dismissed.retain(|id| !self.closed.iter().any(|one| &one.item_id == id));
        lifted.closed = Vec::new();
        lifted.paused = false;
        lifted
    }

    /// When the last turn ended, while nothing has followed it, the Job is not paused and he has not
    /// dismissed what that turn raised: what a step that ends on his reply waits from.
    pub fn reply_owed_since(&self) -> Option<String> {
        let (at, _) = self.turn_end.as_ref().filter(|_| !self.paused && self.done.is_none())?;
        let id = format!("replied:{at}");
        let dismissed = self.dismissed.iter().any(|one| one == &id || one.starts_with(&format!("{id}:")));
        (!dismissed).then(|| at.clone())
    }
}

/// Whether the last words to reach the Job by `ended` were another Job's message, not his and not Fleet's.
fn last_words_from_a_job(rows: &[SessionRow], ended: &str) -> bool {
    let last = rows
        .iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: from @ (SessionVoice::You | SessionVoice::Session { .. }), at, .. } if at.as_str() <= ended => Some((at.as_str(), from)),
            _ => None,
        })
        .max_by(|one, other| one.0.cmp(other.0));
    matches!(last, Some((_, SessionVoice::Session { id, .. })) if id != "fleet")
}

/// The item a step that ends on his reply raises once a turn ends, a reply that only reports
/// included: the step waits on him whatever the reply said. Its id is the one a reply that asks takes,
/// so dismissing either settles both.
pub fn step_reply_item(step: &str, ended: &str) -> WaitingItem {
    WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id: format!("replied:{ended}"),
        text: format!("{step}: {}", crate::rail_ends::End::Replied.for_person()),
        since: Instant::carried(ended),
        source: WaitingSource::Replied,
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

/// The source `WaitingSource::Agent` is kept under.
const AGENT_SOURCE: &str = "agent";

/// The name a source is kept under: its wire name.
fn source_name(source: WaitingSource) -> String {
    ipc::encode(&source).map(|name| name.trim_matches('"').to_string()).unwrap_or_default()
}

/// The source a kept name stands for. None for a name this build does not know.
fn source_of(name: &str) -> Option<WaitingSource> {
    ipc::decode("a waiting source", format!("\"{name}\"").as_bytes()).ok()
}

pub(super) fn offer_label(offer: &CallAnswer) -> &'static str {
    match offer {
        CallAnswer::AllowOnce => "Allow once",
        CallAnswer::AllowAndRemember => "Allow and remember",
        CallAnswer::Refuse => "Refuse",
        CallAnswer::AlwaysAllow => "Always allow",
        CallAnswer::AlwaysBlock => "Always block",
        CallAnswer::AllowForSession => "Always allow for this job",
        CallAnswer::AllowLikeThisForSession => "Allow calls like this for this job",
        CallAnswer::TrustSession => "Trust this job",
    }
}

fn act_kind_text(kind: WaitingActKind) -> &'static str {
    match kind {
        WaitingActKind::Walk => "walk",
        WaitingActKind::Answer => "answer",
        WaitingActKind::ApprovePr => "approve_pr",
        WaitingActKind::Run => "run",
        WaitingActKind::Message => "message",
        WaitingActKind::QueueStuck => "queue_stuck",
        WaitingActKind::Component => "component",
    }
}

fn act_kind_of(text: &str) -> Option<WaitingActKind> {
    match text {
        "walk" => Some(WaitingActKind::Walk),
        "answer" => Some(WaitingActKind::Answer),
        "approve_pr" => Some(WaitingActKind::ApprovePr),
        "run" => Some(WaitingActKind::Run),
        "message" => Some(WaitingActKind::Message),
        "queue_stuck" => Some(WaitingActKind::QueueStuck),
        "component" => Some(WaitingActKind::Component),
        _ => None,
    }
}

/// The agent's items, then Fleet's: the open card, then each walk window. **Where an agent item
/// names the same act and target as one of Fleet's, Fleet's stands** and the agent's is left off,
/// and so is one with a `walk` act (`walk_asks.rs`), kept before `waiting_for` refused it.
pub fn merged(
    kept: Vec<KeptWaiting>,
    asked: Option<(&CallInFlight, &[QuestionAnswer])>,
    windows: &[Window],
    dismissed: &[String],
    ended: bool,
) -> Vec<WaitingItem> {
    if ended {
        return Vec::new();
    }
    let mut derived: Vec<WaitingItem> = asked.map(|(card, picked)| super::ask_cards::card_items(card, picked)).unwrap_or_default();
    derived.extend(windows.iter().map(|one| WaitingItem {
        order: 0,
        why: String::new(),
        approves: false,
        id: format!("walk:{}", one.url),
        text: one.title.clone(),
        since: Instant::carried(&one.since),
        source: WaitingSource::Walk,
        act: Some(WaitingAct {
            kind: WaitingActKind::Walk,
            target: one.url.clone(),
            on: None,
        }),
        options: Vec::new(),
        steps: Vec::new(),
        place: None,
        confirmed: false,
        holders: Vec::new(),
        creating_since: one.building_since.as_deref().map(Instant::carried),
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
    }));
    let same = |item: &WaitingItem, act: &Option<(String, String)>| {
        matches!((&item.act, act), (Some(a), Some((kind, target)))
                if act_kind_text(a.kind) == kind && &a.target == target)
    };
    let mut items: Vec<WaitingItem> = kept
        .into_iter()
        .filter(|one| {
            !dismissed.contains(&one.item_id)
                && !asks_to_walk(one.act.as_ref().and_then(|(kind, _)| act_kind_of(kind)))
                && !derived
                    .iter()
                    .any(|fleet| fleet.id == one.item_id || same(fleet, &one.act))
        })
        .map(|one| WaitingItem {
            order: 0,
            why: String::new(),
            approves: one.approves,
            id: one.item_id,
            text: one.text,
            since: Instant::carried(&one.since),
            source: WaitingSource::Agent,
            act: one.act.and_then(|(kind, target)| {
                act_kind_of(&kind).map(|kind| WaitingAct { kind, target, on: Some(one.act_on).filter(|on| !on.is_empty()) })
            }),
            options: options_served(one.options, &one.pictures),
            steps: one.steps,
            place: None,
            confirmed: false,
            holders: Vec::new(),
            creating_since: None,
            create_refused: None,
            artifact: Some(one.artifact).filter(|named| !named.is_empty()),
            goal_met: None,
            done: None,
            quiz: None,
            read: Some(one.read).filter(|read| !read.is_empty()),
            about_jobs: one.about_jobs.iter().map(ipc::SessionId::carried).collect(),
            area: Some(one.area).filter(|area| !area.is_empty()),
            check_leftovers: None,
            check_ask: None,
            first_mate: None,
        })
        .collect();
    items.extend(
        derived
            .into_iter()
            .filter(|one| !dismissed.contains(&one.id)),
    );
    items
}

impl Fleet {
    /// What the session waits on now: its agent's list with Fleet's own merged in, off what
    /// [`waiting_reads`] took, so decoding a thread's rows happens after the store lock is let go.
    pub fn waiting_from(
        &self,
        reads: WaitingReads,
        session: &KeptSession,
        attachments: &[ipc::Attachment],
    ) -> Waited {
        let closed = reads.closed.clone();
        // What would wait again: the same read with every closed item's dismissal lifted. The agent's own
        // are put back from what was kept, so only the rest need it.
        let lifted = closed.iter().any(|one| one.source != AGENT_SOURCE).then(|| reads.lifted());
        let mut waited = self.waiting_read(reads, session, attachments);
        let again: std::collections::HashSet<String> = lifted
            .map(|lifted| self.waiting_read(lifted, session, attachments).items.into_iter().map(|one| one.id).collect())
            .unwrap_or_default();
        let live = session.state == store::SessionState::Live;
        waited.closed = closed
            .into_iter()
            .filter_map(|one| {
                let source = source_of(&one.source)?;
                let ended = !(live && (source == WaitingSource::Agent || again.contains(&one.item_id)));
                let item = WaitingItem {
                    order: 0,
                    why: String::new(),
                    approves: one.approves,
                    id: one.item_id,
                    text: one.text,
                    since: Instant::carried(&one.since),
                    source,
                    act: one.act.and_then(|(kind, target)| act_kind_of(&kind).map(|kind| WaitingAct { kind, target, on: Some(one.act_on).filter(|on| !on.is_empty()) })),
                    options: options_served(one.options, &one.pictures),
                    steps: one.steps,
                    place: None,
                    confirmed: false,
                    holders: Vec::new(),
                    creating_since: None,
                    create_refused: None,
                    artifact: Some(one.artifact).filter(|named| !named.is_empty()),
                    goal_met: None,
                    done: None,
                    quiz: None,
                    read: Some(one.read).filter(|read| !read.is_empty()),
                    about_jobs: one.about_jobs.iter().map(ipc::SessionId::carried).collect(),
                    area: Some(one.area).filter(|area| !area.is_empty()),
                    check_leftovers: None,
                    check_ask: None,
                    first_mate: None,
                };
                Some(ipc::ClosedWaiting { item, at: Instant::carried(&one.closed_at), ended })
            })
            .collect();
        waited
    }

    fn waiting_read(
        &self,
        reads: WaitingReads,
        session: &KeptSession,
        attachments: &[ipc::Attachment],
    ) -> Waited {
        let WaitingReads { kept, rows, dismissed, closed: _, done, done_summary: _, done_sign_off: _, so_far: _, turn_end, carded, tell, plan, misreads, confirmed, word_asks, calls, start_held, paused, checks_running, asked_tasks, not_ours, ready_changes, held_children, rule_acts, secret_commands, uat_asks, sign_in_asks, quiz_rounds, quiz_threads, job_asks, clashes, ready, offered, unready, order, goal, check_cards, check_asks, component_proposals } = reads;
        let (asked, picked) = self.card_and_picks(&session.id);
        let rows: Vec<SessionRow> = rows
            .iter()
            .filter_map(|body| ipc::decode::<SessionRow>("a job row", body.as_bytes()).ok())
            .collect();
        let open_drafts = super::artifact_parts::open_drafts(attachments, &rows);
        let joined_drafts = super::artifact_parts::joined_drafts(attachments);
        let spoke = rows.iter().filter_map(|row| match row {
            SessionRow::Message {
                from: SessionVoice::You,
                at,
                ..
            } => Some(at),
            _ => None,
        });
        let last_spoke = spoke.max();
        let spoke_at = last_spoke.map(|at| at.as_str().to_string());
        let his_word = rows.iter().filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, at, text, .. } if !text.starts_with("Fleet:") => Some(at),
            _ => None,
        });
        let his_word = his_word.max().map(|at| at.as_str().to_string());
        let told = rows.iter().filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You | SessionVoice::Session { .. }, at, .. } => Some(at),
            _ => None,
        });
        let told = told.max().map(|at| at.as_str().to_string());
        let mut incoming: Vec<(String, bool)> = rows
            .iter()
            .filter_map(|row| match row {
                SessionRow::Message { from: SessionVoice::You, at, text, notice, aside, .. } => {
                    Some((at.as_str().to_string(), notice.is_none() && aside.is_none() && !text.starts_with("Fleet:")))
                }
                SessionRow::Message { from: SessionVoice::Session { .. }, at, .. } => Some((at.as_str().to_string(), false)),
                _ => None,
            })
            .collect();
        incoming.sort();
        let died_saying = rows.iter().rev().find_map(|row| match row {
            SessionRow::Message { from: SessionVoice::Session { id, .. }, text, .. } if id == "fleet" => {
                text.strip_prefix(super::stopping::PROCESS_ENDED).map(|said| said.trim_start_matches([':', ' ']).to_string()).filter(|said| !said.is_empty())
            }
            _ => None,
        });
        // Every window he has not approved since it was last shown waits, until he approves it or a
        // newer window shows the same page. A message or a note does not settle it. One changed after
        // it was shown waits again only when the Job shows it again, however long it has been ready.
        let windows: Vec<Window> = super::walking::walk_windows(attachments)
            .filter(|one| !super::walking::is_working(one) && !super::walking::is_changed(one))
            .filter(|one| super::walking::walk_approval(&rows, &one.target).is_none())
            .filter(|one| !super::walking::replaced(&rows, &one.target))
            .filter(|one| super::walking::build_reaches_him(&rows, &one.target))
            .map(|one| Window {
                url: one.target.clone(),
                title: one
                    .detail
                    .get("title")
                    .cloned()
                    .unwrap_or_else(|| one.target.clone()),
                since: one.changed_at.as_str().max(one.since.as_str()).to_string(),
                building_since: super::walking::building_since(&rows, &one.target),
            })
            .collect();
        let ended = session.state == store::SessionState::Ended;
        let holds = plan.as_ref().map(|(_, recorded, walk, _)| {
            super::planning::plan_holds(recorded, walk.as_deref(), attachments, &rows, &dismissed)
        });
        let lapsed_open = !ended && lapsed_question(&rows).is_some();
        let mut items = merged(kept, asked.as_ref().map(|card| (card, picked.as_slice())), &windows, &dismissed, ended);
        let mut held = Vec::new();
        items.retain(|one| !super::agent_starting::repeats_held_child(one, &held_children));
        // Once its branch is on the preview list, an ask to try the Job's own change is its Ready to try card's.
        if !offered.is_empty() {
            let change = OwnChange { pulls: attachments.iter().filter_map(|one| pull_of(&one.kind, &one.target, &one.detail)).collect(), branches: offered };
            items.retain(|one| one.source != WaitingSource::Agent || look_ask_of(one.approves, one.options.len(), one.act.as_ref(), &one.text, &change).is_none());
        }
        if let Some(lapsed) = lapsed_question(&rows) {
            items.retain(|one| {
                let labels: Vec<&str> = one.options.iter().map(|option| option.label.as_str()).collect();
                one.source != WaitingSource::Agent || !repeats_lapsed(&one.text, &labels, &lapsed)
            });
        }
        // A question nobody answered in time is his still, so it is an item: a list that reads only `waiting_for`,
        // his phone's To review among them, would lose it. Read from the rows, never kept.
        if !ended {
            items.extend(lapsed_asks(&rows).iter().map(LapsedOne::item));
        }
        // The harness's own permission prompt in a terminal. Only the terminal can answer it, so its
        // one act opens the Session and it offers nothing to choose.
        let prompt = (session.origin != "bridge" && asked.is_none() && !ended)
            .then(|| self.hosts().terminals().prompt_of(&session.id))
            .flatten();
        if let Some(open) = &prompt {
            let id = format!("perm:{}", open.since);
            if !dismissed.contains(&id) {
                items.push(WaitingItem {
                    order: 0,
                    why: String::new(),
                    approves: false,
                    id,
                    text: format!("{} {}", open.tool, open.detail).trim().to_string(),
                    since: Instant::carried(&open.since),
                    source: WaitingSource::Permission,
                    act: Some(WaitingAct {
                        kind: WaitingActKind::Message,
                        target: session.id.clone(),
                        on: None,
                    }),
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
                });
            }
        }
        // What Fleet saw of the turn: running or not, and how the last one ended.
        let running = {
            let runtime = self.hosts().of(&session.id);
            let state = runtime.state();
            let running = if session.origin == "bridge" {
                matches!(state.turn, ipc::SessionTurn::Working { .. }).then(|| state.last_active.elapsed())
            } else {
                self.hosts().terminals().quiet_for(&session.id)
            };
            running
        };
        let agent_listed = items.iter().any(|one| one.source == WaitingSource::Agent);
        let reads_replies = self.reads_replies_on();
        // One row for the Job while any Ready to try card is open. The card asks him itself, so a line of the reply
        // that only points at it asks nothing more, even while its offer is still being checked and raises no row yet.
        let card_open = crate::build_noting::ready_items(ready.clone(), &session.id, self.now().as_str(), &dismissed, &[]).is_some();
        let try_card = crate::build_noting::ready_items(ready, &session.id, self.now().as_str(), &dismissed, &unready);
        // Nothing until the model is loaded and has read the reply, which publishes the Session again.
        let refused = |said: &str| {
            let model = self.language_model().model()?;
            let read = self.refusal_reads().read_of(super::tell_refusal::read, model, &session.id, said)?;
            super::tell_refusal::refusal(&read, said)
        };
        // Each sentence of the close, the same way: nothing until the model has read the reply.
        let extracted = |said: &str| {
            // A turn that put a question card to him asked through it: what it said around the card asks nothing more.
            if carded || agent_listed || !reads_replies {
                return None;
            }
            let model = self.language_model().model()?;
            let read = self.extract_reads().read_of(super::extracting::read, model, &session.id, said)?;
            let read = if windows.is_empty() { read } else { read.beside_a_walk() };
            Some(if card_open { read.beside_a_card() } else { read })
        };
        let seen = super::standing::Seen {
            running,
            subagents: attachments
                .iter()
                .any(|one| one.kind == "subagent" && one.state == ipc::AttachmentState::Standing),
            held: asked.is_some(),
            called: false,
            turn_end: turn_end.as_ref().map(|(at, said)| (at.as_str(), said.as_str())),
            spoke: spoke_at.as_deref(),
            to_a_job: turn_end.as_ref().is_some_and(|(ended, _)| last_words_from_a_job(&rows, ended.as_str())),
            done: done.as_deref(),
            dismissed: &dismissed,
            asks: &|said| {
                // A card, or items the agent listed itself, already say what the turn waits on: its reply restates them.
                if carded || agent_listed || !reads_replies {
                    return None;
                }
                let line = self.reply_reads().asking_line(super::asks_model::SHIPPED, self.language_model().model(), &session.id, said);
                // A walk already waiting on him asked for his approval; a line that only says what follows it asks nothing more.
                line.filter(|line| windows.is_empty() || !super::asks::only_approving(line))
                    .filter(|line| !card_open || !super::asks::only_at_the_card(line))
            },
            extracted: super::extracting::IN_FORCE.then_some(&extracted),
            // Only the first reply after the tell is read for a refusal of it.
            tell: tell
                .as_ref()
                .filter(|tell| super::tell_refusal::IN_FORCE && tell.first_end.as_deref() == turn_end.as_ref().map(|(at, _)| at.as_str()))
                .map(|tell| super::standing::Told { at: tell.at.as_str(), refused: &refused }),
        };
        // A terminal's own prompt holds the turn on the person, as an open card does.
        let seen = super::standing::Seen { held: seen.held || prompt.is_some(), ..seen };
        let (standing, resting) = if ended || paused {
            (ipc::SessionStanding::Idle, ipc::SessionStanding::Idle)
        } else {
            let resting = super::standing::beside_the_turn(super::standing::standing(&seen, self.stuck_after()), checks_running);
            let background = attachments.iter().any(super::backgrounding::at_work);
            (super::standing::beside_the_turn(resting, background), resting)
        };
        if !ended {
            // A Job on its start card waits for the person to send its first message, until Start.
            let id = format!("{FIRST_MESSAGE_ITEM}{}", session.id);
            if start_held && !dismissed.contains(&id) {
                items.push(WaitingItem {
                    order: 0,
                    why: String::new(),
                    approves: false,
                    id,
                    text: String::from("First message"),
                    since: ipc::Instant::carried(&session.started_at),
                    source: WaitingSource::FirstMessage,
                    act: Some(WaitingAct {
                        kind: WaitingActKind::Message,
                        target: session.id.clone(),
                        on: None,
                    }),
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
                });
            }
            // A Job its agent started waits on the person's Start; answering or dismissing it is refused.
            items.extend(held_children.iter().map(super::agent_starting::held_child_item));
            // A page in the Job's browser asks him something: Bridge told Fleet, and the agent is told nothing.
            items.extend(self.browser_ask_items(&session.id));
            // A plan he has not approved is one of the Session's calls; nothing waits on it.
            items.extend(
                plan.as_ref()
                    .zip(holds.as_ref())
                    .and_then(|((version, ..), holds)| super::planning::plan_called(&session.id, *version, holds))
                    .filter(|item| !dismissed.contains(&item.id)),
            );
            // Taught words that open nowhere Fleet could find in this repository: asked once.
            items.extend(self.words_ask_items(&word_asks, &dismissed));
            items.extend(asked_tasks.iter().map(|asked| crate::project_holds::task_done_item(asked)));
            // Notices a Fleet mod's rule raised as calls, until he dismisses each.
            items.extend(calls.iter().filter(|one| !dismissed.contains(&one.id)).map(super::fleet_calls::call_item));
            // Every sketch shown and not answered, until he approves it, sends it back or dismisses it. One the
            // pending plan names waits with the plan instead, and its Approve settles it. One drawn in the turn still
            // running waits once it ends, so the result sketch `all_done` settles never shows and goes.
            let in_plan = plan.as_ref().map(|(.., sketches)| sketches.as_slice()).unwrap_or_default();
            let turn_began = (session.origin == "bridge")
                .then(|| {
                    let runtime = self.hosts().of(&session.id);
                    let state = runtime.state();
                    matches!(state.turn, ipc::SessionTurn::Working { .. }).then(|| state.turn_began.clone()).flatten()
                })
                .flatten();
            let (in_turn, raised): (Vec<_>, Vec<_>) = super::sketching::sketch_items(attachments, &session.id, in_plan, &open_drafts, &dismissed)
                .filter(|one| !dismissed.contains(&one.id))
                .partition(|one| super::sketching::drawn_in_turn(attachments, &one.id, turn_began.as_deref()));
            items.extend(raised);
            held = in_turn;
            // So is every page's newest revision, until he approves it, sends it back or dismisses it.
            items.extend(super::document_answers::document_items(attachments, &session.id, &dismissed));
            // Answered on its cards. His dismissal covers the cards open then, so one offered later raises it again.
            items.extend(try_card.clone());
            // A watch that ended not ours, until he ignores it or asks for a fix.
            items.extend(not_ours.iter().filter_map(crate::watches::not_ours_item).filter(|one| !dismissed.contains(&one.id)));
            // An act a lifecycle rule planned that is his to say first, while the Job is live.
            if !ended {
                items.extend(super::rule_asks::rule_act_items(&rule_acts).into_iter().filter(|one| !dismissed.contains(&one.id)));
                // Whether the commands its sends need may run, until he allows or refuses them.
                items.extend(super::secret_command_asks::secret_command_items(&secret_commands));
                // A command or a write its UAT session asked for, until he allows or refuses it.
                items.extend(crate::feature_library::uat_asks::uat_ask_items(&uat_asks));
                // A test account he signs in once, until he says he did or skips it.
                items.extend(super::account_sign_in_asks::account_sign_in_items(&sign_in_asks).into_iter().filter(|one| !dismissed.contains(&one.id)));
                // A round of a quiz it sent, until he sends it back. Never dismissed: the Job ended its turn on it.
                items.extend(self.quiz_items(&session.id, &quiz_rounds, &quiz_threads));
                // What it asked about another Job, once it is on his Needs you.
                // A conflict naming files is asked as the clash's order instead, so it is one item. The store still has it.
                let shown: Vec<store::KeptJobAsk> = job_asks.iter().filter(|ask| !super::clash_order::ordered_instead(&clashes, ask)).cloned().collect();
                items.extend(super::job_asks::job_ask_items(&shown));
                // Which of two Jobs lands first, raised to him.
                items.extend(super::clash_order::clash_items(&clashes, &session.id));
                // Whether the goal of the sub project it orchestrates is met, once it said done or its Jobs are.
                items.extend(goal.as_ref().and_then(|ask| crate::feature_library::sub_projects::goal_met_item(ask, done.as_deref())));
                // What its review tools left on a pull request after its fix round, until nothing is left or he dismisses it.
                items.extend(crate::check_rounds::check_card_items(&check_cards, &session.id).into_iter().filter(|one| !dismissed.contains(&one.id)));
                // What its review checks set to Ask me wait on, until he runs or skips them.
                items.extend(crate::check_asks::check_ask_items(&check_asks, &session.id));
                // A component it proposed for the design library, until he answers it on its page.
                items.extend(super::design_library::component_items(&component_proposals).into_iter().filter(|one| !dismissed.contains(&one.id)));
            }
            items.extend(rows.into_iter().filter_map(|row| match row {
                SessionRow::Delivery { at, choice: None, .. } => Some(super::delivering::delivery_item(at)),
                SessionRow::WindowAsk {
                    id,
                    at,
                    question,
                    options,
                    place,
                    window,
                    answer: None,
                } => {
                    let id = format!("{WINDOW_ASK_PREFIX}{id}");
                    (!dismissed.contains(&id)).then_some(WaitingItem {
                        order: 0,
                        why: String::new(),
                        approves: false,
                        id,
                        text: question,
                        since: at,
                        source: WaitingSource::WindowAsk,
                        act: Some(WaitingAct {
                            kind: WaitingActKind::Walk,
                            target: window,
                            on: None,
                        }),
                        options,
                        steps: Vec::new(),
                        place: Some(place),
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
                    })
                }
                // A draft that joined an artifact is asked for by the artifact.
                SessionRow::Draft { ref id, settled: None, .. } if joined_drafts.contains(id) => None,
                SessionRow::Draft { id, at, title, settled: None, change, .. } => {
                    let id = format!("{DRAFT_PREFIX}{id}");
                    let open = change.map_or(true, |one| ready_changes.contains(&one));
                    let mut options = vec![WaitingOption { label: String::from("Approve"), description: None, picture: None }];
                    if change.is_some() {
                        options.push(WaitingOption { label: String::from("Dismiss"), description: None, picture: None });
                    }
                    (open && !dismissed.contains(&id)).then(|| WaitingItem {
                        order: 0,
                        why: String::new(),
                        approves: false,
                        act: Some(WaitingAct {
                            kind: WaitingActKind::Answer,
                            target: id.clone(),
                            on: None,
                        }),
                        id,
                        text: super::artifact_parts::fleet_question(&title),
                        since: at,
                        source: WaitingSource::Draft,
                        options,
                        steps: Vec::new(),
                        place: None,
                        confirmed: false,
                        holders: Vec::new(),
                        creating_since: None,
                        create_refused: None,
                        artifact: Some(format!("{DRAFT_PREFIX}{title}")),
                        goal_met: None,
                        done: None,
                        quiz: None,
                        read: None,
                        about_jobs: Vec::new(),
                        area: None,
                        check_leftovers: None,
                        check_ask: None,
                        first_mate: None,
                    })
                }
                // Fleet's handoff card, while the Job is live to hand on.
                SessionRow::Handoff { id, at, remind_at, answer: None, .. } => {
                    let id = format!("{HANDOFF_PREFIX}{id}");
                    (!ended && !dismissed.contains(&id)).then(|| WaitingItem {
                        order: 0,
                        why: String::new(),
                        approves: false,
                        act: Some(WaitingAct {
                            kind: WaitingActKind::Answer,
                            target: id.clone(),
                            on: None,
                        }),
                        id,
                        text: handoff_answers::CARD_ASKS.to_string(),
                        since: at,
                        source: WaitingSource::Handoff,
                        options: handoff_answers::card_options(&remind_at),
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
                    })
                }
                _ => None,
            }));
            // The done and a reply that asks are read off the turn, so a Session whose agent never
            // called a tool still reaches the person. Not when it already asked through one, while
            // the sentence readers are off: in force they read the reply whatever is listed, and a
            // repeat of a listed command is folded below.
            let called = !super::extracting::IN_FORCE && items.iter().any(|one| {
                matches!(
                    one.source,
                    WaitingSource::Agent
                        | WaitingSource::AskCard
                        | WaitingSource::LapsedAsk
                        | WaitingSource::Walk
                        | WaitingSource::Permission
                        | WaitingSource::WindowAsk
                        | WaitingSource::Draft
                        | WaitingSource::Handoff
                        | WaitingSource::Sketch
                        | WaitingSource::Document
                )
            });
            items.extend(super::standing::derived(&super::standing::Seen { called, ..seen }));
            // A command the agent listed is not raised again by the fenced block of its reply.
            items = super::dedup::without_a_command_listed(items);
            // A sentence read from the reply near one he marked Not a question is left off, once the
            // model is loaded.
            if !misreads.is_empty() && items.iter().any(|one| one.source == WaitingSource::Replied) {
                if let Some(model) = self.language_model().model() {
                    let texts: Vec<&str> = items.iter().map(|one| one.text.as_str()).chain(misreads.iter().map(String::as_str)).collect();
                    let known = self.item_vectors().known(model, &session.id, &texts);
                    items = super::dedup::left_off_as_misread(items, &misreads, |text| known.get(text).cloned(), super::dedup::FOLDS_AT);
                }
            }
        }
        // A sentence he confirmed reads so wherever a reply says it again.
        for one in items.iter_mut().filter(|one| one.source == WaitingSource::Replied) {
            one.confirmed = confirmed.contains(&one.text);
        }
        // **A paused Job raises nothing**: its items come back after Resume, if they are still owed.
        let items = if paused { Vec::new() } else { items };
        let items = super::needs_first::placed(items, &order, &|one| super::needs_first::needs_build_of(one, attachments));
        Waited { items, closed: Vec::new(), standing, resting, spoke: his_word, told, died_saying, start_held, paused, plan_held: holds.map(|holds| holds.held_by).unwrap_or_default(), lapsed: lapsed_open, held, incoming }
    }

    /// `waiting_for`: replace the agent's list. An item keeps the `since` its id first had.
    pub async fn set_waiting(
        &self,
        caller: Option<api::Caller>,
        mut set: SetWaitingFor,
    ) -> Result<SessionRecord, Refusal> {
        let id = self.waiting_session(caller, set.session_id.as_ref())?;
        let mut seen = std::collections::HashSet::new();
        for item in &set.items {
            if item.id.trim().is_empty() || item.text.trim().is_empty() {
                return Err(self
                    .hosted_refusal(SESSION_WAITING_EMPTY, "every item needs an id and its text"));
            }
            if !seen.insert(item.id.trim().to_string()) {
                return Err(self.hosted_refusal(SESSION_WAITING_EMPTY, "two items share an id"));
            }
            if asks_to_walk(item.act.as_ref().map(|act| act.kind)) {
                return Err(self.hosted_refusal(SESSION_WAITING_WALK, &walk_item_refusal(item.id.trim())));
            }
            if let Some(kind) = item.act.as_ref().map(|act| act.kind).filter(|kind| matches!(kind, WaitingActKind::QueueStuck | WaitingActKind::Component)) {
                return Err(self.hosted_refusal(
                    SESSION_WAITING_FLEET_ACT,
                    &format!("Refused: item \"{}\" has a {} act, which is Fleet's own. Call waiting_for again without it.", item.id.trim(), act_kind_text(kind)),
                ));
            }
        }
        // A run item meant for another Mac names it, and Fleet checks the name against the Macs it knows.
        if set.items.iter().any(|item| item.act.as_ref().is_some_and(|act| act.on.is_some())) {
            let (this, paired) = {
                let store = self.store().lock().await;
                let this = store.this_mac().ok().flatten().map(|mac| KnownMac { id: mac.id, name: mac.name });
                let paired: Vec<KnownMac> = store.paired_macs().unwrap_or_default().into_iter().map(|mac| KnownMac { id: mac.id, name: mac.name }).collect();
                (this, paired)
            };
            for item in &mut set.items {
                if let Some(act) = item.act.as_mut() {
                    on_settled(item.id.trim(), act, this.as_ref(), &paired).map_err(|why| self.hosted_refusal(SESSION_WAITING_MAC, &why))?;
                }
            }
        }
        self.options_refused(&set.items)?;
        self.questions_refused(&set.items)?;
        // An item about an artifact names one the Job holds, by its id or its title, and keeps its id.
        let mut artifacts = std::collections::HashMap::new();
        for item in &set.items {
            if let Some(named) = item.artifact.as_deref().map(str::trim).filter(|named| !named.is_empty()) {
                let held = self.artifact_named(&id, named).await?;
                if item.approves && self.artifact_asks_him(&id, &held).await {
                    return Err(self.hosted_refusal(SESSION_WAITING_ARTIFACT_ASKS, &artifact_asks_refusal(item.id.trim(), named)));
                }
                artifacts.insert(item.id.trim().to_string(), held);
            }
        }
        // The Jobs an item is about are Jobs Fleet knows.
        let named: Vec<&str> = set.items.iter().flat_map(|item| item.about_jobs.iter().map(|job| job.as_str().trim())).filter(|job| !job.is_empty()).collect();
        if !named.is_empty() {
            let store = self.store().lock().await;
            if let Some(unknown) = named.into_iter().find(|job| store.session(job).ok().flatten().is_none()) {
                return Err(self.hosted_refusal(SESSION_WAITING_JOB, &format!("Refused: no Job is named {unknown}. Call waiting_for again with Jobs Fleet knows in about_jobs.")));
            }
        }
        // Boxed: this settling is large already, and an unboxed future here overflowed a test thread's stack.
        Box::pin(self.pictures_kept(&id, &mut set.items)).await?;
        if let Some(lapsed) = self.rows_of(&id).await.ok().and_then(|rows| lapsed_question(&rows)) {
            for item in &set.items {
                let labels: Vec<&str> = item.options.iter().map(|option| option.label.as_str()).collect();
                if repeats_lapsed(&item.text, &labels, &lapsed) {
                    return Err(self.hosted_refusal(SESSION_WAITING_ASKED, &lapsed_item_refusal(item.id.trim())));
                }
            }
        }
        // A merge wait is Fleet's to follow. An item already kept, written again unchanged, is not a new one.
        // In a repository with a preview, an ask to try the Job's own change is its Ready to try card's.
        let previewed = self.preview_place().map(|(_, served)| served.manifest().id().as_str().to_string());
        let (kept, pulls, change) = {
            let store = self.store().lock().await;
            let rows = store.attachments_of(&store::Holder::session(&id)).unwrap_or_default();
            let ours = previewed.is_some() && store.session(&id).ok().flatten().and_then(|one| one.manifest_id) == previewed;
            let change = ours.then(|| OwnChange {
                pulls: rows.iter().filter_map(|one| pull_of(&one.kind, &one.target, &one.detail)).collect(),
                branches: store.preview_offered_branches_of(&id).unwrap_or_default(),
            });
            (store.waiting_for(&id).unwrap_or_default(), merging_of(&rows), change)
        };
        for item in &set.items {
            let again = kept.iter().any(|old| old.item_id == item.id.trim() && old.text == item.text.trim());
            if let Some(number) = merge_wait_of(item.act.as_ref(), &item.text, &pulls).filter(|_| !again) {
                return Err(self.hosted_refusal(SESSION_WAITING_MERGING, &merge_item_refusal(item.id.trim(), number)));
            }
            let look = change.as_ref().and_then(|change| look_ask_of(item.approves, item.options.len(), item.act.as_ref(), &item.text, change));
            if let Some(named) = look.filter(|_| !again) {
                return Err(self.hosted_refusal(SESSION_WAITING_LOOK, &look_item_refusal(item.id.trim(), &named)));
            }
        }
        let now = self.clock().now().as_str().to_string();
        let record = {
            let mut store = self.store().lock().await;
            let session = store
                .session(&id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| {
                    self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows")
                })?;
            let before = store
                .waiting_for(&id)
                .map_err(|why| self.ledger_fault(why))?;
            let items: Vec<KeptWaiting> = set
                .items
                .into_iter()
                .map(|one| {
                    let item_id = one.id.trim().to_string();
                    KeptWaiting {
                        since: before
                            .iter()
                            .find(|old| old.item_id == item_id)
                            .map(|old| old.since.clone())
                            .unwrap_or_else(|| now.clone()),
                        item_id,
                        text: one.text.trim().to_string(),
                        act_on: one.act.as_ref().and_then(|act| act.on.as_deref()).map(str::trim).unwrap_or_default().to_string(),
                        act: one
                            .act
                            .map(|act| (act_kind_text(act.kind).to_string(), act.target)),
                        pictures: if one.approves { String::new() } else { pictures_kept(&one.options) },
                        options: match one.approves {
                            true => vec![APPROVE.to_string(), ASK_FOR_CHANGES.to_string()],
                            false => one.options.into_iter().map(|o| o.label).collect(),
                        },
                        approves: one.approves,
                        artifact: artifacts.get(one.id.trim()).cloned().unwrap_or_default(),
                        steps: one
                            .steps
                            .into_iter()
                            .map(|line| line.trim().to_string())
                            .filter(|line| !line.is_empty())
                            .collect(),
                        read: one.read.as_deref().map(str::trim).unwrap_or_default().to_string(),
                        about_jobs: one.about_jobs.iter().map(|job| job.as_str().trim().to_string()).filter(|job| !job.is_empty()).collect(),
                        area: one.area.as_deref().map(str::trim).unwrap_or_default().to_string(),
                    }
                })
                .collect();
            store
                .replace_waiting_for(&id, &items)
                .map_err(|why| self.ledger_fault(why))?;
            // Something is owed again, so nothing is left to work on.
            if !items.is_empty() {
                store.clear_done(&id).map_err(|why| self.ledger_fault(why))?;
                store.clear_session_gate_hold(&id).map_err(|why| self.ledger_fault(why))?;
            }
            self.ledger_row(&store, &session)?
        };
        self.publish(ipc::Event::SessionChanged(record.clone()));
        Ok(record)
    }

    /// The session a call is about: the hosted one holding the connection, else the named one.
    pub fn waiting_session(
        &self,
        caller: Option<api::Caller>,
        named: Option<&ipc::SessionId>,
    ) -> Result<String, Refusal> {
        caller
            .and_then(|caller| self.session_holding(&caller))
            .or_else(|| named.map(|named| named.as_str().trim().to_string()))
            .filter(|id| !id.is_empty())
            .ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job to set it for"))
    }

    /// `all_done`: the agent says the Job met its goal. **Fleet takes the claim and asks the person** (owner, 1 Dec
    /// 2026): what is still open is a row of the done card (`crate::done_claims`), and nothing refuses it but an open
    /// blocking finding of its review tools (owner, 2 Dec 2026; `crate::check_rounds`). **It gives
    /// back what `finish_up` gives back first**, so one call finishes a Job. A second call keeps the first instant; a
    /// first one asks for the claim's retro.
    pub async fn say_done(
        &self,
        caller: Option<api::Caller>,
        done: AllDone,
    ) -> Result<SessionRecord, Refusal> {
        let id = self.waiting_session(caller, done.session_id.as_ref())?;
        // A sign-off that breaks a rule refuses the call before anything is given back, so the agent writes it again.
        let sign_off = done.sign_off.as_deref().map(str::trim).filter(|line| !line.is_empty());
        if let Some(why) = sign_off.and_then(super::sign_off::broken) {
            return Err(self.hosted_refusal(super::sign_off::SIGN_OFF_REFUSED, &format!("all_done refused. {why}")));
        }
        self.done_not_held(&id).await?;
        let now = self.clock().now().as_str().to_string();
        {
            let mut store = self.store().lock().await;
            let session = store
                .session(&id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows"))?;
            if session.state == store::SessionState::Ended {
                return Err(self.closed(&id));
            }
            // A call held at a gate before the card asked him is taken now: the gate is a row of the card.
            store.clear_session_gate_hold(&id).map_err(|why| self.ledger_fault(why))?;
        }
        // A job in a terminal holds no hosting, so there is nothing to give back and the call says so
        // by failing; what stays is named by `finish_up`.
        let _ = self.finished_up(None, ipc::FinishUp { session_id: Some(ipc::SessionId::carried(&id)) }).await;
        // A step or a gate that waits on his approval of a sketch keeps it his to answer.
        let sketch_gated = self.approval_gate_waits(&id, ipc::PlanGate::SketchApproved, crate::rail_ends::End::SketchApproved).await;
        let asked;
        let record = {
            let mut store = self.store().lock().await;
            let session = store
                .session(&id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows"))?;
            if session.state == store::SessionState::Ended {
                return Err(self.closed(&id));
            }
            let summary = done.summary.as_deref().map(str::trim).filter(|said| !said.is_empty());
            // The sketch the result leads with rides on the done card, so it stops asking on its own.
            let result = match sketch_gated {
                true => None,
                false => super::picture_shown::result_sketch(&store, &id).map_err(|why| self.ledger_fault(why))?,
            };
            if let Some(result) = result {
                store.dismiss_waiting(&id, &result).map_err(|why| self.ledger_fault(why))?;
            }
            let claimed = store.done_since(&id).map_err(|why| self.ledger_fault(why))?.is_none();
            store
                .keep_done(&id, &now, summary)
                .map_err(|why| self.ledger_fault(why))?;
            if let Some(line) = sign_off {
                store.keep_done_sign_off(&id, line).map_err(|why| self.ledger_fault(why))?;
            }
            // A new claim asks for its retro, written once its turn ends (`crate::done_claims`).
            if claimed {
                store.keep_done_retro(&id, &now, ipc::ClaimRetro::Pending.word(), None).map_err(|why| self.ledger_fault(why))?;
            }
            // `finish_up`'s refusal above was no refusal of the claim: telling the agent when nothing is in flight
            // would start a turn and take the claim back.
            store.release_lifecycle_job(&id).map_err(|why| self.ledger_fault(why))?;
            // Done is one of the two ways a held task is asked about: the other is the merge.
            let by = crate::project_ideas::by_fact(&ipc::StageFact::JobFinished { session_id: ipc::SessionId::carried(&id) }, &now);
            asked = store.ask_held_project_tasks(&id, &now, &by).map_err(|why| self.ledger_fault(why))? > 0;
            self.ledger_row(&store, &session)?
        };
        self.publish(ipc::Event::SessionChanged(record.clone()));
        if asked {
            self.projects_published().await;
        }
        Ok(record)
    }

    /// The agent's word that it was done no longer stands. Whether it had stood.
    /// **A call held at a gate stops standing with it.**
    pub async fn done_cleared(&self, id: &str) -> bool {
        let mut store = self.store().lock().await;
        let held = store.clear_session_gate_hold(id).unwrap_or(false);
        store.clear_done(id).unwrap_or(false) || held
    }

    /// A turn ended at `at`, on `said` where the agent said something to the person: its end is kept, so
    /// the Session reads as having replied, and as asking where the close asks. A turn that ended on tools alone leaves what stood as it was: the turn that
    /// began it already forgot the reply before.
    pub async fn turn_end_kept(&self, id: &str, at: &str, said: Option<&str>, carded: bool) {
        let tail = said.map(super::standing::tail).filter(|tail| !tail.is_empty());
        if let Some(tail) = tail {
            let _ = self.store().lock().await.keep_turn_end(id, at, &tail, carded);
        }
    }

    /// The reply the last turn left no longer stands: he wrote, or another turn began. Whether it had.
    pub async fn turn_end_cleared(&self, id: &str) -> bool {
        self.store().lock().await.clear_turn_end(id).unwrap_or(false)
    }

    /// An answer Autopilot gives in his place: it never stands as his approval.
    pub async fn settle_waiting(self: Arc<Self>, said: AnswerWaiting) -> Result<SessionRecord, Refusal> {
        // Boxed: the answer's future is near a megabyte in a debug build, too much for a test thread's stack inline.
        Box::pin(self.settle_answer(said, Answerer::InHisPlace)).await
    }

    /// `answer_waiting`: route the answer by where the item came from.
    pub async fn settle_answer(
        self: Arc<Self>,
        said: AnswerWaiting,
        by: Answerer<'_>,
    ) -> Result<SessionRecord, Refusal> {
        // Boxed: the settling's future is near a megabyte in a debug build, and inline it overflows a test thread's stack.
        Box::pin(self.settle_answer_picking(said, by, &[], false)).await
    }

    /// `answer_waiting_parts`: the answer is parts picked across the item's pictures, and nothing else. The
    /// same settling as any answer, so the item goes the way a pick of a whole option sends it.
    pub async fn settle_parts(self: Arc<Self>, said: AnswerWaitingParts) -> Result<SessionRecord, Refusal> {
        if said.parts_picked.is_empty() {
            return Err(self.hosted_refusal(SESSION_WAITING_EMPTY, "an answer by parts needs at least one part"));
        }
        self.visit_kept(said.session_id.as_str()).await;
        let whole = AnswerWaiting { session_id: said.session_id, item_id: said.item_id, choice: None, text: None, mode: None, fixed: None, extras: Default::default() };
        Box::pin(self.settle_answer_picking(whole, Answerer::Him, &said.parts_picked, false)).await
    }

    /// His Approve or Ask for changes on an item `answer_items` routes through `answer_waiting`: a draft, a walk, or an
    /// agent item that asks for his approval. `approving` lets a walk carry words with its approval, which a walk
    /// item's own answer cannot say, since it has no options to pick.
    pub async fn settle_verdict(self: Arc<Self>, said: AnswerWaiting, approving: bool) -> Result<SessionRecord, Refusal> {
        Box::pin(self.settle_answer_picking(said, Answerer::Him, &[], approving)).await
    }

    /// The one settling of an answer: `parts` is what he picked across the pictures, empty for every answer but
    /// `answer_waiting_parts`. `walk_approved` is a walk approved with words, from [`Self::settle_verdict`].
    async fn settle_answer_picking(
        self: Arc<Self>,
        said: AnswerWaiting,
        by: Answerer<'_>,
        parts: &[ipc::PartPicked],
        walk_approved: bool,
    ) -> Result<SessionRecord, Refusal> {
        let id = said.session_id.as_str().to_string();
        // A slot wait is no listed item: Add and Wait are pressed on the record's `slot_wait`.
        if said.item_id == super::queueing::SLOT_CHOICE_ITEM {
            return self.slot_chosen(&id, said.choice).await;
        }
        let terminal = self.terminal_session(&id).await?.is_some();
        if terminal {
            self.terminal_ask_standing(&id).await;
        }
        // The lock is held for the reads and let go before anything is drawn.
        let (session, reads) = {
            let store = self.store().lock().await;
            let session = store
                .session(&id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows"))?;
            let reads = self.ledger_reads(&store, &session)?;
            (session, reads)
        };
        let item = self
            .ledger_waiting(&session, reads)
            .into_iter()
            .find(|one| one.id == said.item_id)
        .ok_or_else(|| self.settled_already())?;
        let _settling = self
            .hosts()
            .settling(&id, &item.id)
            .ok_or_else(|| self.settled_already())?;
        // His approval is his alone: an answer in his place would tell the agent "Approve" with the gate open.
        if item.approves && by == Answerer::InHisPlace {
            return Err(self.hosted_refusal(SESSION_WAITING_UNHELD, "an item that asks for his approval is answered by him"));
        }
        if said.fixed.is_some() && item.source != WaitingSource::Draft {
            return Err(self.hosted_refusal(FIXED_NOT_A_DRAFT, "fixed text is an answer to a draft only"));
        }
        let fixed = said.fixed.as_deref().map(str::trim).filter(|t| !t.is_empty());
        let nothing = said.choice.is_none()
            && parts.is_empty()
            && said.mode.is_none()
            && fixed.is_none()
            && said.text.as_deref().map_or(true, |t| t.trim().is_empty());
        if nothing && item.source != WaitingSource::Walk {
            return Err(self.hosted_refusal(
                SESSION_WAITING_EMPTY,
                "an answer needs a choice, words or a mode",
            ));
        }
        let words = said
            .text
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty());
        let picked = match said.choice {
            Some(at) => Some(
                item.options
                    .get(at as usize)
                    .map(|one| one.label.clone())
                    .ok_or_else(|| {
                        self.hosted_refusal(SESSION_WAITING_EMPTY, "that item has no such choice")
                    })?,
            ),
            None => None,
        };
        let mix = parts_line(&item, parts).map_err(|why| self.hosted_refusal(SESSION_WAITING_EMPTY, why))?;
        let line = said.mode.map(mode_line);
        // A pick with words says both: the words go with the pick, never in place of it. Parts picked come after.
        let both = match (picked.as_deref(), words) {
            (Some(pick), Some(words)) => Some(format!("{pick}\n{words}")),
            (Some(one), None) | (None, Some(one)) => Some(one.to_string()),
            (None, None) => None,
        };
        let both = match (both, mix.as_deref()) {
            (Some(said), Some(mix)) => Some(format!("{said}\n{mix}")),
            (None, Some(mix)) => Some(mix.to_string()),
            (both, None) => both,
        };
        let message = |body: String| SendSessionMessage {
            session_id: said.session_id.clone(),
            text: body,
            attachments: said.extras.attachments.clone(),
            mentions: said.extras.mentions.clone(),
            sketches: Vec::new(),
        };
        // The card routes answer through `answer_session_ask`, which enters its own; the rest are
        // a message to the agent, entered here once it is sent.
        let (source, fleet) = (item.source, Arc::clone(&self));
        let says = match (item.source, fixed, said.choice, words) {
            (WaitingSource::Draft, Some(_), ..) => "Approved with fixes".to_string(),
            (WaitingSource::Draft, None, Some(_), _) => "Approved".to_string(),
            (WaitingSource::Draft, None, None, Some(note)) => format!("Sent back: {note}"),
            (WaitingSource::Walk, ..) if walk_approved => "Approved".to_string(),
            _ => match (picked.as_deref().or(words).or(mix.as_deref().map(|_| "a mix of parts")), said.mode) {
            (Some(chosen), _) => format!("Answered: {chosen}"),
            (None, Some(ipc::WaitingMode::Best)) => "Answered: think it through".to_string(),
            (None, Some(ipc::WaitingMode::Quick)) => "Answered: get it done".to_string(),
            (None, None) => "Approved".to_string(),
            },
        };
        // His answer as its thread card shows it, kept once the Job has it. Not a permission: that is no ask.
        let how = match (item.source, fixed, picked.as_deref(), words) {
            (WaitingSource::Draft, Some(_), ..) | (WaitingSource::Draft, None, Some(_), _) => Some(ipc::AnswerHow::Approved),
            (WaitingSource::Draft, None, None, Some(_)) => Some(ipc::AnswerHow::AskedForChanges),
            (WaitingSource::Walk, ..) if walk_approved => Some(ipc::AnswerHow::Approved),
            (_, _, Some(APPROVE), _) if item.approves => Some(ipc::AnswerHow::Approved),
            (_, _, Some(ASK_FOR_CHANGES), _) if item.approves => Some(ipc::AnswerHow::AskedForChanges),
            (_, _, Some(_), _) => Some(ipc::AnswerHow::Picked),
            _ => Some(ipc::AnswerHow::Answered),
        }
        .filter(|_| by != Answerer::InHisPlace && item.source != WaitingSource::Permission);
        let by_job = match by {
            Answerer::Job(job) => Some(job.to_string()),
            _ => None,
        };
        let kept_answer = how.map(|how| {
            let pick = picked.clone().filter(|_| how == ipc::AnswerHow::Picked);
            (item.id.clone(), item.text.clone(), how, words.map(str::to_string), pick, item.artifact.clone(), said.extras.clone(), by_job.clone())
        });
        let keep_answer = |fleet: Arc<Self>, id: String| {
            let kept = kept_answer.clone();
            async move {
                if let Some((item, question, how, words, pick, artifact, extras, by_job)) = kept {
                    let answered = super::answers_kept::Answered {
                        words: words.as_deref(),
                        pick: pick.as_deref(),
                        artifact: artifact.as_deref(),
                        extras: &extras,
                        by_job: by_job.as_deref(),
                        ..super::answers_kept::Answered::to(&item, &question, how)
                    };
                    fleet.answer_kept(&id, answered).await;
                }
            }
        };
        let settled = match item.source {
            WaitingSource::AskCard | WaitingSource::Permission => {
                let asked = self.hosts().of(&id).state().asked.clone().ok_or_else(|| {
                    let why = if self.hosts().terminals().prompt_of(&id).is_some() {
                        "the terminal's own permission prompt is answered in the terminal"
                    } else {
                        "no card is open"
                    };
                    self.hosted_refusal(SESSION_WAITING_UNHELD, why)
                })?;
                let answer = if item.source == WaitingSource::AskCard {
                    let at = super::ask_cards::ask_item_at(&item.id);
                    match (picked.as_deref().or(words), asked.questions.get(at)) {
                        // One question of several: his pick is held, and the call is answered once every one has one.
                        (Some(_), Some(_)) if asked.questions.len() > 1 => {
                            let Some(answers) = self.question_picked(&id, &asked, at, picked.as_deref(), words) else {
                                keep_answer(Arc::clone(&self), id.clone()).await;
                                return self.published_hosted(&id).await;
                            };
                            AnswerSessionAsk {
                                session_id: said.session_id.clone(),
                                call: asked.call.clone(),
                                answer: CallAnswer::AllowOnce,
                                note: None,
                                answers,
                                folder: None,
                                kind: None,
                            }
                        }
                        (Some(chosen), Some(question)) => AnswerSessionAsk {
                            session_id: said.session_id.clone(),
                            call: asked.call.clone(),
                            answer: CallAnswer::AllowOnce,
                            note: picked.as_ref().and(words).map(str::to_string),
                            answers: vec![QuestionAnswer {
                                question: question.question.clone(),
                                chosen: vec![chosen.to_string()],
                            }],
                            folder: None,
                            kind: None,
                        },
                        _ => self.refusal_of(&said.session_id, &asked, line, None),
                    }
                } else {
                    match said.choice.and_then(|at| asked.offers.get(at as usize)) {
                        Some(offer) => AnswerSessionAsk {
                            session_id: said.session_id.clone(),
                            call: asked.call.clone(),
                            answer: offer.clone(),
                            note: None,
                            answers: Vec::new(),
                            // A word from Needs you carries no picker: an "always" is for the path itself.
                            folder: asked.reaches.clone(),
                            kind: asked.kind.clone(),
                        },
                        None => self.refusal_of(&said.session_id, &asked, line, words),
                    }
                };
                self.session_ask_answered(answer, by == Answerer::Him).await
            }
            WaitingSource::Walk => {
                let target = item.act.map(|act| act.target).unwrap_or_default();
                let body = if walk_approved || (words.is_none() && line.is_none()) {
                    // The address stays the first line alone, which is what reads the walk approved.
                    [Some(format!("Approved: {target}")), words.map(str::to_string)].into_iter().flatten().collect::<Vec<_>>().join("\n")
                } else {
                    reply(&item.text, both.as_deref(), line)
                };
                self.send_known(terminal.then_some(session), message(body)).await
            }
            WaitingSource::WindowAsk => {
                let answer = [both.as_deref(), line].into_iter().flatten().collect::<Vec<_>>().join("\n");
                if let Some(row) = item.id.strip_prefix(WINDOW_ASK_PREFIX) {
                    self.window_ask_answered(&id, row, answer.clone()).await;
                }
                let body = format!("Re: {}\n{answer}", item.text);
                self.send_known(terminal.then_some(session), message(body)).await
            }
            WaitingSource::Agent => {
                let mut body = reply(&item.text, both.as_deref(), line);
                if let Answerer::Job(job) = by {
                    let title = framed(|| self.started_title(job)).await;
                    body.push_str(&format!("\nJob \"{title}\" ({job}), {}, answered this, not the person.", self.answerer_said(job)));
                }
                body.push('\n');
                body.push_str(TAKEN_OFF);
                Arc::clone(&self).send_known(terminal.then_some(session), message(body)).await?;
                // An item with options, or one that asks for his approval, is a decision of his, filed once it is heard.
                if by == Answerer::Him && (!item.options.is_empty() || item.approves) {
                    let choice = picked.as_deref().or(item.approves.then_some(ASKED_FOR_CHANGES));
                    let at = self.now().as_str().to_string();
                    if let Some(choice) = choice {
                        self.feature_library().owner_decision_filed(Decided { job: &id, key: format!("item:{}:{at}", item.id), artifact: "", question: &item.text, choice, note: words, at: &at }).await;
                    }
                }
                // Delivered, so the item goes now: a failed send above leaves it standing.
                if item.approves && by != Answerer::InHisPlace && picked.as_deref() == Some(APPROVE) {
                    let approval = KeptApproval { item_id: item.id.clone(), text: item.text.clone(), at: self.clock().now().as_str().to_string(), raised_at: Some(item.since.as_str().to_string()) };
                    let dropped = self.drop_approved(&id, &approval).await;
                    // His own Approve is kept as it was. A Job's is kept as an answer too, with its mark.
                    if dropped.is_ok() && by_job.is_some() {
                        framed(|| keep_answer(Arc::clone(&fleet), id.clone())).await;
                        return framed(|| fleet.published_hosted(&id)).await;
                    }
                    return dropped;
                }
                self.drop_answered(&id, &item.id, None).await
            }
            // Read from the rows: the message is what clears it, so there is nothing to drop.
            WaitingSource::LapsedAsk => {
                let answer = [both.as_deref(), line].into_iter().flatten().collect::<Vec<_>>().join("\n");
                let mut body = super::lapsed_asks::answer_line(&item.text, &answer);
                if let Answerer::Job(job) = by {
                    let title = self.started_title(job).await;
                    body.push_str(&format!("\nJob \"{title}\" ({job}), {}, answered this, not the person.", self.answerer_said(job)));
                }
                self.send_known(terminal.then_some(session), message(body)).await
            }
            // Derived from `done_since`, never kept. His Yes ends the Job, a Job above it may say it too, and
            // Autopilot never does. His No, or his words alone, are a message to the Job, which is what takes the
            // claim back, so there is nothing to drop.
            WaitingSource::Done => match said.choice {
                Some(crate::done_claims::YES) if by == Answerer::InHisPlace => {
                    Err(self.hosted_refusal(SESSION_WAITING_UNHELD, "whether a Job met its goal is his to answer"))
                }
                Some(crate::done_claims::YES) => framed(|| Arc::clone(&self).done_claim_met(&id, &item.id)).await,
                Some(_) => self.send_known(terminal.then_some(session), message(crate::done_claims::not_met(words))).await,
                None => self.send_known(terminal.then_some(session), message(both.clone().unwrap_or_default())).await,
            },
            // A call a Fleet rule raised: his words are a message, and dismissing is what settles it.
            WaitingSource::FleetCall => {
                let body = both.clone().unwrap_or_default();
                self.send_known(terminal.then_some(session), message(body)).await
            }
            // The same, and a mode alone is an answer to a question.
            WaitingSource::Replied => {
                let body = [both.as_deref(), line].into_iter().flatten().collect::<Vec<_>>().join("\n");
                self.send_known(terminal.then_some(session), message(body)).await
            }
            WaitingSource::FirstMessage => Err(self.hosted_refusal(
                SESSION_WAITING_EMPTY,
                "the first message is settled by Start, from the Job's message box",
            )),
            WaitingSource::HeldChild => Err(self.hosted_refusal(SESSION_WAITING_EMPTY, HELD_CHILD_SETTLED_BY)),
            // Fleet's offer, never the agent's: there is nobody to answer, and an answer would wake it.
            WaitingSource::PreviewOffer => Err(self.hosted_refusal(
                SESSION_WAITING_EMPTY,
                "an offer to refresh the preview is pressed or skipped, not answered",
            )),
            WaitingSource::Plan => Err(self.hosted_refusal(
                SESSION_WAITING_EMPTY,
                "a plan is approved, or sent changes, from its own card",
            )),
            WaitingSource::Sketch => Err(self.hosted_refusal(
                SESSION_WAITING_EMPTY,
                "a sketch is approved, or sent back, from its own card",
            )),
            WaitingSource::Document => Err(self.hosted_refusal(
                SESSION_WAITING_EMPTY,
                "a document is approved, or sent back, from its own card",
            )),
            WaitingSource::Quiz => Err(self.hosted_refusal(
                SESSION_WAITING_EMPTY,
                "a round of a quiz is answered from its own card, with answer_quiz_round",
            )),
            WaitingSource::ReadyToTry => Err(self.hosted_refusal(
                SESSION_WAITING_EMPTY,
                "a Ready to try card is answered from its own card",
            )),
            // No Job's list holds one: it is answered with `answer_fleet_ask`.
            WaitingSource::FleetAsk => Err(self.hosted_refusal(SESSION_WAITING_EMPTY, "an ask of Fleet's own is answered in To review")),
            WaitingSource::CheckLeftovers => Err(self.hosted_refusal(
                SESSION_WAITING_EMPTY,
                "what the review tools left is waived, sent back or ruled on from its own card",
            )),
            WaitingSource::CheckAsk => Err(self.hosted_refusal(
                SESSION_WAITING_EMPTY,
                "review checks waiting for the owner's OK are run or skipped from their own ask",
            )),
            WaitingSource::Component => Err(self.hosted_refusal(
                SESSION_WAITING_EMPTY,
                "a proposed component is approved, or sent changes, from its page in the Design place",
            )),
            // The tab settles it as it was answered here; Fleet raised it for Bridge, so the agent is told nothing.
            WaitingSource::BrowserAsk => match said.choice {
                Some(choice) => self.browser_ask_settled(&id, &item.id, Some(choice)).await,
                None => Err(self.hosted_refusal(SESSION_WAITING_EMPTY, "a page's ask is answered with one of its options, not with words")),
            },
            WaitingSource::SlotChoice => self.slot_chosen(&id, said.choice).await,
            // Fleet's, so the agent is told nothing: Do it carries the act out, Skip records it skipped.
            WaitingSource::RuleAct => self.rule_act_chosen(&id, &item.id, said.choice).await,
            // Fleet's: his press allows or refuses the commands, and the agent is told which.
            WaitingSource::SecretCommands => framed(|| self.secret_commands_chosen(&id, &item.id, said.choice)).await,
            // Fleet's: his press runs the command or lets the write through, or refuses it, and the agent is told.
            WaitingSource::UatCommand | WaitingSource::UatWrite => framed(|| self.uat_ask_chosen(&id, &item.id, said.choice)).await,
            // Fleet's: his press says he signed the account in, or skips it, and the agent is told which.
            WaitingSource::AccountSignIn => framed(|| self.account_sign_in_chosen(&id, &item.id, said.choice)).await,
            // Fleet's, so his press is the whole answer: the Jobs it names are told, and words alone are refused.
            WaitingSource::JobConflict | WaitingSource::JobHeld => framed(|| self.job_ask_chosen(&id, &item.id, said.choice)).await,
            // Fleet's too: his choice is the pair's order, and both Jobs are told it.
            WaitingSource::ClashOrder => framed(|| self.clash_order_chosen(&id, &item.id, said.choice)).await,
            WaitingSource::TaskDone => framed(|| self.task_done_chosen(&id, &item.id, said.choice)).await,
            // Fleet's, so the agent is told nothing: Agree folds the sub project away, Not yet keeps it open.
            WaitingSource::GoalMet => self.goal_met_chosen(&id, &item.id, said.choice).await,
            // The close tells the agent; words alone are a message to it, as for a done.
            WaitingSource::Gate => match said.choice {
                Some(choice) => framed(|| self.gate_chosen(&id, &item.id, choice)).await,
                None => self.send_known(terminal.then_some(session), message(both.clone().unwrap_or_default())).await,
            },
            // Fleet raised it, so Ignore tells the agent nothing; Fix it, or his words, are a message.
            WaitingSource::WatchNotOurs => {
                let watch = item.act.as_ref().map(|act| act.target.clone()).unwrap_or_default();
                let body = match said.choice {
                    Some(crate::watches::IGNORE) => words.map(|words| reply(&item.text, Some(&format!("Ignore\n{words}")), line)),
                    Some(crate::watches::FIX_IT) => {
                        let kept = self.store().lock().await.watch_whole(&watch).map_err(|why| self.ledger_fault(why))?;
                        let mut fix = kept.as_ref().map(crate::watches::fix_it).ok_or_else(|| self.settled_already())?;
                        for more in [words, line].into_iter().flatten() {
                            fix.push('\n');
                            fix.push_str(more);
                        }
                        Some(fix)
                    }
                    Some(_) => return Err(self.hosted_refusal(SESSION_WAITING_EMPTY, "that item has no such choice")),
                    None => Some(reply(&item.text, words, line)),
                };
                if let Some(body) = body {
                    Arc::clone(&self).send_known(terminal.then_some(session), message(body)).await?;
                }
                self.drop_answered(&id, &item.id, None).await
            }
            WaitingSource::Delivery => framed(|| self.delivery_chosen(&id, said.choice)).await,
            WaitingSource::WordsAddress => self.words_address_chosen(&id, &item, picked.as_deref(), words).await,
            // Fleet's card: his press is the whole answer, and the Job is told nothing.
            WaitingSource::Handoff => {
                if by != Answerer::Him {
                    return Err(self.hosted_refusal(SESSION_WAITING_UNHELD, "whether a Job carries on in a new one is his to answer"));
                }
                let row = item.id.strip_prefix(HANDOFF_PREFIX).unwrap_or_default();
                let figures = self.handoff_figures(&id, row).await;
                let pick = said.choice.and_then(|choice| handoff_answers::pick_of(choice, &figures));
                let pick = pick.ok_or_else(|| self.hosted_refusal(SESSION_WAITING_EMPTY, "a handoff card is answered with one of its options"))?;
                self.handoff_answered(&id, row, pick).await
            }
            // Settled only once the message is sent, so a failed send leaves the draft standing.
            WaitingSource::Draft => {
                let row = item.id.strip_prefix(DRAFT_PREFIX).unwrap_or_default();
                // The item reads as the question Fleet words; the Job knows the draft by its title.
                let title = super::artifact_parts::fleet_question_of(&item.text).unwrap_or(&item.text);
                // A proposed workflow: Approve saves it and Dismiss drops it, before the Job is told. His notes
                // put the old change aside, and the Job proposes it afresh.
                let proposal = self.draft_change(&id, row).await.and_then(|change| match (said.choice, fixed, words) {
                    (Some(0), ..) => Some((change, drafting::approved(title, None), DraftHow::Approved, None)),
                    (Some(_), ..) => Some((change, drafting::withdrawn(title, None), DraftHow::Withdrawn, None)),
                    (None, None, Some(note)) => {
                        let body = [Some(drafting::workflow_sent_back(title, note).as_str()), line].into_iter().flatten().collect::<Vec<_>>().join("\n");
                        Some((change, body, DraftHow::SentBack, Some(note.to_string())))
                    }
                    (None, ..) => None,
                });
                if let Some((change, body, how, note)) = proposal {
                    return self.proposal_answered(&id, row, change, how, note, (terminal.then_some(session), message(body))).await;
                }
                // A draft whose newest revision is his Edit is approved as his words, so the Job applies them.
                let his = Box::pin(self.draft_his(&id, row)).await;
                let (body, how, kept) = match (fixed, said.choice, words) {
                    (Some(fixed), ..) => (drafting::fixed(title, fixed), DraftHow::Fixed, Some(fixed)),
                    (None, Some(_), words) => match his {
                        Some(his) => (drafting::approved_his(title, &his, words), DraftHow::Approved, words),
                        None => (Box::pin(self.draft_approved(&id, row, title, words)).await, DraftHow::Approved, words),
                    },
                    (None, None, Some(note)) => (drafting::sent_back(title, note), DraftHow::SentBack, Some(note)),
                    (None, None, None) => {
                        return Err(self.hosted_refusal(
                            SESSION_WAITING_EMPTY,
                            "a draft is approved, approved with fixed text, or sent back with a note",
                        ))
                    }
                };
                let body = [Some(body.as_str()), line].into_iter().flatten().collect::<Vec<_>>().join("\n");
                Arc::clone(&self).send_known(terminal.then_some(session), message(body)).await?;
                let row = item.id.strip_prefix(DRAFT_PREFIX).unwrap_or_default();
                self.draft_settled(&id, row, how, kept.map(str::to_string)).await
            }
        };
        // Kept once the Job has it, and served with the record this answers with.
        let settled = match settled {
            Ok(_) if kept_answer.is_some() => {
                keep_answer(Arc::clone(&fleet), id.clone()).await;
                fleet.published_hosted(&id).await
            }
            other => other,
        };
        if let (Ok(record), false) = (
            &settled,
            matches!(source, WaitingSource::AskCard | WaitingSource::Permission),
        ) {
            fleet.session_answered(record, says);
        }
        settled
    }

    /// `dismiss_waiting`: drop one item for good. **An item the agent stated is told so**: the session
    /// is sent `Owner removed "<item text>"`, with `: <reason>` after it where the person gave one, so
    /// the agent does not state it again for want of knowing. **A draft is withdrawn**: the session is
    /// sent `Withdrawn: <title>`, not to propose it again, and the row is settled `withdrawn` with the
    /// reason. **A walk, or a sentence read from the agent's reply, is told too**: the session is sent
    /// `Owner dismissed "<item text>"`. Any other item Fleet derived is only dropped.
    /// The message goes first, so a send that fails leaves the item standing to try again.
    pub async fn dismiss_waited(
        self: Arc<Self>,
        dismiss: DismissWaiting,
    ) -> Result<SessionRecord, Refusal> {
        let id = dismiss.session_id.as_str().to_string();
        let terminal = self.terminal_session(&id).await?;
        if terminal.is_some() {
            self.terminal_ask_standing(&id).await;
        }
        let item = self
            .waiting_now(&id)
            .await?
            .into_iter()
            .find(|one| one.id == dismiss.item_id)
            .ok_or_else(|| self.settled_already())?;
        if let Some(why) = super::needs_you::refused_dismissal(item.source) {
            return Err(self.hosted_refusal(SESSION_WAITING_EMPTY, why));
        }
        if dismiss.misread && item.source != WaitingSource::Replied {
            return Err(self.hosted_refusal(
                SESSION_WAITING_EMPTY,
                "only a question read from a reply is marked as not a question",
            ));
        }
        let _settling = self
            .hosts()
            .settling(&id, &item.id)
            .ok_or_else(|| self.settled_already())?;
        // Dismissed, the tab is told and the agent is not.
        if item.source == WaitingSource::BrowserAsk {
            return self.browser_ask_settled(&id, &item.id, None).await;
        }
        // The quiz ends with nothing answered; the Job is told, and the round is kept as dismissed.
        if item.source == WaitingSource::Quiz {
            self.quiz_round_dismissed(&id, &item.id).await?;
            return self.dismissal_closed(&id, &item, dismiss.reason.as_deref(), false).await;
        }
        // Settled with no answer, and the Job that asked is told so.
        if item.source == WaitingSource::JobHeld {
            return self.job_held_dismissed(&id, &item.id).await;
        }
        // The agent is told first, so a send that fails leaves the item standing to try again. "Not yet"
        // is the plan put away to keep talking.
        let told = match item.source {
            WaitingSource::Agent => Some(removed(&item.text, dismiss.reason.as_deref())),
            WaitingSource::Plan => Some(super::planning::NOT_YET_TOLD.to_string()),
            WaitingSource::Draft => Some(drafting::withdrawn(super::artifact_parts::fleet_question_of(&item.text).unwrap_or(&item.text), dismiss.reason.as_deref())),
            WaitingSource::Walk | WaitingSource::Sketch | WaitingSource::Document | WaitingSource::Replied if !dismiss.misread => {
                Some(dismissed_by_owner(&item.text))
            }
            _ => None,
        };
        if let Some(text) = told {
            let sent = SendSessionMessage {
                session_id: dismiss.session_id.clone(),
                text,
                attachments: Vec::new(),
                mentions: Vec::new(),
                sketches: Vec::new(),
            };
            Arc::clone(&self).send_known(terminal, sent).await?;
        }
        self.dismissal_closed(&id, &item, dismiss.reason.as_deref(), dismiss.misread).await
    }

    /// What the Job waits on him for now, as `dismiss_waiting` and `dismiss_items` read it.
    pub async fn waiting_now(&self, id: &str) -> Result<Vec<WaitingItem>, Refusal> {
        let store = self.store().lock().await;
        let session = store
            .session(id)
            .map_err(|why| self.ledger_fault(why))?
            .ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows"))?;
        let (record, held) = self.ledger_parts(&session, self.ledger_reads(&store, &session)?);
        Ok(super::sketching::answerable(record.waiting_for, held))
    }

    /// A dismissal, once the Job was told what it is told: the item is closed as his Dismiss closes it. Shared by
    /// `dismiss_waiting` and `dismiss_items`, which tell the Job differently.
    pub async fn dismissal_closed(
        self: &Arc<Self>,
        id: &str,
        item: &WaitingItem,
        reason: Option<&str>,
        misread: bool,
    ) -> Result<SessionRecord, Refusal> {
        let id = id.to_string();
        if item.source == WaitingSource::Plan {
            self.plan_set_aside(&id, &item.id).await?;
        }
        // Dismissing the one Ready to try row puts away the cards open now, each by its own id, so a card offered
        // later raises it again.
        if item.source == WaitingSource::ReadyToTry {
            let open: Vec<String> = self.ready_cards_of(&id).await.into_iter().filter(|card| card.state == ipc::ReadyState::Open).map(|card| card.id).collect();
            let record = {
                let mut store = self.store().lock().await;
                let session = store.session(&id).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows"))?;
                for card in &open {
                    store.dismiss_waiting(&id, card).map_err(|why| self.ledger_fault(why))?;
                }
                self.ledger_row(&store, &session)?
            };
            self.publish(ipc::Event::SessionChanged(record.clone()));
            return Ok(record);
        }
        let closed = self.closed_as_it_stood(item);
        // His Dismiss is his answer to an ask, kept for its thread card. Not a sentence that asked nothing, a
        // permission or a done.
        let no_ask = misread || matches!(item.source, WaitingSource::Permission | WaitingSource::Done);
        if !no_ask {
            let answered = super::answers_kept::Answered {
                words: reason,
                artifact: item.artifact.as_deref(),
                ..super::answers_kept::Answered::to(&item.id, &item.text, ipc::AnswerHow::Dismissed)
            };
            self.answer_kept(&id, answered).await;
        }
        // Dismissing an act a rule planned is Skip: it is recorded skipped, and the agent is told nothing.
        if item.source == WaitingSource::RuleAct {
            self.rule_act_skipped(&id, &item.id).await?;
        }
        // Dismissing the commands a secret runs is Refuse, and the agent is told.
        if item.source == WaitingSource::SecretCommands {
            self.secret_commands_skipped(&id, &item.id).await?;
        }
        // Dismissing a UAT session's ask is Refuse, and the agent is told.
        if matches!(item.source, WaitingSource::UatCommand | WaitingSource::UatWrite) {
            self.uat_ask_skipped(&id, &item.id).await?;
        }
        // Dismissing a test account's sign-in is Skip, and the agent is told.
        if item.source == WaitingSource::AccountSignIn {
            self.account_sign_in_skipped(&id, &item.id).await?;
        }
        // Settled on its row, as an answer settles it, so the thread says it was withdrawn.
        if item.source == WaitingSource::Draft {
            let row = item.id.strip_prefix(DRAFT_PREFIX).unwrap_or_default();
            if let Some(change) = self.draft_change(&id, row).await {
                // Already settled elsewhere is the same end, so that refusal is not the person's.
                let _ = self.proposal_dismissed(ipc::WorkflowChangeRef { change }).await;
            }
            let reason = reason.map(str::trim).filter(|why| !why.is_empty());
            self.store().lock().await.keep_closed_waiting(&id, &closed).map_err(|why| self.ledger_fault(why))?;
            return self.draft_settled(&id, row, DraftHow::Withdrawn, reason.map(str::to_string)).await;
        }
        // Dismissing the handoff card is Stay, and the Job is told nothing.
        if item.source == WaitingSource::Handoff {
            let row = item.id.strip_prefix(HANDOFF_PREFIX).unwrap_or_default();
            self.store().lock().await.keep_closed_waiting(&id, &closed).map_err(|why| self.ledger_fault(why))?;
            return self.handoff_answered(&id, row, ipc::HandoffPick::Stay).await;
        }
        // Not a question: the sentence is kept for good, so a near one is not raised again and the
        // trainer reads it as asking nothing.
        if misread {
            let now = self.clock().now().as_str().to_string();
            self.store().lock().await.keep_misread(&id, &item.text, &now).map_err(|why| self.ledger_fault(why))?;
        }
        if item.source == WaitingSource::Sketch {
            self.sketch_withdrawn_mark(&id, &item.id, false).await;
            self.parts_dismissed(&id, &item.id).await?;
        }
        // Dismissing the card of what the review tools left dismisses each finding on it, so a new one asks again.
        // The Job is told nothing.
        if let Some(card) = item.check_leftovers.as_ref().filter(|_| item.source == WaitingSource::CheckLeftovers) {
            self.check_card_dismissed(card).await;
        }
        self.drop_answered(&id, &item.id, Some(&closed)).await
    }

    /// The item as the closed list keeps it, whole, at the moment the person closes it.
    fn closed_as_it_stood(&self, item: &WaitingItem) -> KeptClosed {
        KeptClosed {
            approves: item.approves,
            item_id: item.id.clone(),
            text: item.text.clone(),
            source: source_name(item.source),
            act: item.act.as_ref().map(|act| (act_kind_text(act.kind).to_string(), act.target.clone())),
            options: item.options.iter().map(|option| option.label.clone()).collect(),
            pictures: pictures_kept(&item.options),
            artifact: item.artifact.clone().unwrap_or_default(),
            act_on: item.act.as_ref().and_then(|act| act.on.clone()).unwrap_or_default(),
            steps: item.steps.clone(),
            since: item.since.as_str().to_string(),
            closed_at: self.clock().now().as_str().to_string(),
            read: item.read.clone().unwrap_or_default(),
            about_jobs: item.about_jobs.iter().map(|job| job.as_str().to_string()).collect(),
            area: item.area.clone().unwrap_or_default(),
        }
    }

    /// `done_waiting`: the person did what an agent's item asked of him. **Closed as a dismissed one is**, and the
    /// job is sent one turn, `Done: <text>` and his note. The turn goes first, so a send that fails leaves the item
    /// standing to try again, and a paused job keeps it for its Resume as it keeps any turn.
    pub async fn done_waited(self: Arc<Self>, done: DoneWaiting) -> Result<SessionRecord, Refusal> {
        let id = done.session_id.as_str().to_string();
        let terminal = self.terminal_session(&id).await?;
        if terminal.is_some() {
            self.terminal_ask_standing(&id).await;
        }
        let item = {
            let store = self.store().lock().await;
            let session = store
                .session(&id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows"))?;
            self.ledger_row(&store, &session)?
                .waiting_for
                .into_iter()
                .find(|one| one.id == done.item_id)
                .ok_or_else(|| self.settled_already())?
        };
        if item.source != WaitingSource::Agent {
            return Err(self.hosted_refusal(SESSION_WAITING_EMPTY, "only a thing the agent asked him to do is marked done"));
        }
        let _settling = self.hosts().settling(&id, &item.id).ok_or_else(|| self.settled_already())?;
        let sent = SendSessionMessage {
            session_id: done.session_id.clone(),
            text: done_told(&item.text, done.note.as_deref()),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sketches: Vec::new(),
        };
        Arc::clone(&self).send_known(terminal, sent).await?;
        let closed = self.closed_as_it_stood(&item);
        self.drop_answered(&id, &item.id, Some(&closed)).await
    }

    /// `reopen_waiting`: let an item the person closed wait again. **The agent's own item goes back on
    /// its list as it was stated**, and the agent is told, so its next `waiting_for` keeps it. An item whose subject has ended is
    /// refused, as the record's `closed` says of it.
    pub async fn waiting_reopened(self: Arc<Self>, reopen: ReopenWaiting) -> Result<SessionRecord, Refusal> {
        let id = reopen.session_id.as_str().to_string();
        let terminal = self.terminal_session(&id).await?;
        if terminal.is_some() {
            self.terminal_ask_standing(&id).await;
        }
        let _settling = self.hosts().settling(&id, &reopen.item_id).ok_or_else(|| self.settled_already())?;
        let restore = {
            let store = self.store().lock().await;
            let session = store
                .session(&id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows"))?;
            let listed = self.ledger_row(&store, &session)?.closed;
            let Some(closed) = listed.iter().find(|one| one.item.id == reopen.item_id) else {
                return Err(Refusal::IllegalMove(WireError::raised(
                    SESSION_WAITING_UNHELD,
                    "nothing closed is kept under that item. It was reopened already, or never closed",
                    self.run_id(),
                )));
            };
            if closed.ended {
                return Err(self.hosted_refusal(
                    SESSION_WAITING_UNREOPENABLE,
                    "it would not wait again: what it stood for has ended",
                ));
            }
            let kept = store
                .closed_waiting(&id)
                .map_err(|why| self.ledger_fault(why))?
                .into_iter()
                .find(|one| one.item_id == reopen.item_id)
                .ok_or_else(|| self.settled_already())?;
            (closed.item.source == WaitingSource::Agent).then(|| KeptWaiting {
                approves: kept.approves,
                item_id: kept.item_id.clone(),
                text: kept.text,
                since: kept.since,
                act: kept.act,
                options: kept.options,
                pictures: kept.pictures,
                artifact: kept.artifact,
                act_on: kept.act_on,
                steps: kept.steps,
                read: kept.read,
                about_jobs: kept.about_jobs,
                area: kept.area,
            })
        };
        // The agent's next `waiting_for` replaces its whole list, so it is told, or the reopening is undone.
        // The message goes first, so a send that fails leaves the item closed to try again.
        if let Some(item) = &restore {
            let sent = SendSessionMessage {
                session_id: reopen.session_id.clone(),
                text: reopened(&item.text),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sketches: Vec::new(),
            };
            Arc::clone(&self).send_known(terminal, sent).await?;
        }
        let record = {
            let mut store = self.store().lock().await;
            let session = store
                .session(&id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows"))?;
            store
                .reopen_waiting(&id, &reopen.item_id, restore.as_ref())
                .map_err(|why| self.ledger_fault(why))?;
            self.ledger_row(&store, &session)?
        };
        self.publish(ipc::Event::SessionChanged(record.clone()));
        Ok(record)
    }

    /// `list_closed_waiting`: what the person closed from the Job's list, newest first.
    pub async fn closed_waiting_listed(
        &self,
        caller: Option<api::Caller>,
        named: Option<ipc::SessionId>,
    ) -> Result<ipc::ClosedWaitingList, Refusal> {
        let id = self.waiting_session(caller, named.as_ref())?;
        let store = self.store().lock().await;
        let session = store
            .session(&id)
            .map_err(|why| self.ledger_fault(why))?
            .ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows"))?;
        let closed = self.ledger_row(&store, &session)?.closed;
        Ok(ipc::ClosedWaitingList { session_id: ipc::SessionId::carried(&id), closed })
    }

    /// `confirm_waiting`: thumbs up on a question read from a reply. Its sentence is kept for good as one
    /// that asks, the item stays, and every read from then on carries it as confirmed. The agent is told
    /// nothing: the item was never its own.
    pub async fn confirm_waited(
        self: Arc<Self>,
        confirm: ConfirmWaiting,
    ) -> Result<SessionRecord, Refusal> {
        let id = confirm.session_id.as_str().to_string();
        if self.terminal_session(&id).await?.is_some() {
            self.terminal_ask_standing(&id).await;
        }
        let item = {
            let store = self.store().lock().await;
            let session = store
                .session(&id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows"))?;
            self.ledger_row(&store, &session)?
                .waiting_for
                .into_iter()
                .find(|one| one.id == confirm.item_id)
                .ok_or_else(|| self.settled_already())?
        };
        if item.source != WaitingSource::Replied {
            return Err(self.hosted_refusal(
                SESSION_WAITING_EMPTY,
                "only a question read from a reply is confirmed as one",
            ));
        }
        let _settling = self
            .hosts()
            .settling(&id, &item.id)
            .ok_or_else(|| self.settled_already())?;
        let now = self.clock().now().as_str().to_string();
        let record = {
            let mut store = self.store().lock().await;
            let session = store
                .session(&id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows"))?;
            store.keep_confirmed(&id, &item.text, &now).map_err(|why| self.ledger_fault(why))?;
            self.ledger_row(&store, &session)?
        };
        self.publish(ipc::Event::SessionChanged(record.clone()));
        Ok(record)
    }

    /// An item no longer waiting, or one another answer or removal is being delivered for.
    pub fn settled_already(&self) -> Refusal {
        Refusal::IllegalMove(WireError::raised(
            SESSION_WAITING_UNHELD,
            "nothing is waiting under that item. It was settled already, or the job stopped waiting",
            self.run_id(),
        ))
    }

    /// Take an agent item off the list for good and tell Bridge, once the person's word on it has been
    /// delivered. It does not refuse an item the agent has since restated away.
    async fn drop_answered(&self, id: &str, item_id: &str, closed: Option<&KeptClosed>) -> Result<SessionRecord, Refusal> {
        let record = {
            let mut store = self.store().lock().await;
            let session = store
                .session(id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows"))?;
            if let Some(closed) = closed {
                store.keep_closed_waiting(id, closed).map_err(|why| self.ledger_fault(why))?;
            }
            store
                .dismiss_waiting(id, item_id)
                .map_err(|why| self.ledger_fault(why))?;
            self.ledger_row(&store, &session)?
        };
        self.publish(ipc::Event::SessionChanged(record.clone()));
        Ok(record)
    }

    /// [`Self::drop_answered`] for his Approve of an item asking for it: the Approve is kept in the same
    /// write, so the row change that wakes the gate keeper never reads the item gone without it.
    async fn drop_approved(&self, id: &str, approval: &KeptApproval) -> Result<SessionRecord, Refusal> {
        let record = {
            let mut store = self.store().lock().await;
            let session = store
                .session(id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(SESSION_WAITING_UNNAMED, "a job Fleet knows"))?;
            store.approve_waiting(id, approval).map_err(|why| self.ledger_fault(why))?;
            self.ledger_row(&store, &session)?
        };
        self.publish(ipc::Event::SessionChanged(record.clone()));
        Ok(record)
    }

    /// A run the person made ended clean: take off the agent's `run` items for that command, so Bridge
    /// has none to settle. Whether any was taken off. **An item with steps stays**: its command is one
    /// step of several, and Bridge ticks that step where the run was pressed.
    pub async fn run_item_settled(&self, id: &str, command: &str) -> bool {
        let record = {
            let mut store = self.store().lock().await;
            let Ok(Some(session)) = store.session(id) else {
                return false;
            };
            let Ok(kept) = store.waiting_for(id) else {
                return false;
            };
            let items: Vec<String> = kept
                .into_iter()
                .filter(|one| {
                    matches!(&one.act, Some((kind, target))
                        if kind == "run" && target.trim() == command.trim())
                        && one.steps.is_empty()
                })
                .map(|one| one.item_id)
                .collect();
            if items.is_empty() || items.iter().any(|one| store.dismiss_waiting(id, one).is_err()) {
                return false;
            }
            let Ok(record) = self.ledger_row(&store, &session) else {
                return false;
            };
            record
        };
        self.publish(ipc::Event::SessionChanged(record));
        true
    }

    /// Skip a card, with what the person said or the mode line as the reason the agent reads.
    fn refusal_of(
        &self,
        session_id: &ipc::SessionId,
        asked: &CallInFlight,
        line: Option<&str>,
        words: Option<&str>,
    ) -> AnswerSessionAsk {
        AnswerSessionAsk {
            session_id: session_id.clone(),
            call: asked.call.clone(),
            answer: CallAnswer::Refuse,
            note: words.or(line).map(str::to_string),
            answers: Vec::new(),
            folder: None,
            kind: None,
        }
    }
}

/// What the agent is told when the person removes an item it stated: the item, and his reason where
/// he gave one.
fn removed(item: &str, reason: Option<&str>) -> String {
    match reason.map(str::trim).filter(|why| !why.is_empty()) {
        Some(why) => format!("Owner removed \"{item}\": {why}"),
        None => format!("Owner removed \"{item}\""),
    }
}

/// What the agent is sent when the person did what its item asked: the line, and his note under it.
fn done_told(item: &str, note: Option<&str>) -> String {
    match note.map(str::trim).filter(|note| !note.is_empty()) {
        Some(note) => format!("Done: {item}\n{note}"),
        None => format!("Done: {item}"),
    }
}

/// What the agent is told when the person reopens an item it stated, so its next `waiting_for` keeps it.
fn reopened(item: &str) -> String {
    format!("The owner reopened \"{item}\"; it is in your waiting_for list again, so keep it when you next call waiting_for.")
}

/// What the agent is told when the person puts away a walk or a question read from its reply.
fn dismissed_by_owner(item: &str) -> String {
    format!("Owner dismissed \"{item}\"")
}

/// The message an answer to an agent item is: the item, the answer, and the mode line.
/// What the agent is told of the parts he picked: one line to ask for a mix, then each part as its option's label
/// and the part's name. A pick of an option the item lacks, or of a part its picture lacks, is refused.
fn parts_line(item: &WaitingItem, picked: &[ipc::PartPicked]) -> Result<Option<String>, &'static str> {
    let mut lines = Vec::new();
    for one in picked {
        let option = item.options.get(one.option as usize).ok_or("that item has no such choice")?;
        let known = option.picture.as_ref().is_some_and(|picture| picture.parts.iter().any(|part| part.name == one.part));
        if !known {
            return Err("that choice has no picture with such a part");
        }
        lines.push(format!("{}: {}", option.label, one.part));
    }
    Ok((!lines.is_empty()).then(|| format!("Build a mix of these parts, each an option and a part of its picture:\n{}", lines.join("\n"))))
}

fn reply(item: &str, answer: Option<&str>, line: Option<&str>) -> String {
    let mut text = format!("Re: {item}");
    if let Some(answer) = answer {
        text.push('\n');
        text.push_str(answer);
    }
    if let Some(line) = line {
        text.push('\n');
        text.push_str(line);
    }
    text
}

/// The line that tells the agent to settle an item itself.
fn mode_line(mode: ipc::WaitingMode) -> &'static str {
    match mode {
        ipc::WaitingMode::Best => "Decide this yourself. Think it through and go with the best option.",
        ipc::WaitingMode::Quick => "Just get it done. Take the reasonable path, finish the work and land it. Skip the formalities.",
    }
}
