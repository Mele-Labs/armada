//! What Jobs proposed for the board, the commands pinned to it and the decisions the project waits on, as the board holds them,
//! and what his presses on them send. Fleet holds each proposal until he answers it; the board draws what Fleet last said.

use std::collections::HashMap;

use gpui::{App, AppContext as _, Context, Entity, Subscription, Task, Window};
use gpui_component::input::{InputEvent, InputState};
use ipc::{BoardChange, BoardProposal, BoardProposals, PinnedCommands, ProjectDecisions};

use super::board::{Asking, Board, Source};
use super::layout::{BlockKind, Layout};
use super::model::ProposedSettle;
use super::{mock, wire};

/// What Fleet refuses a run of a pinned command with until he confirms its line.
const UNCONFIRMED: &str = "fleet.pinned_command_unconfirmed";

/// What a press here sent, as the mock keeps it so a test can read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sent {
    Approve(String),
    Dismiss(String),
    RunPinned { id: String, confirmed: bool },
    Settle { id: String, outcome: String },
}

/// The field his outcome is typed in, under the decision it settles. What he types is kept under `keep` until it is sent.
pub(super) struct Settling {
    pub id: String,
    pub input: Entity<InputState>,
    pub keep: String,
    _sub: Subscription,
}

#[derive(Default)]
pub(super) struct Acts {
    pub proposals: Option<BoardProposals>,
    pub pinned: Option<PinnedCommands>,
    pub decisions: Option<ProjectDecisions>,
    /// Outcomes Jobs proposed for open decisions. Only the mock holds any: the wire does not carry them yet.
    pub settles: Vec<ProposedSettle>,
    pub show_settled: bool,
    pub settling: Option<Settling>,
    /// What the mock board was told to send.
    pub sent: Vec<Sent>,
    /// The project a mock board stands on, where it is not one the title bar offers.
    pub mock_project: Option<(String, String)>,
    tasks: HashMap<&'static str, Task<()>>,
}

impl Acts {
    /// The proposals held for `project`, oldest first.
    pub fn held(&self, project: &str) -> &[BoardProposal] {
        self.proposals.as_ref().filter(|read| read.project == project).map_or(&[], |read| &read.proposals)
    }
}

/// The board as a layout proposal would leave it, and the blocks it adds. **Where every block on the board keeps its place, the
/// board stands as it is and only the new blocks are added**; otherwise the board is drawn as proposed.
pub(super) fn with_layout(now: &Layout, proposed: &ipc::BoardLayout) -> (Layout, Vec<BlockKind>, bool) {
    let (proposed, _) = Layout::from_wire(proposed);
    let added: Vec<BlockKind> = proposed.blocks.iter().map(|one| one.kind).filter(|kind| now.block(*kind).is_none()).collect();
    let kept_in_place = now.blocks.iter().all(|one| proposed.block(one.kind) == Some(one));
    if kept_in_place {
        let mut shown = now.clone();
        shown.blocks.extend(proposed.blocks.iter().filter(|one| added.contains(&one.kind)).copied());
        (shown, added, false)
    } else {
        (proposed, added, true)
    }
}

impl Board {
    /// The board on screen with what Jobs proposed for it: the blocks each adds, and the proposal that moves the blocks he has,
    /// drawn with one bar over the board. While he edits the board, proposals are not drawn.
    pub(super) fn proposed_board(&mut self, project: &str) -> (Layout, Vec<(BlockKind, BoardProposal)>, Option<BoardProposal>) {
        let mut shown = self.layout(project).clone();
        let mut marked: Vec<(BlockKind, BoardProposal)> = Vec::new();
        let mut moves: Option<BoardProposal> = None;
        if self.edit {
            return (shown, marked, moves);
        }
        let held: Vec<BoardProposal> = self.acts.held(project).to_vec();
        if let Some(proposal) = held.iter().find(|one| matches!(one.change, BoardChange::Layout { .. })) {
            let BoardChange::Layout { layout } = &proposal.change else { unreachable!() };
            let (laid, added, moved) = with_layout(&shown, layout);
            shown = laid;
            marked.extend(added.into_iter().map(|kind| (kind, proposal.clone())));
            moves = moved.then(|| proposal.clone());
        }
        for proposal in &held {
            let BoardChange::Metric { recipe } = &proposal.change else { continue };
            let kind = BlockKind::metric(&recipe.id);
            if shown.block(kind).is_none() {
                shown.append_below(&[kind]);
            }
            marked.push((kind, proposal.clone()));
        }
        (shown, marked, moves)
    }

    // ---- reading -----------------------------------------------------------------------------

    /// Read the proposals, the pinned commands and the decisions of the project on screen.
    pub(super) fn read_acts(&mut self, cx: &mut Context<Self>) {
        self.read_proposals(cx);
        self.read_pinned(cx);
        self.read_decisions(cx);
    }

    pub(super) fn read_proposals(&mut self, cx: &mut Context<Self>) {
        let (Some(port), Some(project)) = (self.port(cx), self.project(cx)) else { return };
        let task = wire::proposals(port, &project.id, cx);
        self.acts.tasks.insert("proposals", cx.spawn(async move |this, cx| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| match answer {
                Ok(read) => this.take_proposals(read, cx),
                Err(why) => crate::log::Note::warn("the board's proposals were not read").field("why", why.said).emit(),
            });
        }));
    }

    fn read_pinned(&mut self, cx: &mut Context<Self>) {
        let (Some(port), Some(project)) = (self.port(cx), self.project(cx)) else { return };
        let task = wire::pinned(port, &project.id, cx);
        self.acts.tasks.insert("pinned", cx.spawn(async move |this, cx| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| match answer {
                Ok(read) if this.project(cx).is_some_and(|now| now.id == read.project) => {
                    this.acts.pinned = Some(read);
                    cx.notify();
                }
                Ok(_) => {}
                Err(why) => crate::log::Note::warn("the pinned commands were not read").field("why", why.said).emit(),
            });
        }));
    }

    fn read_decisions(&mut self, cx: &mut Context<Self>) {
        let (Some(port), Some(project)) = (self.port(cx), self.project(cx)) else { return };
        let task = wire::decisions(port, &project.id, cx);
        self.acts.tasks.insert("decisions", cx.spawn(async move |this, cx| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| match answer {
                Ok(read) => this.take_decisions(read, cx),
                Err(why) => crate::log::Note::warn("the decisions were not read").field("why", why.said).emit(),
            });
        }));
    }

    /// Fleet said what it holds for a project: the board draws it where it is the project on screen.
    pub(super) fn take_proposals(&mut self, read: BoardProposals, cx: &mut Context<Self>) {
        if self.project(cx).is_none_or(|now| now.id != read.project) || self.acts.proposals.as_ref() == Some(&read) {
            return;
        }
        self.acts.proposals = Some(read);
        self.proposals_changed(cx);
        cx.notify();
    }

    fn take_decisions(&mut self, read: ProjectDecisions, cx: &mut Context<Self>) {
        if self.project(cx).is_some_and(|now| now.id == read.project) {
            self.acts.decisions = Some(read);
            cx.notify();
        }
    }

    /// Each block a proposal adds is a stop of the keys, as every block is.
    fn proposals_changed(&mut self, cx: &mut Context<Self>) {
        let kinds: Vec<BlockKind> = self
            .acts
            .proposals
            .iter()
            .flat_map(|read| &read.proposals)
            .filter_map(|one| match &one.change {
                BoardChange::Metric { recipe } => Some(BlockKind::metric(&recipe.id)),
                _ => None,
            })
            .collect();
        self.focus_blocks(kinds, cx);
    }

    /// The Fleet connection holds a newer word on the project's proposals than the board draws.
    pub(super) fn follow_proposals(&mut self, cx: &mut Context<Self>) {
        let Source::Live(fleet) = &self.source else { return };
        let Some(project) = self.project(cx) else { return };
        if let Some(read) = fleet.read(cx).held().board_proposals.get(&project.id).cloned() {
            self.take_proposals(read, cx);
        }
    }

    // ---- Approve and Dismiss -------------------------------------------------------------------

    /// He answered a proposal: Fleet does what it asked, or forgets it, and the board reads what changed.
    pub(super) fn answer_proposal(&mut self, id: String, approve: bool, cx: &mut Context<Self>) {
        let Some(project) = self.project(cx) else { return };
        let held = format!("proposal:{id}");
        if !self.acting.insert(held.clone()) {
            return;
        }
        let Some(port) = self.port(cx) else {
            self.acting.remove(&held);
            if matches!(self.source, Source::Mock) {
                self.mock_answer(&project.id, id, approve, cx);
            }
            return;
        };
        let task = wire::answer_proposal(port, &project.id, &id, if approve { "approve" } else { "dismiss" }, cx);
        self.acts.tasks.insert("answer", cx.spawn(async move |this, cx| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| {
                this.acting.remove(&held);
                match answer {
                    Ok(read) => this.take_proposals(read, cx),
                    // Answered elsewhere, or by Pocket: what Fleet holds now is read again.
                    Err(why) if why.is("fleet.no_such_board_proposal") => this.read_proposals(cx),
                    Err(why) => why.tell(if approve { "The proposal was not approved" } else { "The proposal was not dismissed" }, cx),
                }
                if approve {
                    this.reread_layout(cx);
                    this.read_pinned(cx);
                    this.read_decisions(cx);
                    this.read_metrics(cx);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The mock Fleet does what the proposal asked: a pin is pinned and asks first, a layout is kept, an outcome settles.
    fn mock_answer(&mut self, project: &str, id: String, approve: bool, cx: &mut Context<Self>) {
        self.acts.sent.push(if approve { Sent::Approve(id.clone()) } else { Sent::Dismiss(id.clone()) });
        if let Some(settle) = self.acts.settles.iter().position(|one| one.id == id).map(|at| self.acts.settles.remove(at)) {
            if approve {
                self.mock_settle(&settle.decision, settle.outcome, "Cart cleanup");
            }
            cx.notify();
            return;
        }
        let Some(read) = self.acts.proposals.as_mut() else { return };
        let Some(at) = read.proposals.iter().position(|one| one.id == id) else { return };
        let proposal = read.proposals.remove(at);
        if approve {
            match proposal.change {
                BoardChange::PinnedCommand { command } => {
                    let pinned = self.acts.pinned.get_or_insert_with(|| PinnedCommands { project: project.to_string(), commands: Vec::new() });
                    pinned.commands.retain(|one| one.command.id != command.id);
                    pinned.commands.push(ipc::PinnedCommandShown { command, asks_first: true });
                }
                BoardChange::Layout { layout } => {
                    self.kept.insert(project.to_string(), layout.clone());
                    self.apply_kept(project, Some(layout), cx);
                }
                BoardChange::Metric { .. } => {}
            }
        }
        cx.notify();
    }

    fn mock_settle(&mut self, decision: &str, outcome: String, by: &str) {
        if let Some(one) = self.acts.decisions.as_mut().and_then(|read| read.decisions.iter_mut().find(|one| one.id == decision)) {
            one.outcome = Some(outcome);
            one.settled_by = Some(by.to_string());
            one.settled_at = Some(ipc::Instant::carried(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)));
        }
    }

    // ---- pinned commands ------------------------------------------------------------------------

    /// Run on a pin: one that asks first opens the confirm with its line, one he confirmed runs at once.
    pub(super) fn press_pinned(&mut self, id: String, asks_first: bool, cx: &mut Context<Self>) {
        if asks_first {
            self.ask_pinned(&id, cx);
        } else {
            self.run_pinned(id, false, cx);
        }
    }

    /// The confirm over the board, with the exact line the pin runs and where.
    fn ask_pinned(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(project) = self.project(cx) else { return };
        let Some(pin) = self.acts.pinned.iter().flat_map(|read| &read.commands).find(|one| one.command.id == id).map(|one| one.command.clone()) else { return };
        let repository = project.repository_name(&pin.repository).map(str::to_string).or_else(|| Some(pin.repository.clone()));
        self.ask(Asking { manifest: pin.repository, name: pin.title, repository, pinned: Some(pin.id), line: Some(pin.run) }, cx);
    }

    /// A pinned command goes to Fleet. `confirmed` is his yes to the line he was shown.
    pub(super) fn run_pinned(&mut self, id: String, confirmed: bool, cx: &mut Context<Self>) {
        let Some(project) = self.project(cx) else { return };
        let held = format!("pinned:{id}");
        let Some(port) = self.port(cx) else {
            if matches!(self.source, Source::Mock) {
                self.acts.sent.push(Sent::RunPinned { id: id.clone(), confirmed });
                if confirmed {
                    self.confirmed_pin(&id);
                }
                cx.notify();
            }
            return;
        };
        if !self.acting.insert(held.clone()) {
            return;
        }
        let task = wire::run_pinned(port, &project.id, &id, confirmed, cx);
        self.acts.tasks.insert("pinned-run", cx.spawn(async move |this, cx| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| {
                this.acting.remove(&held);
                match answer {
                    Ok(_) if confirmed => this.confirmed_pin(&id),
                    Ok(_) => {}
                    // The line changed since he confirmed it: he is asked again, with the line as it is now.
                    Err(why) if why.is(UNCONFIRMED) => {
                        this.read_pinned(cx);
                        this.ask_pinned(&id, cx);
                    }
                    Err(why) => why.tell("The command was not run", cx),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// He confirmed the line: the next press runs it.
    fn confirmed_pin(&mut self, id: &str) {
        if let Some(one) = self.acts.pinned.as_mut().and_then(|read| read.commands.iter_mut().find(|one| one.command.id == id)) {
            one.asks_first = false;
        }
    }

    // ---- decisions ----------------------------------------------------------------------------

    /// Show the settled decisions, or hide them again.
    pub(super) fn toggle_settled(&mut self, cx: &mut Context<Self>) {
        self.acts.show_settled = !self.acts.show_settled;
        cx.notify();
    }

    /// Settle on a decision: the field for his outcome opens under it, with what he typed there before, and takes the keys.
    pub(super) fn open_settle(&mut self, id: String, cx: &mut Context<Self>) {
        let (window, this) = (self.window(), cx.weak_entity());
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                let _ = this.update(cx, |board, cx| board.settle_field(id, window, cx));
            });
        });
    }

    pub(super) fn settle_field(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.project(cx) else { return };
        if self.acts.settling.as_ref().is_some_and(|one| one.id == id) {
            if let Some(one) = &self.acts.settling {
                one.input.update(cx, |input, cx| input.focus(window, cx));
            }
            return;
        }
        let keep = format!("project-decision:{}:{id}", project.id);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("The outcome"));
        if let Some(kept) = crate::drafts::kept(&keep, cx) {
            input.update(cx, |input, cx| input.set_value(kept, window, cx));
        }
        let held = keep.clone();
        let sub = cx.subscribe_in(&input, window, move |this, input, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => this.send_settle(window, cx),
            InputEvent::Change => {
                let words = input.read(cx).value().to_string();
                crate::drafts::keep(&held, &words, cx);
                cx.notify();
            }
            _ => {}
        });
        input.update(cx, |input, cx| input.focus(window, cx));
        self.acts.settling = Some(Settling { id, input, keep, _sub: sub });
        cx.notify();
    }

    /// Whether the field holds an outcome, which is all Settle asks of it.
    pub(super) fn settle_typed(&self, cx: &App) -> bool {
        self.acts.settling.as_ref().is_some_and(|one| !one.input.read(cx).value().trim().is_empty())
    }

    /// Esc or Cancel: the field goes, and what he typed stays kept for the next time.
    pub(super) fn cancel_settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.acts.settling.take().is_some() {
            window.focus(&self.root, cx);
            cx.notify();
        }
    }

    /// His outcome goes to Fleet, and the decision moves to the settled ones.
    pub(super) fn send_settle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.project(cx) else { return };
        let Some(outcome) = self.acts.settling.as_ref().map(|one| one.input.read(cx).value().trim().to_string()).filter(|words| !words.is_empty()) else { return };
        let Some(settling) = self.acts.settling.take() else { return };
        crate::drafts::clear(&settling.keep, cx);
        window.focus(&self.root, cx);
        let id = settling.id;
        let Some(port) = self.port(cx) else {
            if matches!(self.source, Source::Mock) {
                self.acts.sent.push(Sent::Settle { id: id.clone(), outcome: outcome.clone() });
                self.mock_settle(&id, outcome, "you");
            }
            cx.notify();
            return;
        };
        let task = wire::settle_decision(port, &project.id, &id, outcome, cx);
        self.acts.tasks.insert("settle", cx.spawn(async move |this, cx| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| match answer {
                Ok(read) => this.take_decisions(read, cx),
                Err(why) => why.tell("The decision was not settled", cx),
            });
        }));
        cx.notify();
    }

    // ---- the mock -----------------------------------------------------------------------------

    /// What the mock Fleet holds for the project on screen.
    pub(super) fn fill_mock_acts(&mut self, project: &str, cx: &mut Context<Self>) {
        self.acts.proposals = Some(mock::proposals(project));
        self.acts.pinned = Some(mock::pinned(project));
        self.acts.decisions = Some(mock::decisions(project));
        self.acts.settles = mock::settles(project);
        self.acts.settling = None;
        self.proposals_changed(cx);
    }
}
