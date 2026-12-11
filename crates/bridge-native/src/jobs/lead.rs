//! A lead: a Job the first mate started for one goal, split into phases with Jobs doing each. Its row in the list names the phase
//! it is on; pressed, it opens where a Job opens, as the first mate does: its talk in the middle with a box to tell it anything,
//! and its phases on the right. A lead is a Job, so what he says there wins, and the lead tells the first mate. Picked 3 Dec 2026.
//!
//! A lead is the Job that coordinates an open sub project (`SubProject.orchestrator`), which the first mate starts with a goal
//! (`start_lead`). Its phases are its plan's groups, each with its tasks; its talk is its thread. A walk's lead is
//! [`MockLeads`]'.

use gpui::{px, AnyElement};
use gpui_component::input::{Textarea, TextareaState};

use super::*;
use crate::titlebar::parts::{glyph, kbd, tip};

/// Where a phase, or a Job in it, stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Landed,
    Building,
    /// Starts once the one before it lands.
    Next,
    /// Waits on something he named, in its words.
    Held,
}

impl Step {
    fn glyph(self) -> &'static str {
        match self {
            Step::Landed => "check",
            Step::Building => "loader-circle",
            Step::Next => "clock",
            Step::Held => "lock",
        }
    }

    fn hue(self) -> crate::look::Token {
        match self {
            Step::Landed => token::STATUS_COMPLETED_SUCCESS,
            Step::Building => token::STATUS_RUNNING,
            Step::Next | Step::Held => token::STATUS_HANDED_IN,
        }
    }

    fn words(self) -> &'static str {
        match self {
            Step::Landed => "landed",
            Step::Building => "building",
            Step::Next => "next",
            Step::Held => "held",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Phase {
    pub name: String,
    pub step: Step,
    /// What a held phase waits on, in place of its step's word.
    pub after: Option<String>,
    /// Its Jobs, by title.
    pub jobs: Vec<(String, Step)>,
}

/// A lead as drawn: its goal, its phases and its talk, with a walk's one reply and the Job it starts.
#[derive(Clone, Debug)]
pub(crate) struct LeadNow {
    /// The goal, one line under its name.
    pub goal: String,
    pub phases: Vec<Phase>,
    /// Its talk, oldest first: whether he said it, and the words.
    pub talk: Vec<(bool, String)>,
    /// What it answers the next thing he says, on mock data, and the Job that starts building for it.
    pub reply: String,
    pub starts: Option<String>,
}

/// A walk's leads, by their Job's id.
#[derive(Clone, Default)]
pub(crate) struct MockLeads(pub HashMap<String, LeadNow>);

impl gpui::Global for MockLeads {}

/// The lead a Job is, where it is one: a walk's, else the open sub project it coordinates, with its plan's groups as phases.
fn lead(list: &JobsList, id: &str, cx: &App) -> Option<LeadNow> {
    if let Some(mock) = cx.try_global::<MockLeads>() {
        return mock.0.get(id).cloned();
    }
    let sub = list.leads.subs.iter().find(|sub| sub.ended_at.is_none() && sub.orchestrator.as_ref().is_some_and(|one| one.as_str() == id))?;
    let groups = list.record(id).and_then(|record| record.plan.as_ref()).map(|plan| plan.groups.as_slice()).unwrap_or_default();
    Some(LeadNow { goal: sub.goal.clone(), phases: groups.iter().map(phase).collect(), talk: Vec::new(), reply: String::new(), starts: None })
}

/// Where a task stands, as a phase's line draws it.
fn step_of(task: ipc::PlanTaskState) -> Step {
    match task {
        ipc::PlanTaskState::Done => Step::Landed,
        ipc::PlanTaskState::Working | ipc::PlanTaskState::HandedIn => Step::Building,
        ipc::PlanTaskState::Open | ipc::PlanTaskState::Failed => Step::Next,
    }
}

/// A plan group as a phase: landed once its pull request merged, its gate closed or every task is done; building while a task
/// is worked; next otherwise.
fn phase(group: &ipc::SessionPlanGroup) -> Phase {
    let merged = group.lands_in.pull_request.as_ref().is_some_and(|pr| pr.state == ipc::PlanLandsInState::Merged);
    let jobs: Vec<(String, Step)> = group.tasks.iter().map(|task| (task.text.clone(), step_of(task.state))).collect();
    let step = if merged || group.gate_closed.is_some() || (!jobs.is_empty() && jobs.iter().all(|(_, step)| *step == Step::Landed)) {
        Step::Landed
    } else if jobs.iter().any(|(_, step)| *step == Step::Building) {
        Step::Building
    } else {
        Step::Next
    };
    Phase { name: group.title.clone(), step, after: None, jobs }
}

/// Whether the Job is a lead.
pub(crate) fn is_lead(list: &JobsList, id: &str, cx: &App) -> bool {
    lead(list, id, cx).is_some()
}

/// The phase a lead is on: the first building, else the first not landed; a lead with no plan yet is on its goal. None for a
/// Job that is no lead.
pub(crate) fn phase_of(list: &JobsList, id: &str, cx: &App) -> Option<SharedString> {
    let phases = &lead(list, id, cx)?.phases;
    if phases.is_empty() {
        return Some("Planning".into());
    }
    let on = phases.iter().find(|phase| phase.step == Step::Building).or_else(|| phases.iter().find(|phase| phase.step != Step::Landed))?;
    Some(on.name.clone().into())
}

/// The lead's glyph and its phase, drawn on its row in place of its state.
pub(crate) fn row_mark(list: &JobsList, id: &SharedString, look: &Look, cx: &App) -> Option<(AnyElement, AnyElement)> {
    let phase = phase_of(list, id, cx)?;
    let said: SharedString = format!("Lead, on {phase}").into();
    let mark = labelled(
        div().id(SharedString::from(format!("lead-{id}"))).flex_none().child(glyph("layers", look.length(token::SPACE_4), look.color(token::ACCENT))).tooltip(tip(said.clone())),
        Role::Image,
        said,
    )
    .into_any_element();
    let words = div().flex_none().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_MUTED)).child(phase).into_any_element();
    Some((mark, words))
}

pub(crate) struct LeadView {
    list: gpui::WeakEntity<JobsList>,
    pub(super) id: SharedString,
    title: SharedString,
    focus: FocusHandle,
    talk: Entity<TextareaState>,
    /// What he said here and what it answered, on mock data, which a live Fleet holds itself.
    said: Vec<(bool, String)>,
    refused: Option<SharedString>,
    _subs: Vec<Subscription>,
}

impl LeadView {
    pub(super) fn new(list: &Entity<JobsList>, id: SharedString, title: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let key = format!("lead:talk:{id}");
        let talk = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 6).submit_on_enter(true).placeholder("Tell the lead"));
        if let Some(kept) = crate::drafts::kept(&key, cx) {
            talk.update(cx, |input, cx| input.set_value(kept, window, cx));
        }
        let says = cx.subscribe_in(&talk, window, move |this, state, event: &InputEvent, window, cx| match event {
            InputEvent::Change => crate::drafts::keep(&key, state.read(cx).value().as_ref(), cx),
            InputEvent::PressEnter { secondary: false, .. } => this.say(window, cx),
            _ => {}
        });
        LeadView { list: list.downgrade(), id, title, focus: cx.focus_handle(), talk, said: Vec::new(), refused: None, _subs: vec![says] }
    }

    pub(super) fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    /// ↵ in the box: his words go to the lead. On mock data it answers with its one reply.
    fn say(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let words = self.talk.read(cx).value().trim().to_string();
        if words.is_empty() {
            return;
        }
        self.talk.update(cx, |input, cx| input.set_value(String::new(), window, cx));
        crate::drafts::keep(&format!("lead:talk:{}", self.id), "", cx);
        let Some(list) = self.list.upgrade() else { return };
        let Some(port) = list.read(cx).port(cx) else {
            self.said.push((true, words));
            if let Some(reply) = lead(list.read(cx), &self.id, cx).map(|lead| lead.reply.clone()).filter(|_| self.said.len() == 1) {
                self.said.push((false, reply));
            }
            cx.notify();
            return;
        };
        let message = ipc::SendSessionMessage { session_id: ipc::SessionId::carried(self.id.to_string()), text: words, attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() };
        let Ok(body) = ipc::encode(&ipc::SendSessionMessageBody { message, aim: None, on_screen: None }) else { return };
        let sent = cx.background_executor().spawn(super::first_mate::post(port, "/sessions/message", body));
        cx.spawn(async move |this, cx| {
            let refused = sent.await.err();
            let _ = this.update(cx, |this, cx| {
                this.refused = refused.map(SharedString::from);
                cx.notify();
            });
        })
        .detach();
    }

    /// Its thread's words between him and it, oldest first.
    fn thread(&self, cx: &App) -> Vec<(bool, String)> {
        let Some(fleet) = self.list.upgrade().and_then(|list| list.read(cx).fleet()) else { return Vec::new() };
        let held = fleet.read(cx).held();
        let Some(thread) = held.threads.get(self.id.as_ref()) else { return Vec::new() };
        thread
            .items
            .iter()
            .filter_map(|item| match item {
                ipc::ThreadItem::Row { row: ipc::SessionRow::Message { from: ipc::SessionVoice::You, text, .. } } => Some((true, text.clone())),
                ipc::ThreadItem::Row { row: ipc::SessionRow::Message { from: ipc::SessionVoice::Agent, text, .. } } => Some((false, text.clone())),
                _ => None,
            })
            .collect()
    }

    /// Esc leaves the box for the view, and the view for the list.
    fn key(&mut self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key != "escape" {
            return;
        }
        if self.talk.read(cx).focus_handle(cx).is_focused(window) {
            self.focus.focus(window, cx);
        } else if let Some(list) = self.list.upgrade() {
            list.update(cx, |list, cx| {
                list.close_job(cx);
                let keys = list.focus_handle().clone();
                window.focus(&keys, cx);
            });
        }
        cx.stop_propagation();
    }

    fn render_rail(&self, phases: Vec<Phase>, look: &Look) -> impl IntoElement {
        let line = |id: SharedString, name: String, step: Step, words: String, strong: bool| {
            let said: SharedString = format!("{name}, {words}").into();
            labelled(
                div()
                    .id(id)
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .py(px(3.))
                    .child(glyph(step.glyph(), look.length(if strong { token::SPACE_4 } else { token::SPACE_3 }), look.color(step.hue())))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .when(strong, |name| name.font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)))
                            .when(!strong, |name| name.text_color(look.color(token::FG_MUTED)))
                            .child(name),
                    )
                    .child(div().flex_none().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(words)),
                Role::ListItem,
                said,
            )
        };
        labelled(
            div()
                .id("lead-rail")
                .flex_none()
                .w(look.length(token::SPACE_12) * 5.)
                .h_full()
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_2))
                .border_l(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_XS))
                .child(div().mt(look.length(token::SPACE_3)).mb(look.length(token::SPACE_1)).text_size(look.length(token::TEXT_2XS)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_MUTED)).child("Phases"))
                .children(phases.into_iter().enumerate().map(|(at, phase)| {
                    let words = phase.after.clone().unwrap_or_else(|| phase.step.words().to_string());
                    div()
                        .flex()
                        .flex_col()
                        .py(look.length(token::SPACE_2))
                        .border_t(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(token::BORDER_SUBTLE))
                        .child(line(format!("lead-phase-{at}").into(), phase.name.clone(), phase.step, words, true))
                        .child(div().pl(look.length(token::SPACE_6)).children(phase.jobs.into_iter().enumerate().map(|(job, (name, step))| line(format!("lead-job-{at}-{job}").into(), name, step, step.words().to_string(), false))))
                })),
            Role::Region,
            "Phases",
        )
    }
}

impl Render for LeadView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        let Some(list) = self.list.upgrade() else { return div().into_any_element() };
        let Some(lead) = lead(list.read(cx), &self.id, cx) else { return div().into_any_element() };
        let said: Vec<(bool, String)> = lead.talk.iter().cloned().chain(self.thread(cx)).chain(self.said.iter().cloned()).collect();
        let bubble = |mine: bool, words: String| {
            div()
                .max_w(gpui::relative(0.78))
                .px(look.length(token::SPACE_3))
                .py(px(6.))
                .rounded(look.length(token::RADIUS_LG))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .when(mine, |one| one.self_end().bg(look.color(token::ACCENT_MUTED)))
                .when(!mine, |one| one.self_start().bg(look.color(token::BG_OVERLAY)))
                .child(words)
        };
        let head = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .child(glyph("layers", look.length(token::TEXT_LG), look.color(token::ACCENT)))
                    .child(div().text_size(look.length(token::TEXT_LG)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(self.title.clone())),
            )
            .child(div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(lead.goal.clone()));
        let talk_box = labelled(
            div()
                .id("lead-talk-box")
                .key_context(crate::keymap::TEXT_BOX)
                .flex()
                .items_end()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_SM))
                .child(div().flex_1().min_w_0().child(Textarea::new(&self.talk).appearance(false).aria_label("Tell the lead")))
                .child(kbd("↵", &look)),
            Role::TextInput,
            "Tell the lead",
        );
        // On mock data the lead does what it answered: the Job it names starts building.
        let mut phases = lead.phases.clone();
        if self.said.len() > 1 {
            for job in phases.iter_mut().flat_map(|phase| phase.jobs.iter_mut()).filter(|(name, _)| lead.starts.as_deref() == Some(name.as_str())) {
                job.1 = Step::Building;
            }
        }
        let rail = self.render_rail(phases, &look);
        labelled(
            div()
                .id("lead")
                .key_context("lead")
                .track_focus(&self.focus)
                .on_key_down(cx.listener(Self::key))
                .size_full()
                .flex()
                .overflow_hidden()
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_BASE))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_4))
                        .px(look.length(token::SPACE_6))
                        .py(look.length(token::SPACE_4))
                        .child(head)
                        .child(
                            labelled(
                                div()
                                    .id("lead-talk")
                                    .flex_1()
                                    .min_h_0()
                                    .flex()
                                    .flex_col()
                                    .gap(look.length(token::SPACE_2))
                                    .overflow_y_scroll()
                                    .children(said.into_iter().map(|(mine, words)| bubble(mine, words))),
                                Role::List,
                                "Talk with the lead",
                            ),
                        )
                        .children(self.refused.clone().map(|why| div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::STATUS_COMPLETED_FAILED)).child(why)))
                        .child(div().flex_none().child(talk_box)),
                )
                .child(rail),
            Role::Region,
            self.title.clone(),
        )
        .into_any_element()
    }
}

impl JobsList {
    /// The open Job's lead view, where the open Job is a lead: made the first time it opens, kept while it stays open.
    pub(crate) fn lead_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Entity<LeadView>> {
        let id = self.opened.clone().filter(|id| is_lead(self, id, cx))?;
        if let Some(view) = self.lead.as_ref().filter(|view| view.read(cx).id == id) {
            return Some(view.clone());
        }
        let title: SharedString = self.record(&id).map(|job| titled(job.title.as_deref())).unwrap_or_else(|| id.to_string()).into();
        let me = cx.entity();
        let view = cx.new(|cx| LeadView::new(&me, id, title, window, cx));
        let keys = view.read(cx).focus().clone();
        window.focus(&keys, cx);
        self.lead = Some(view.clone());
        Some(view)
    }
}

/// The walk's lead, for scenario `leads`, and nothing for any other.
pub(crate) fn begin_mock(scenario: &str, cx: &mut App) {
    if scenario != "leads" {
        if cx.has_global::<MockLeads>() {
            cx.remove_global::<MockLeads>();
        }
        return;
    }
    let pocket = LeadNow {
        goal: "Phones keep working offline and catch up when back.".into(),
        phases: vec![
            Phase { name: "Sync model".into(), step: Step::Landed, after: None, jobs: Vec::new() },
            Phase {
                name: "Offline queue".into(),
                step: Step::Building,
                after: None,
                jobs: vec![("Queue store".into(), Step::Building), ("Replay on reconnect".into(), Step::Building), ("Queue limits".into(), Step::Next)],
            },
            Phase { name: "Push relay".into(), step: Step::Held, after: Some("after #4270".into()), jobs: Vec::new() },
        ],
        talk: vec![
            (true, "Hold Push relay until Home shows leads lands.".into()),
            (false, "Held. Push relay starts once #4270 merges. I told the first mate.".into()),
        ],
        reply: "Queue limits starts now, beside Replay on reconnect. I told the first mate.".into(),
        starts: Some("Queue limits".into()),
    };
    cx.set_global(MockLeads(HashMap::from([(crate::data_source::get().lead().to_string(), pocket)])));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(tasks: &str, closed: bool) -> ipc::SessionPlanGroup {
        let mut group: ipc::SessionPlanGroup = ipc::decode("SessionPlanGroup", format!(r#"{{"id":"g","title":"Offline queue","agent":"general-purpose","paths":[],"tasks":[{tasks}]}}"#).as_bytes()).expect("a group");
        if closed {
            group.gate_closed = Some(ipc::decode("GateClose", br#"{"at":"2026-12-03T10:00:00Z","fact":"Pull request #1 merged"}"#).expect("a close"));
        }
        group
    }

    fn task(text: &str, state: &str) -> String {
        format!(r#"{{"id":"{text}","text":"{text}","state":"{state}"}}"#)
    }

    #[test]
    fn a_group_is_building_while_a_task_is_worked_landed_once_done_and_next_before() {
        let building = phase(&group(&[task("Queue store", "working"), task("Queue limits", "open")].join(","), false));
        assert_eq!(building.step, Step::Building);
        assert_eq!(building.jobs, vec![("Queue store".to_string(), Step::Building), ("Queue limits".to_string(), Step::Next)]);
        assert_eq!(phase(&group(&task("Sync model", "done"), false)).step, Step::Landed);
        assert_eq!(phase(&group(&task("Push relay", "open"), true)).step, Step::Landed);
        assert_eq!(phase(&group("", false)).step, Step::Next);
    }
}
