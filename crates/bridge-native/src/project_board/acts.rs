//! What Jobs proposed for the board, the commands pinned to it and the decisions the project waits on, as the board holds them,
//! and what his presses on them send. Fleet holds each proposal until he answers it; the board draws what Fleet last said.

use std::collections::{BTreeMap, HashMap};

use gpui::{App, AppContext as _, Context, DismissEvent, Entity, Focusable as _, Subscription, Task, Window};
use gpui_component::input::{InputEvent, InputState};
use ipc::{BoardChange, BoardProposal, BoardProposals, PinnedAsks, PinnedCommand, PinnedCommandShown, PinnedCommands, PinnedPlace, ProjectDecisions};

use super::board::{Asking, Board, Source};
use super::layout::{BlockKind, Layout};
use super::wire::{PinAsks, PinRun};
use super::{mock, wire};
use crate::dropdown::{Dropdown, Entry, Picked};

/// The ids of a field's choices in its menu, by place: a pin offers no more.
const CHOICES: [&str; 12] = ["pin-choice-0", "pin-choice-1", "pin-choice-2", "pin-choice-3", "pin-choice-4", "pin-choice-5", "pin-choice-6", "pin-choice-7", "pin-choice-8", "pin-choice-9", "pin-choice-10", "pin-choice-11"];

/// What a field is called to a screen reader and a walk: `Variant of Deploy to QA`.
pub(super) fn choice_name(input: &ipc::PinnedInput, title: &str) -> String {
    format!("{} of {title}", input.label)
}

/// What a press here sent, as the mock keeps it so a test can read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sent {
    Approve(String),
    Dismiss(String),
    RunPinned { id: String, confirmed: bool, inputs: BTreeMap<String, String> },
    Settle { id: String, outcome: String },
}

/// The form under a pinned command that asks for values, open from its Run until it runs or he leaves it.
pub(super) struct Filling {
    pub id: String,
    pub title: String,
    pub fields: Vec<Field>,
    /// The choices of one field, open over the board, by the field's place.
    pub menu: Option<(usize, Entity<Dropdown>, Vec<Subscription>)>,
}

/// One input of the form: a field he types in, what he typed kept under `keep` until it is sent, or one of its choices.
pub(super) struct Field {
    pub input: ipc::PinnedInput,
    pub value: Value,
}

pub(super) enum Value {
    Typed { state: Entity<InputState>, keep: String, _sub: Subscription },
    Chosen(String),
}

impl Field {
    /// What it holds now, trimmed.
    pub fn value(&self, cx: &App) -> String {
        match &self.value {
            Value::Typed { state, .. } => state.read(cx).value().trim().to_string(),
            Value::Chosen(choice) => choice.clone(),
        }
    }
}

/// Whether a pin uses none of the parts a pin did not have at first, so Bridge asks with its line as it always did.
pub(super) fn plain(command: &PinnedCommand) -> bool {
    command.inputs.is_empty() && command.runs_in.is_none() && command.asks.is_none() && command.dry_run.is_none()
}

fn every_run(command: &PinnedCommand) -> bool {
    command.asks == Some(PinnedAsks::EveryRun)
}

/// Each input's value as a run would take it: what he gave, else its default.
fn with_defaults(command: &PinnedCommand, given: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    command.inputs.iter().filter_map(|input| given.get(&input.name).filter(|value| !value.is_empty()).or(input.default.as_ref()).map(|value| (input.name.clone(), value.clone()))).collect()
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
    pub show_settled: bool,
    pub settling: Option<Settling>,
    pub filling: Option<Filling>,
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

    /// The mock Fleet does what the proposal asked: a pin is pinned and asks first, a layout is kept, a decision is noted or
    /// settled.
    fn mock_answer(&mut self, project: &str, id: String, approve: bool, cx: &mut Context<Self>) {
        self.acts.sent.push(if approve { Sent::Approve(id.clone()) } else { Sent::Dismiss(id.clone()) });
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
                BoardChange::Note { decision } => {
                    if let Some(read) = self.acts.decisions.as_mut() {
                        read.decisions.push(decision);
                    }
                }
                BoardChange::Settle { decision, outcome } => self.mock_settle(&decision, outcome, &proposal.job_title),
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

    fn pin(&self, id: &str) -> Option<&PinnedCommandShown> {
        self.acts.pinned.iter().flat_map(|read| &read.commands).find(|one| one.command.id == id)
    }

    /// Run on a pin: one that asks for values opens its form, a plain one that asks first opens the confirm with its line,
    /// and any other goes to Fleet, which runs it or answers with what the confirm shows.
    pub(super) fn press_pinned(&mut self, id: String, asks_first: bool, cx: &mut Context<Self>) {
        let Some(command) = self.pin(&id).map(|one| one.command.clone()) else { return };
        if !command.inputs.is_empty() {
            self.open_fill(id, cx);
        } else if plain(&command) && asks_first {
            self.ask_pinned(id, BTreeMap::new(), PinAsks { line: Some(command.run), ..PinAsks::default() }, cx);
        } else {
            self.run_pinned(id, false, BTreeMap::new(), None, None, cx);
        }
    }

    /// The confirm over the board, with the exact line the pin runs, where, and what its dry run printed.
    fn ask_pinned(&mut self, id: String, inputs: BTreeMap<String, String>, asks: PinAsks, cx: &mut Context<Self>) {
        let Some(project) = self.project(cx) else { return };
        let Some(pin) = self.pin(&id).map(|one| one.command.clone()) else { return };
        let repository = project.repository_name(&pin.repository).map(str::to_string).or_else(|| Some(pin.repository.clone()));
        let place = match &pin.runs_in {
            Some(PinnedPlace::BranchCopy { branch_input }) => with_defaults(&pin, &inputs).get(branch_input).map(|branch| match &asks.commit {
                Some(commit) => format!("the copy of branch {branch} at {commit}"),
                None => format!("the copy of branch {branch}"),
            }),
            _ => None,
        };
        let line = asks.line.or(Some(pin.run));
        let commit = asks.commit;
        self.ask(Asking { manifest: pin.repository, name: pin.title, repository, pinned: Some(id), line, inputs, dry_run: asks.dry_run, place, commit }, cx);
    }

    /// A pinned command goes to Fleet with his values. `confirmed` is his yes to `line`, the line he was shown, at
    /// `commit`, the commit its branch copy was at.
    pub(super) fn run_pinned(&mut self, id: String, confirmed: bool, inputs: BTreeMap<String, String>, line: Option<String>, commit: Option<String>, cx: &mut Context<Self>) {
        let Some(project) = self.project(cx) else { return };
        let held = format!("pinned:{id}");
        let Some(port) = self.port(cx) else {
            if matches!(self.source, Source::Mock) {
                self.mock_run_pinned(id, confirmed, inputs, line, commit, cx);
            }
            return;
        };
        if !self.acting.insert(held.clone()) {
            return;
        }
        let every = self.pin(&id).is_some_and(|one| every_run(&one.command));
        let run = ipc::RunPinnedCommand { confirmed, inputs: inputs.clone(), line, commit };
        let task = wire::run_pinned(port, &project.id, &id, &run, cx);
        self.acts.tasks.insert("pinned-run", cx.spawn(async move |this, cx| {
            let answer = task.await;
            let _ = this.update(cx, |this, cx| {
                this.acting.remove(&held);
                match answer {
                    Ok(PinRun::Underway) if confirmed && !every => this.confirmed_pin(&id),
                    Ok(PinRun::Underway) => {}
                    // Fleet holds it for his yes: the confirm shows the line with his values in, as Fleet put them.
                    Ok(PinRun::Asks(asks)) => {
                        this.read_pinned(cx);
                        this.ask_pinned(id, inputs, asks, cx);
                    }
                    Err(why) => why.tell("The command was not run", cx),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The mock Fleet: a pin that asks, and has not had his yes to this line, answers with the line and its dry run.
    fn mock_run_pinned(&mut self, id: String, confirmed: bool, inputs: BTreeMap<String, String>, line: Option<String>, commit: Option<String>, cx: &mut Context<Self>) {
        let Some(shown) = self.pin(&id).cloned() else { return };
        let every = every_run(&shown.command);
        if !plain(&shown.command) {
            let values = with_defaults(&shown.command, &inputs);
            let filled = mock::filled(&shown.command.run, &values);
            let at = match &shown.command.runs_in {
                Some(PinnedPlace::BranchCopy { branch_input }) => values.get(branch_input).map(|branch| mock::commit(branch)),
                _ => None,
            };
            let said_yes = confirmed && (!every || line.as_deref() == Some(filled.as_str())) && (commit.is_none() || commit == at);
            if (every || shown.asks_first) && !said_yes {
                let dry_run = shown.command.dry_run.as_deref().map(|dry| mock::dry_run(&id, &mock::filled(dry, &values)));
                self.ask_pinned(id, inputs, PinAsks { line: Some(filled), commit: at, dry_run }, cx);
                return;
            }
        }
        self.acts.sent.push(Sent::RunPinned { id: id.clone(), confirmed, inputs });
        if confirmed && !every {
            self.confirmed_pin(&id);
        }
        cx.notify();
    }

    /// He confirmed the pin: the next press runs it.
    fn confirmed_pin(&mut self, id: &str) {
        if let Some(one) = self.acts.pinned.as_mut().and_then(|read| read.commands.iter_mut().find(|one| one.command.id == id)) {
            one.asks_first = false;
        }
    }

    /// Run on a pin that asks for values: its form opens under it, each field holding what he typed before or its default.
    fn open_fill(&mut self, id: String, cx: &mut Context<Self>) {
        let (window, this) = (self.window(), cx.weak_entity());
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                let _ = this.update(cx, |board, cx| board.fill_form(id, window, cx));
            });
        });
    }

    pub(super) fn fill_form(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.project(cx) else { return };
        if self.acts.filling.as_ref().is_some_and(|one| one.id == id) {
            self.focus_fill(false, window, cx);
            return;
        }
        let Some(command) = self.pin(&id).map(|one| one.command.clone()) else { return };
        let mut fields = Vec::new();
        for input in command.inputs {
            if !input.choices.is_empty() {
                let chosen = input.default.clone().filter(|default| input.choices.contains(default)).unwrap_or_else(|| input.choices[0].clone());
                fields.push(Field { input, value: Value::Chosen(chosen) });
                continue;
            }
            let keep = format!("project-pin:{}:{id}:{}", project.id, input.name);
            let state = cx.new(|cx| InputState::new(window, cx));
            if let Some(shown) = crate::drafts::kept(&keep, cx).or_else(|| input.default.clone()) {
                state.update(cx, |state, cx| state.set_value(shown, window, cx));
            }
            let held = keep.clone();
            let sub = cx.subscribe_in(&state, window, move |this, state, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => this.send_fill(window, cx),
                InputEvent::Change => {
                    let words = state.read(cx).value().to_string();
                    crate::drafts::keep(&held, &words, cx);
                    cx.notify();
                }
                _ => {}
            });
            fields.push(Field { input, value: Value::Typed { state, keep, _sub: sub } });
        }
        self.acts.filling = Some(Filling { id, title: command.title, fields, menu: None });
        self.focus_fill(false, window, cx);
        cx.notify();
    }

    /// The keys on the form's first field he types in, or with `empty`, the first that still needs a value.
    fn focus_fill(&mut self, empty: bool, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.acts.filling.iter().flat_map(|one| &one.fields).find_map(|field| match &field.value {
            Value::Typed { state, .. } if !empty || (field.value(cx).is_empty() && field.input.default.is_none()) => Some(state.clone()),
            _ => None,
        });
        if let Some(state) = first {
            state.update(cx, |state, cx| state.focus(window, cx));
        }
    }

    /// Whether every field holds a value or has a default to take, which is all Run asks of the form.
    pub(super) fn fill_ready(&self, cx: &App) -> bool {
        self.acts.filling.as_ref().is_some_and(|one| one.fields.iter().all(|field| !field.value(cx).is_empty() || field.input.default.is_some()))
    }

    /// Esc or Cancel: the form goes, and what he typed stays kept for the next time.
    pub(super) fn cancel_fill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.acts.filling.take().is_some() {
            window.focus(&self.root, cx);
            cx.notify();
        }
    }

    /// Run in the form: his values go to Fleet, which runs the pin or answers with what the confirm shows. Pressed
    /// before every field has a value, the keys go to the first that has none.
    pub(super) fn send_fill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.fill_ready(cx) {
            self.focus_fill(true, window, cx);
            return;
        }
        let Some(filling) = self.acts.filling.take() else { return };
        let mut inputs = BTreeMap::new();
        for field in &filling.fields {
            let value = field.value(cx);
            if !value.is_empty() {
                inputs.insert(field.input.name.clone(), value);
            }
            if let Value::Typed { keep, .. } = &field.value {
                crate::drafts::clear(keep, cx);
            }
        }
        window.focus(&self.root, cx);
        self.run_pinned(filling.id, false, inputs, None, None, cx);
        cx.notify();
    }

    /// The choices of the form's field at `at`, as a menu under it, the one it holds ticked.
    pub(super) fn open_choices(&mut self, at: usize, from_keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(filling) = self.acts.filling.as_ref() else { return };
        let Some(field) = filling.fields.get(at) else { return };
        let held = field.value(cx);
        let name = choice_name(&field.input, &filling.title);
        let place = crate::settings::view::bounds_of(window, cx, gpui::Role::ComboBox, &name).map(|bounds| bounds.bottom_left()).unwrap_or_default();
        let entries: Vec<Entry> = field.input.choices.iter().zip(CHOICES).map(|(choice, id)| Entry::Choice { id, label: choice.clone().into(), on: *choice == held }).collect();
        let menu = cx.new(|cx| Dropdown::new(name, entries, place, gpui::Anchor::TopLeft, from_keys, cx));
        let picked = cx.subscribe_in(&menu, window, move |this, _, picked: &Picked, _, cx| {
            let Picked::Entry { id, .. } = picked;
            let Some(n) = CHOICES.iter().position(|one| one == id) else { return };
            if let Some(field) = this.acts.filling.as_mut().and_then(|one| one.fields.get_mut(at)) {
                if let Some(choice) = field.input.choices.get(n) {
                    field.value = Value::Chosen(choice.clone());
                }
            }
            cx.notify();
        });
        let back = window.focused(cx);
        let shut = cx.subscribe_in(&menu, window, move |this, _, _: &DismissEvent, window, cx| {
            if let Some(one) = this.acts.filling.as_mut() {
                one.menu = None;
            }
            if let Some(back) = &back {
                window.focus(back, cx);
            }
            cx.notify();
        });
        let keys = menu.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        if let Some(one) = self.acts.filling.as_mut() {
            one.menu = Some((at, menu, vec![picked, shut]));
        }
        cx.notify();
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
        self.acts.settling = None;
        self.acts.filling = None;
        self.proposals_changed(cx);
    }
}
