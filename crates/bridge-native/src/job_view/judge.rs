//! The Judge on a plan (`job-view.md`, B2.8): a press in the plan card's answers row opens a small
//! box that asks what to verify; the reading's notes are pinned to the plan's summary, its groups and
//! its tasks, each with Send to Job and Dismiss, and the keys that run down them are the registry's
//! (`plan_judge`, `finding_move`, `judge_note_send`, `judge_note_dismiss`).
//!
//! **A press or a rule starts a reading, and a note reaches the agent only if the person sends it.** A
//! note settled here reads as settled in this frame; a refusal takes it back and says Fleet's reason
//! on the card. The reading itself rides on the Job's record, so nothing here holds a copy of it.

use std::collections::HashSet;

use gpui::{
    anchored, canvas, deferred, div, point, prelude::*, Anchor, AnchoredPositionMode, Animation, AnimationExt, AnyElement, Context, Entity, FocusHandle, FontWeight, KeyDownEvent,
    MouseButton, MouseDownEvent, Role, SharedString, Subscription, Window,
};
use gpui_component::input::{InputEvent, TextareaState};
use ipc::{
    AskJudge, DismissJudgeNote, JudgeArtifact, JudgeKind, JudgeNote, JudgeNoteHow, JudgeReading, JudgeState, MarkJudgeRead, SendJudgeNote, SessionId, SessionPlan,
    SessionPlanGroup, SessionRecord,
};

use super::acts::{button, Answer, Tone};
use super::keys::Found;
use super::rows::{glyph, mono, tip, Size};
use super::{JobView, Page};
use crate::generated::actions::ACTIONS;
use crate::keymap::Act;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};

fn encoded<T: serde::Serialize>(body: &T) -> Result<String, String> {
    ipc::encode(body).map_err(|why| format!("{why:?}"))
}

/// The key the registry gives an act, as its tooltip says it.
fn shortcut_of(id: &str) -> &'static str {
    ACTIONS.iter().find(|row| row.id == id).map_or("", |row| row.shortcut)
}

/// The readings of one artifact, going or kept: Fleet keeps one per kind, id and judge type, so each judge that read it has
/// its own, in the order of the judges' names.
pub(super) fn readings_of<'a>(record: &'a SessionRecord, kind: JudgeKind, id: &str) -> Vec<&'a JudgeReading> {
    crate::judge_types::one_each(record.judge_readings.iter().filter(|one| one.artifact.kind == kind && one.artifact.id == id).collect())
}

/// The readings of the plan at `version`, going or kept, one a judge.
pub(super) fn plan_version_readings(record: &SessionRecord, version: u32) -> Vec<&JudgeReading> {
    readings_of(record, JudgeKind::Plan, &version.to_string())
}

/// Whether a press still waits on the judge it asked: that judge's reading of the artifact is the one that stood at the
/// press, or there is still none.
pub(super) fn judging_in(answer: Option<&Answer>, readings: &[&JudgeReading]) -> bool {
    let Some(Answer::Judging { judge, held }) = answer else { return false };
    readings.iter().find(|one| crate::judge_types::judge_of(one) == judge.as_str()).map(|one| &one.id) == held.as_ref()
}

/// The readings of earlier plan versions that still hold a note nobody has sent or dismissed, oldest first.
/// Fleet keeps each version's reading, so a new version leaves these where they are; the card of the
/// current version carries their open notes.
pub(super) fn earlier_plan_readings(record: &SessionRecord, version: u32) -> Vec<&JudgeReading> {
    let mut found: Vec<(u32, &JudgeReading)> = record
        .judge_readings
        .iter()
        .filter(|one| one.artifact.kind == JudgeKind::Plan && one.state == JudgeState::Done && one.notes.iter().any(|note| note.settled.is_none()))
        .filter_map(|one| Some((one.artifact.id.parse::<u32>().ok().filter(|raised| *raised < version)?, one)))
        .collect();
    found.sort_by_key(|(raised, _)| *raised);
    found.into_iter().map(|(_, one)| one).collect()
}

/// The readings the notes on plan `version` come from: its own, and the earlier versions' still open, which only the plan
/// now recorded carries.
pub(super) fn plan_readings(record: &SessionRecord, version: u32) -> (Vec<&JudgeReading>, Vec<&JudgeReading>) {
    let current = record.plan.as_ref().is_some_and(|plan| plan.version == version);
    (plan_version_readings(record, version), if current { earlier_plan_readings(record, version) } else { Vec::new() })
}

/// The plan at `version`, as a judge is asked to read it.
pub(super) fn plan_artifact(version: u32) -> JudgeArtifact {
    JudgeArtifact { kind: JudgeKind::Plan, id: version.to_string(), title: format!("Plan v{version}") }
}

/// What the Judge's press shows, from the last reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Press {
    Idle,
    Reading,
    /// Done, with notes not yet opened and some still waiting.
    Unread,
    /// Done, with nothing to say.
    Clean,
    Failed,
}

/// The press with the open notes of earlier plan versions counted as waiting: `Some(unread)` when any are open.
pub(super) fn with_earlier(state: Press, earlier: Option<bool>) -> Press {
    match (state, earlier) {
        (Press::Idle | Press::Clean | Press::Unread, Some(true)) => Press::Unread,
        (Press::Clean, Some(false)) => Press::Idle,
        (state, _) => state,
    }
}

/// The press of several judges' readings: reading while one reads, notes waiting while one has some, clean only where
/// every judge found nothing, and failed only where every one failed.
pub(super) fn press_of_all(states: &[Press]) -> Press {
    let all = |state: Press| !states.is_empty() && states.iter().all(|one| *one == state);
    [Press::Reading, Press::Unread].into_iter().find(|state| states.contains(state)).or_else(|| [Press::Clean, Press::Failed].into_iter().find(|state| all(*state))).unwrap_or(Press::Idle)
}

/// What a press says of one judge's reading, naming the judge.
pub(super) fn judged_said(state: Press, reading: &JudgeReading) -> String {
    let name = crate::judge_types::name_of(reading);
    match state {
        Press::Reading => format!("Judge reading as {name}"),
        Press::Unread => format!("Judged as {name}: notes waiting"),
        Press::Clean => format!("Judged as {name}: nothing missed"),
        Press::Failed => format!("{name}: {}", reading.failed.as_deref().unwrap_or("The Judge could not read it")),
        Press::Idle => format!("Judged as {name}"),
    }
}

pub(super) fn press_of(reading: Option<&JudgeReading>, judging: bool, waiting: impl Fn(&JudgeNote) -> bool) -> Press {
    if judging {
        return Press::Reading;
    }
    match reading {
        None => Press::Idle,
        Some(one) => match one.state {
            JudgeState::Reading => Press::Reading,
            JudgeState::Failed => Press::Failed,
            JudgeState::Done if one.notes.is_empty() => Press::Clean,
            JudgeState::Done if !one.read && one.notes.iter().any(waiting) => Press::Unread,
            JudgeState::Done => Press::Idle,
        },
    }
}

/// The box the Judge's press opened, over the plan card or a row of the Job's lists.
pub(super) struct Open {
    job: SharedString,
    key: String,
    /// What the box asks a judge to read.
    artifact: JudgeArtifact,
    area: Entity<TextareaState>,
    /// The box's two buttons, which Tab goes round with the box.
    stops: [gpui::FocusHandle; 2],
    /// The row of judge types, one stop for Tab where ← and → move the choice.
    chips: FocusHandle,
    /// The id of the judge type chosen. It opens on Adversarial.
    chosen: String,
    /// The box stands over the thread, not under a press: the list of what a Job holds chose what it judges.
    sheet: bool,
    _enter: Subscription,
}

/// Where a row of judge types keeps its choice: the box over a press or sheet, or the Judge tab's composer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Chips {
    Box,
    Tab,
}

pub(super) use crate::judge_chips::chosen_in;

/// Where the notes of a plan stand: only a reading that finished has any.
pub(super) struct Pinned<'a> {
    ix: usize,
    key: &'a str,
    reading: &'a JudgeReading,
    known: HashSet<&'a str>,
    /// The reading is of an earlier plan version: only its notes still waiting stand, each marked with its version.
    carried: bool,
    /// The notes are the Judged card's copy of a reading whose notes also stand inside the card it read: each note is
    /// there twice and one act settles both, so the copy's rows take keys of their own.
    twin: bool,
}

impl<'a> Pinned<'a> {
    pub fn new(ix: usize, key: &'a str, reading: Option<&'a JudgeReading>, plan: &'a SessionPlan) -> Option<Self> {
        let reading = reading.filter(|one| one.state == JudgeState::Done)?;
        Some(Self { ix, key, reading, known: Self::parts_of(plan), carried: false, twin: false })
    }

    fn parts_of(plan: &'a SessionPlan) -> HashSet<&'a str> {
        plan.groups.iter().flat_map(|group| std::iter::once(group.id.as_str()).chain(group.tasks.iter().map(|task| task.id.as_str()))).collect()
    }

    /// Everything the plan card draws notes from: each judge's reading of the current version, then the earlier versions'
    /// open notes. A note about a part the current plan still holds stands at that part; any other stands with the plan's own.
    pub fn on_card(ix: usize, key: &'a str, readings: &[&'a JudgeReading], earlier: &[&'a JudgeReading], plan: &'a SessionPlan) -> Vec<Self> {
        let carried = earlier.iter().map(|one| Self { ix, key, reading: *one, known: Self::parts_of(plan), carried: true, twin: false });
        readings.iter().filter_map(|one| Self::new(ix, key, Some(*one), plan)).chain(carried).collect()
    }

    /// The notes pinned to the recorded plan while it waits, read from the Job's record.
    pub fn of_plan(ix: usize, key: &'a str, record: &'a SessionRecord, plan: &'a SessionPlan) -> Vec<Self> {
        let (readings, earlier) = plan_readings(record, plan.version);
        Self::on_card(ix, key, &readings, &earlier, plan)
    }

    /// The notes of a reading of the whole Job: every one stands as a note on the whole.
    pub fn whole_job(ix: usize, key: &'a str, reading: &'a JudgeReading) -> Option<Self> {
        (reading.state == JudgeState::Done).then(|| Self { ix, key, reading, known: HashSet::new(), carried: false, twin: false })
    }

    /// These notes are the Judged card's copy of the ones inside the card.
    pub fn twin(self) -> Self {
        Self { twin: true, ..self }
    }

    /// The plan version a carried note was raised on, as its row writes it.
    fn raised_on(&self) -> Option<String> {
        self.carried.then(|| format!("v{}", self.reading.artifact.id))
    }

    /// Whether the card draws the note: an earlier version's only while it waits.
    fn shows(&self, note: &JudgeNote) -> bool {
        !self.carried || note.settled.is_none()
    }

    /// Notes about the plan as a whole, or about a part the plan no longer holds.
    pub fn whole(&self) -> Vec<&'a JudgeNote> {
        self.reading.notes.iter().filter(|note| self.shows(note) && note.about.as_deref().is_none_or(|about| !self.known.contains(about))).collect()
    }

    /// Whether a note's place is the very pull request these notes stand under, which the panel's title already names.
    fn names_itself(&self, place: &str) -> bool {
        self.key.strip_prefix("ledger:pr:").is_some_and(|number| place.strip_prefix('#') == Some(number))
    }

    /// Notes about one group or task.
    pub fn at(&self, id: &str) -> Vec<&'a JudgeNote> {
        self.reading.notes.iter().filter(|note| self.shows(note) && note.about.as_deref() == Some(id)).collect()
    }
}

/// How the person settled a note: Fleet's record says, else what was pressed here.
pub(super) fn how_of(page: &Page, reading: &JudgeReading, note: &JudgeNote) -> Option<JudgeNoteHow> {
    note.settled.as_ref().map(|settled| settled.how).or_else(|| page.cards.judged.get(&format!("{}/{}", reading.id, note.id)).copied())
}

impl JobView {
    /// The Job the Judge's presses and keys act for: the ask chosen in the review sheet while it is up, which may be another
    /// Job's, else the Job in view.
    fn judge_job(&self) -> Option<SharedString> {
        match self.review_chosen().filter(|_| self.review_open()) {
            Some(item) => Some(SharedString::from(item.job)),
            None => self.shown.clone(),
        }
    }

    /// Whether the keys are in the Judge's box: its field or one of its buttons.
    pub(super) fn judge_box_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        self.judge.as_ref().is_some_and(|open| gpui::Focusable::focus_handle(open.area.read(cx), cx).contains_focused(window, cx) || open.stops.iter().any(|stop| stop.is_focused(window)))
    }

    // ---- The press and its box -------------------------------------------------------------

    /// The Judge's press, and the box it opens under it: on the plan card, or smaller in a row of the Job's lists. Where
    /// several judges read the artifact, the press is the state of them all and its tooltip names each judge's.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn judge_press(&self, ix: usize, key: &str, artifact: JudgeArtifact, readings: &[&JudgeReading], earlier: &[&JudgeReading], page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        let job = self.judge_job().unwrap_or_default();
        let plan = artifact.kind == JudgeKind::Plan;
        let (side, size) = if plan { (look.length(token::H_CONTROL), Size::Mark) } else { (look.length(token::H_CONTROL_SM), Size::Small) };
        let judging = judging_in(page.cards.answers.get(&format!("judge:{key}")), readings);
        let each: Vec<Press> = readings.iter().map(|one| press_of(Some(*one), false, |note| how_of(page, one, note).is_none())).collect();
        // Notes of earlier plan versions still waiting count as notes waiting.
        let open_earlier = |one: &JudgeReading| one.notes.iter().any(|note| how_of(page, one, note).is_none());
        let earlier_waiting = earlier.iter().any(|one| open_earlier(one));
        let earlier_unread = earlier.iter().any(|one| !one.read && open_earlier(one));
        let state = with_earlier(if judging { Press::Reading } else { press_of_all(&each) }, earlier_waiting.then_some(earlier_unread));
        let said = match (state, readings) {
            (Press::Reading, _) => "Judge reading".to_string(),
            (Press::Unread, []) => "Notes waiting".to_string(),
            (Press::Clean, []) => "Nothing missed".to_string(),
            (_, []) => "Send a judge to read it".to_string(),
            (Press::Failed, [one]) => one.failed.clone().unwrap_or_else(|| "Send a judge to read it".to_string()),
            // Notes of an earlier version waiting make a clean reading's press read as notes waiting.
            (state, [one]) => judged_said(state, one),
            (_, all) => all.iter().zip(&each).map(|(one, state)| judged_said(*state, one)).collect::<Vec<_>>().join(". "),
        };
        let spot = page.keys.spot(&format!("judge-press:{key}"), cx);
        let edges = spot.bounds.clone();
        let open = self.judge.as_ref().is_some_and(|open| open.job == job && open.key == key);
        let noted = earlier_waiting || readings.iter().any(|one| one.state == JudgeState::Done && !one.notes.is_empty());
        let mark = match state {
            Press::Reading => glyph(look, "circle-dot", size, look.color(token::STEP_RUNNING))
                .with_animation(SharedString::from(format!("judge-reading:{key}")), Animation::new(look.duration(token::DURATION_PULSE)).repeat().with_easing(gpui::pulsating_between(0.4, 1.)), |mark, delta| mark.opacity(delta))
                .into_any_element(),
            Press::Clean => glyph(look, "circle-check", size, look.color(token::STEP_ADVANCED)).into_any_element(),
            _ => glyph(look, "scale", size, look.color(token::FG_MUTED)).into_any_element(),
        };
        // The plan's press has a key of its own; a row's has none.
        let said = if plan { format!("{said} ({})", shortcut_of("plan_judge")) } else { said };
        let name = if plan { "Judge plan".to_string() } else { format!("Judge {}", artifact.title) };
        let (toggle_key, enter_key) = (key.to_string(), key.to_string());
        let (toggle_what, enter_what) = (artifact.clone(), artifact.clone());
        let press = labelled(
            div()
                .id(SharedString::from(format!("judge:{key}")))
                .track_focus(&spot.focus)
                .relative()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(side)
                .rounded(look.length(token::RADIUS_MD))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .focus_visible(|style| style.bg(look.color(token::BG_HOVER)))
                .when(open, |press| press.bg(look.color(token::BG_HOVER)))
                .tooltip(tip(said))
                .child(mark)
                .children((state == Press::Unread).then(|| {
                    div()
                        .absolute()
                        .top(look.length(token::SPACE_1))
                        .right(look.length(token::SPACE_1))
                        .size(look.length(token::SPACE_2))
                        .rounded_full()
                        .bg(look.color(token::STATUS_AWAITING_REVIEW))
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(token::BG_BASE))
                }))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") && !event.keystroke.modifiers.modified() {
                        cx.stop_propagation();
                        this.toggle_judge(ix, &enter_key, enter_what.clone(), window, cx);
                    }
                }))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.toggle_judge(ix, &toggle_key, toggle_what.clone(), window, cx);
                }))
                .child(canvas(move |bounds, _, _| edges.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full()),
            Role::Button,
            name,
        );
        let pop = open.then(|| self.judge_pop(ix, key, plan, side, noted, &spot.bounds, look, cx));
        div().relative().flex_none().child(press).children(pop).into_any_element()
    }

    /// The box under the press: what is judged, the judge types, what to look at in particular, and Judge.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn judge_pop(&self, ix: usize, key: &str, plan: bool, side: gpui::Pixels, noted: bool, anchor: &std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let panel = self.judge_panel(ix, key, plan, noted, Some(anchor.clone()), look, cx);
        deferred(
            anchored()
                .anchor(Anchor::TopRight)
                .position_mode(AnchoredPositionMode::Local)
                .position(point(side, side + look.length(token::SPACE_1)))
                .snap_to_window_with_margin(look.length(token::SPACE_2))
                .child(panel),
        )
        .with_priority(1)
        .into_any_element()
    }

    /// The box over the thread a list of what a Job holds opened: the same panel, drawn at the top of the thread's middle.
    pub(super) fn render_judge_sheet(&self, job: &SharedString, _window: &mut Window, cx: &Context<Self>) -> Option<AnyElement> {
        let open = self.judge.as_ref().filter(|open| open.sheet && open.job == *job)?;
        let page = self.pages.get(job)?;
        let look = cx.look();
        let view = page.list.viewport_bounds();
        let wide = look.length(token::SIDEBAR_DEFAULT) * 1.6;
        let at = point(view.origin.x + (view.size.width - wide) / 2., view.origin.y + gpui::px(96.));
        let panel = self.judge_panel(super::acts::SHEET, &open.key, false, false, None, &look, cx);
        Some(deferred(anchored().anchor(Anchor::TopLeft).position(at).snap_to_window_with_margin(look.length(token::SPACE_2)).child(panel)).with_priority(1).into_any_element())
    }

    /// The panel itself. `anchor` is the press it hangs from, whose own press is not an outside one.
    #[allow(clippy::too_many_arguments)]
    fn judge_panel(&self, ix: usize, key: &str, plan: bool, noted: bool, anchor: Option<std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let Some(open) = self.judge.as_ref() else { return div().into_any_element() };
        let (close_key, notes_key, out_key) = (key.to_string(), key.to_string(), key.to_string());
        let chips = self.judge_chips(key, Chips::Box, look, cx);
        let shown = chips.is_some();
        let title = match open.artifact.kind {
            JudgeKind::Excerpt => "Judge the selected words".to_string(),
            JudgeKind::Job => "Judge the Job".to_string(),
            _ => format!("Judge {}", open.artifact.title),
        };
        let field = crate::judge_chips::prompt_field(key, &open.area, look);
        labelled(
            div()
                .id(SharedString::from(format!("judge-pop:{key}")))
                .occlude()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .w(look.length(token::SIDEBAR_DEFAULT) * 1.6)
                .max_w_full()
                .p(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_OVERLAY))
                .shadow(look.shadows(token::SHADOW_OVERLAY))
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    // A key made in the box is not heard by the card or the thread under it, except a letter: a Mac
                    // hands a letter to the box's input only once no listener has stopped it.
                    let key = &event.keystroke;
                    let letter = key.key_char.is_some() && !(key.modifiers.control || key.modifiers.platform || key.modifiers.function);
                    if !letter || matches!(key.key.as_str(), "escape" | "tab") {
                        cx.stop_propagation();
                    }
                    if event.keystroke.key == "escape" {
                        this.close_judge(ix, &close_key, true, window, cx);
                    } else if event.keystroke.key == "tab" {
                        // Tab goes round the box: its field, the judge types, Read the notes where it is drawn, then Judge.
                        if let Some(open) = this.judge.as_ref() {
                            let mut order = vec![gpui::Focusable::focus_handle(open.area.read(cx), cx)];
                            order.extend(shown.then(|| open.chips.clone()));
                            order.extend(noted.then(|| open.stops[0].clone()));
                            order.push(open.stops[1].clone());
                            super::pop::trap_tab(&order, event.keystroke.modifiers.shift, window, cx);
                        }
                    }
                }))
                .on_mouse_down_out(cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    // A press on the act itself is its own toggle, not an outside press.
                    if !anchor.as_ref().is_some_and(|anchor| anchor.get().contains(&event.position)) {
                        this.close_judge(ix, &out_key, false, window, cx);
                    }
                }))
                .child(div().min_w_0().truncate().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(SharedString::from(title)))
                .children(chips)
                .child(div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child("Anything in particular?"))
                .child(field)
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(look.length(token::SPACE_2))
                        .children(noted.then(|| {
                            labelled(
                                button(look, SharedString::from(format!("judge-notes:{key}")), "Read the notes", Tone::Ghost, false, None, true).track_focus(&open.stops[0]).on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        // The plan's notes stand on its card; a row's stand under the row.
                                        let artifact = this.judge.as_ref().map(|open| open.artifact.clone());
                                        this.close_judge(ix, &notes_key, false, window, cx);
                                        match artifact {
                                            Some(artifact) if !plan => this.show_row_notes(&artifact, window, cx),
                                            _ => this.show_notes(window, cx),
                                        }
                                    },
                                )),
                                Role::Button,
                                "Read the notes",
                            )
                        }))
                        .child(labelled(
                            button(look, SharedString::from(format!("judge-run:{key}")), "Judge", Tone::Primary, false, None, true).track_focus(&open.stops[1]).on_click(cx.listener(move |this, _, window, cx| this.run_judge(window, cx))),
                            Role::Button,
                            "Judge",
                        )),
                ),
            Role::Dialog,
            "Judge",
        )
        .into_any_element()
    }

    // ---- The judge types -------------------------------------------------------------------

    /// The repository a Job's types are read for, and the project that sees them.
    fn judge_place(&self, job: &str, cx: &gpui::App) -> Option<(String, Option<String>)> {
        let record = self.record(job, cx)?;
        let repository = record.manifest_id.as_ref()?.as_str().to_string();
        Some((repository, record.hosted.as_ref().and_then(|hosted| hosted.project.clone()).filter(|project| !project.trim().is_empty())))
    }

    /// The types read for the Job shown: none yet, or what Fleet said.
    pub(super) fn judge_list(&self, cx: &gpui::App) -> Option<&Result<crate::judge_types::Listed, String>> {
        let (repository, project) = self.judge_place(self.shown.as_ref()?, cx)?;
        self.judge_types.read.get(&crate::judge_types::key(&repository, project.as_deref()))
    }

    /// Read the types the Job's repository and project see, for the boxes that ask. Any list read before stays drawn
    /// until the new one comes.
    pub(super) fn read_judge_types(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let Some((repository, project)) = self.judge_place(&job, cx) else { return };
        let key = crate::judge_types::key(&repository, project.as_deref());
        let Some(fleet) = self.fleet.clone() else {
            self.judge_types.read.insert(key, Ok(crate::data_source::get().judge_types(project.as_deref())));
            return;
        };
        let Some(port) = fleet.read(cx).held().port() else {
            self.judge_types.read.insert(key, Err("Fleet is not connected".to_string()));
            return;
        };
        let read = crate::judge_types::list(port, &repository, project.as_deref(), cx);
        let held = key.clone();
        self.judge_types.reading.insert(
            key,
            cx.spawn_in(window, async move |this, cx| {
                let got = read.await.map_err(|why| why.said);
                this.update(cx, |this, cx| {
                    this.judge_types.read.insert(held, got);
                    cx.notify();
                })
                .ok();
            }),
        );
    }

    /// The id chosen where `which` keeps it.
    fn chosen_where(&self, which: Chips) -> Option<(String, FocusHandle)> {
        match which {
            Chips::Box => self.judge.as_ref().map(|open| (open.chosen.clone(), open.chips.clone())),
            Chips::Tab => self.shown.as_ref().and_then(|job| self.pages.get(job)).and_then(|page| page.judge.as_ref()).map(|pane| (pane.chosen.clone(), pane.chips.clone())),
        }
    }

    /// The type the box or the tab asks as: its id, where a list was read.
    pub(super) fn judge_asked_as(&self, which: Chips, cx: &gpui::App) -> Option<String> {
        let (chosen, _) = self.chosen_where(which)?;
        let Ok(list) = self.judge_list(cx)? else { return None };
        chosen_in(list, &chosen).map(|one| one.id.clone())
    }

    /// Choose a type for the box or the tab.
    pub(super) fn choose_judge_type(&mut self, which: Chips, id: String, cx: &mut Context<Self>) {
        match which {
            Chips::Box => {
                if let Some(open) = self.judge.as_mut() {
                    open.chosen = id;
                }
            }
            Chips::Tab => {
                if let Some(pane) = self.shown.as_ref().and_then(|job| self.pages.get_mut(job)).and_then(|page| page.judge.as_mut()) {
                    pane.chosen = id;
                }
            }
        }
        cx.notify();
    }

    /// ← and → move the choice one type along the row; the ends hold.
    fn step_judge_type(&mut self, which: Chips, delta: isize, cx: &mut Context<Self>) {
        let Some((chosen, _)) = self.chosen_where(which) else { return };
        let Some(Ok(list)) = self.judge_list(cx) else { return };
        if let Some(id) = crate::judge_chips::stepped(list, &chosen, delta) {
            crate::ui_sounds::moved();
            self.choose_judge_type(which, id, cx);
        }
    }

    /// The row of judge types: a chip for each, the chosen one in the Judge's hue. Bones while the list is read, Fleet's
    /// reason where it could not be, and nothing where the Job has no repository to read types in.
    pub(super) fn judge_chips(&self, key: &str, which: Chips, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let (chosen, focus) = self.chosen_where(which)?;
        let job = self.shown.as_ref()?;
        self.judge_place(job, cx)?;
        Some(crate::judge_chips::chips(
            key,
            self.judge_list(cx),
            &chosen,
            &focus,
            look,
            cx,
            move |this, id, window, cx| {
                this.choose_judge_type(which, id, cx);
                if let Some((_, focus)) = this.chosen_where(which) {
                    window.focus(&focus, cx);
                }
            },
            move |this, delta, _, cx| this.step_judge_type(which, delta, cx),
        ))
    }

    /// Whether the Judge's box is open under the press `key` of the Job shown.
    pub(super) fn judge_open_at(&self, key: &str) -> bool {
        let job = self.shown.clone().unwrap_or_default();
        self.judge.as_ref().is_some_and(|open| open.job == job && open.key == key)
    }

    /// Whether the Judge's box is open for the words selected in the thread.
    pub(super) fn judge_open_for_words(&self) -> bool {
        self.judge.as_ref().is_some_and(|open| open.artifact.kind == JudgeKind::Excerpt)
    }

    /// Put the box away without a reading, as an outside press does.
    pub(super) fn drop_judge(&mut self) {
        self.judge = None;
    }

    fn toggle_judge(&mut self, ix: usize, key: &str, artifact: JudgeArtifact, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.judge_job() else { return };
        if self.judge.as_ref().is_some_and(|open| open.job == job && open.key == key) {
            self.close_judge(ix, key, true, window, cx);
        } else {
            self.open_judge(ix, key, artifact, window, cx);
        }
    }

    /// Open the box over the thread for what a list of the Job's parts chose, which has no press to hang from.
    pub(super) fn open_judge_sheet(&mut self, artifact: JudgeArtifact, window: &mut Window, cx: &mut Context<Self>) {
        let key = format!("choice:{:?}:{}", artifact.kind, artifact.id);
        self.open_judge(super::acts::SHEET, &key, artifact, window, cx);
        if let Some(open) = self.judge.as_mut() {
            open.sheet = true;
        }
    }

    /// Open the Judge's box, with what was typed in it before, and put the caret there.
    pub(super) fn open_judge(&mut self, ix: usize, key: &str, artifact: JudgeArtifact, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.judge_job() else { return };
        let box_key = format!("judge:{key}:Judge");
        let held = self.pages.get(&job).and_then(|page| page.cards.boxes.get(&box_key).cloned());
        let area = held.unwrap_or_else(|| {
            cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 8).submit_on_enter(true))
        });
        if let Some(page) = self.pages.get_mut(&job) {
            page.cards.boxes.insert(box_key, area.clone());
            page.cards.target = Some(key.to_string());
        }
        let enter = cx.subscribe_in(&area, window, move |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.run_judge(window, cx);
            }
        });
        self.judge = Some(Open {
            job,
            key: key.to_string(),
            artifact,
            area: area.clone(),
            stops: [cx.focus_handle(), cx.focus_handle()],
            chips: cx.focus_handle().tab_stop(true),
            chosen: crate::judge_types::DEFAULT.to_string(),
            sheet: false,
            _enter: enter,
        });
        self.read_judge_types(window, cx);
        area.update(cx, |area, cx| area.focus(window, cx));
        self.card_changed(ix, cx);
    }

    /// Shut the box. What was typed stays for the next opening; a press that ran the Judge clears it.
    pub(super) fn close_judge(&mut self, ix: usize, key: &str, refocus: bool, window: &mut Window, cx: &mut Context<Self>) {
        let sheet = self.judge.as_ref().is_some_and(|open| open.key == key && open.sheet);
        if self.judge.as_ref().is_some_and(|open| open.key == key) {
            self.judge = None;
        }
        if refocus {
            let spot = self.judge_job().and_then(|job| self.pages.get(&job)).and_then(|page| page.keys.spot_of(&format!("judge-press:{key}")));
            if let Some(spot) = spot {
                window.focus(&spot.focus, cx);
            } else if sheet {
                window.focus(&self.focus, cx);
            }
        }
        self.card_changed(ix, cx);
    }

    /// Ask the Judge. The press reads as reading in this frame; Fleet's reading replaces it.
    fn run_judge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.judge.take() else { return };
        let judge = self.judge_asked_as_of(&open, cx);
        let Open { job, key, artifact, area, sheet, .. } = open;
        let words = artifact.kind == JudgeKind::Excerpt;
        let prompt = area.read(cx).value().trim().to_string();
        // A box that names no type asks as Adversarial, so that is the judge whose new reading the press waits on.
        let asked = judge.clone().unwrap_or_else(|| crate::judge_types::DEFAULT.to_string());
        let held = self.record(&job, cx).and_then(|record| readings_of(record, artifact.kind, &artifact.id).into_iter().find(|one| crate::judge_types::judge_of(one) == asked)).map(|one| one.id.clone());
        // A row, or a plan in the review sheet, has no place in the thread's list: the list measures again.
        let ix = if artifact.kind == JudgeKind::Plan && !self.review_open() { self.plan_ix(&job, cx) } else { Some(super::acts::SHEET) };
        let mark = format!("judge:{key}");
        if let Some(page) = self.pages.get_mut(&job) {
            page.cards.boxes.remove(&format!("judge:{key}:Judge"));
            page.cards.answers.insert(mark.clone(), Answer::Judging { judge: asked, held });
            page.cards.said.remove(&key);
            // The selection's bar goes with the press: there is nothing left to give focus back to.
            match page.keys.spot_of(&format!("judge-press:{key}")).filter(|_| !words) {
                Some(spot) => window.focus(&spot.focus, cx),
                None if sheet => window.focus(&self.focus, cx),
                None => {}
            }
        }
        if words {
            self.fork_done(window, cx);
        }
        if let Some(ix) = ix {
            self.card_changed(ix, cx);
        }
        let body = encoded(&AskJudge { session_id: SessionId::carried(job.to_string()), artifact, prompt, judge });
        let back = job.clone();
        self.post_with(
            job,
            "/sessions/judge",
            body,
            move |this, why, cx| {
                if let Some(page) = this.pages.get_mut(&back) {
                    page.cards.answers.remove(&mark);
                    page.cards.said.insert(key, why);
                }
                cx.notify();
            },
            window,
            cx,
        );
    }

    /// The judge type an open box asks as, where a list was read for its Job.
    fn judge_asked_as_of(&self, open: &Open, cx: &gpui::App) -> Option<String> {
        let (repository, project) = self.judge_place(&open.job, cx)?;
        let Ok(list) = self.judge_types.read.get(&crate::judge_types::key(&repository, project.as_deref()))? else { return None };
        chosen_in(list, &open.chosen).map(|one| one.id.clone())
    }

    /// The list place of the plan that waits: after the thread's items, where the head's plan stands.
    fn plan_ix(&self, job: &SharedString, cx: &gpui::App) -> Option<usize> {
        let page = self.pages.get(job)?;
        let held = self.thread(job, cx)?;
        // A plan that still asks is the first card or a line, and neither holds its notes.
        if self.open_ask_of(job, "plan:", cx).is_some() {
            return None;
        }
        let at = page.extras.iter().position(|extra| matches!(extra, super::Extra::Plan(_)))?;
        Some(held.items.len() + at)
    }

    /// Open the plan at its notes: the card comes into view, the chip of the first note waiting opens where none is open, and
    /// that note takes focus. In the review sheet the card already stands in view.
    pub(super) fn show_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.judge_job() else { return };
        self.open_first_notes(&job, cx);
        if !self.review_open() {
            match self.plan_ix(&job, cx) {
                Some(ix) => {
                    if let Some(page) = self.pages.get(&job) {
                        page.list.scroll_to_reveal_item(page.entry(ix));
                    }
                }
                // While it asks, the plan has no card of its own in the thread: it is read whole in the sheet.
                None => {
                    let Some(version) = self.record(&job, cx).and_then(|record| record.plan.as_ref()).map(|plan| plan.version) else { return };
                    self.open_review_on(&format!("plan:{version}"), window, cx);
                }
            }
        }
        cx.notify();
        let view = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            view.update(cx, |this, cx| {
                let first = this.pages.get(&job).and_then(|page| page.keys.found_all().into_iter().next().and_then(|one| page.keys.spot_of(&one.key)));
                if let Some(spot) = first {
                    window.focus(&spot.focus, cx);
                    cx.notify();
                }
            })
            .ok();
        });
    }

    /// Open a row at its notes, which stand under it: the first note still waiting of any judge takes focus, else the first.
    pub(super) fn show_row_notes(&mut self, artifact: &JudgeArtifact, window: &mut Window, cx: &mut Context<Self>) {
        if super::judge_cards::in_thread(artifact.kind) {
            return self.show_card_notes(artifact, window, cx);
        }
        let Some(job) = self.shown.clone() else { return };
        let Some(page) = self.pages.get(&job) else { return };
        let Some(record) = self.record(&job, cx) else { return };
        let notes: Vec<(&JudgeReading, &JudgeNote)> = readings_of(record, artifact.kind, &artifact.id).into_iter().flat_map(|one| one.notes.iter().map(move |note| (one, note))).collect();
        let first = notes.iter().find(|(one, note)| how_of(page, one, note).is_none()).or_else(|| notes.first());
        if let Some(spot) = first.and_then(|(one, note)| page.keys.spot_of(&format!("finding:{}:{}", one.id, note.id))) {
            window.focus(&spot.focus, cx);
        }
        cx.notify();
    }

    // ---- The keys --------------------------------------------------------------------------

    /// A registry act made on the plan card. `live` says the card shows the Judge: waiting and open.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plan_act(&mut self, act: &Act, ix: usize, key: &str, version: u32, live: bool, window: &mut Window, cx: &mut Context<Self>) {
        if act.is("plan_judge") {
            if live {
                self.open_judge(ix, key, plan_artifact(version), window, cx);
            } else {
                cx.propagate();
            }
            return;
        }
        let Some(page) = self.judge_job().and_then(|job| self.pages.get(&job)) else { return cx.propagate() };
        let Some(at) = page.keys.found_focused(window) else { return cx.propagate() };
        let all = page.keys.found_all();
        if act.is("finding_move") {
            // Down, up, down, up: the registry's four slots.
            let down = act.slot % 2 == 0;
            let to = if down { (at + 1).min(all.len() - 1) } else { at.saturating_sub(1) };
            if let Some(spot) = page.keys.spot_of(&all[to].key) {
                if to != at {
                    crate::ui_sounds::moved();
                }
                window.focus(&spot.focus, cx);
            }
        } else if act.is("judge_note_send") {
            self.judge_settle(ix, key, &all[at], JudgeNoteHow::Sent, window, cx);
        } else if act.is("judge_note_dismiss") {
            self.judge_settle(ix, key, &all[at], JudgeNoteHow::Dismissed, window, cx);
        } else {
            cx.propagate();
        }
    }

    /// Send a note to the Job or put it away. It reads as settled in this frame and focus passes to the next
    /// note waiting; a refusal takes it back.
    pub(super) fn judge_settle(&mut self, ix: usize, plan_key: &str, found: &Found, how: JudgeNoteHow, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.judge_job() else { return };
        // In the review sheet the last note settled gives the keys back to its list; the thread's card is not drawn.
        let rest = self.review_open().then(|| self.review_focus.list.clone());
        let route = match how {
            JudgeNoteHow::Sent => "/sessions/judge/send",
            JudgeNoteHow::Dismissed => "/sessions/judge/dismiss",
        };
        let session_id = SessionId::carried(job.to_string());
        let body = match how {
            JudgeNoteHow::Sent => encoded(&SendJudgeNote { session_id, reading: found.reading.clone(), note: found.note.clone() }),
            JudgeNoteHow::Dismissed => encoded(&DismissJudgeNote { session_id, reading: found.reading.clone(), note: found.note.clone() }),
        };
        let mark = format!("{}/{}", found.reading, found.note);
        if let Some(page) = self.pages.get_mut(&job) {
            let all = page.keys.found_all();
            let at = all.iter().position(|one| one == found);
            // A note drawn twice, in its card and on the Judged card, is one note: focus passes to a different one.
            let same = |one: &Found| one.reading == found.reading && one.note == found.note;
            let others: Vec<&Found> = all.iter().filter(|one| !same(one)).collect();
            let before = at.map_or(0, |at| all[..at].iter().filter(|one| !same(one)).count());
            let next = at.and_then(|_| others.get(before).or_else(|| before.checked_sub(1).and_then(|back| others.get(back)))).and_then(|one| page.keys.spot_of(&one.key));
            page.cards.judged.insert(mark.clone(), how);
            page.cards.said.remove(plan_key);
            match next {
                Some(spot) => window.focus(&spot.focus, cx),
                None => match rest {
                    Some(list) => window.focus(&list, cx),
                    None => {
                        if let Some(spot) = page.keys.spot_of(&format!("plan-card:{plan_key}")) {
                            window.focus(&spot.focus, cx);
                        }
                    }
                },
            }
        }
        self.card_changed(ix, cx);
        let (back, plan_key) = (job.clone(), plan_key.to_string());
        self.post_with(
            job,
            route,
            body,
            move |this, why, cx| {
                if let Some(page) = this.pages.get_mut(&back) {
                    page.cards.judged.remove(&mark);
                    page.cards.said.insert(plan_key, why);
                }
                cx.notify();
            },
            window,
            cx,
        );
    }

    /// A reading's notes are read once something draws them: the plan's on its card, the whole Job's on the
    /// Judge tab, and a row's under the row while the Ledger or Subagents tab is in front.
    pub(super) fn judge_read(&mut self, job: &SharedString, cx: &mut Context<Self>) {
        let Some(record) = self.record(job, cx) else { return };
        let whole = if self.pages.get(job).is_some_and(|page| page.judge.is_some()) { super::judge_tab::whole_readings(record, job) } else { Vec::new() };
        let plan = record.plan.as_ref().map(|plan| plan_version_readings(record, plan.version)).unwrap_or_default();
        let earlier = record.plan.as_ref().map(|plan| earlier_plan_readings(record, plan.version)).unwrap_or_default();
        let rows_drawn = matches!(self.zone_shown(), Some(super::side::Zone::Ledger | super::side::Zone::Pulls | super::side::Zone::Subagents));
        // A reading of a card or of words in the thread has its notes in the thread, which is drawn while the Job is.
        let rows = record.judge_readings.iter().filter(|one| (rows_drawn && !matches!(one.artifact.kind, JudgeKind::Job | JudgeKind::Plan)) || super::judge_cards::in_thread(one.artifact.kind));
        let unread: Vec<String> = whole.into_iter().chain(plan).chain(earlier).chain(rows).filter(|one| one.state == JudgeState::Done && !one.read && !one.notes.is_empty()).map(|one| one.id.clone()).collect();
        let port = self.fleet.as_ref().and_then(|fleet| fleet.read(cx).held().port());
        let Some(page) = self.pages.get_mut(job) else { return };
        for reading in unread {
            if !page.cards.opened.insert(format!("read:{reading}")) {
                continue;
            }
            let Some(port) = port else { continue };
            let body = encoded(&MarkJudgeRead { session_id: SessionId::carried(job.to_string()), reading });
            cx.background_executor()
                .spawn(async move {
                    let body = body?;
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    runtime.block_on(crate::transport::post(port, "/sessions/judge/read", body)).map(|_| ())
                })
                .detach();
        }
    }

    // ---- The notes -------------------------------------------------------------------------

    /// The quiet line over the track for the notes on the plan as a whole: its words and its chip, and those notes under it
    /// once the chip is open.
    pub(super) fn whole_plan_notes(&self, at: &[Pinned], page: &Page, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let first = at.first()?;
        let key = whole_key(first.key);
        let chip = self.notes_chip_of(first.ix, &key, "the whole plan", &tally(at, &[None], page), page, look, cx)?;
        let indent = super::plan_track::text_start(look);
        let lists: Vec<AnyElement> = if page.cards.opened.contains(&key) {
            at.iter().filter_map(|one| self.listed(one, one.whole(), format!("Findings on the plan from {}", crate::judge_types::name_of(one.reading)), true, page, look, cx)).collect()
        } else {
            Vec::new()
        };
        Some(
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .pl(indent)
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_SM))
                        .text_color(look.color(token::FG_MUTED))
                        .child("On the whole plan")
                        .child(chip),
                )
                .children((!lists.is_empty()).then(|| div().flex().flex_col().gap(look.length(token::SPACE_1)).min_w_0().pl(indent).mb(look.length(token::SPACE_2)).children(lists)))
                .into_any_element(),
        )
    }

    /// The chip on a group's row in the track, where notes on the group or its tasks were written.
    pub(super) fn notes_chip(&self, at: &[Pinned], group: &SessionPlanGroup, page: &Page, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let first = at.first()?;
        self.notes_chip_of(first.ix, &group_key(first.key, &group.id), &group.title, &tally(at, &parts_of(group), page), page, look, cx)
    }

    /// A chip of notes: a dot in each judge's hue and how many wait, on the amber of a note waiting; or, every one answered,
    /// a muted count of them. A press opens the notes, and the keys pass to the first.
    #[allow(clippy::too_many_arguments)]
    fn notes_chip_of(&self, ix: usize, key: &str, subject: &str, tally: &Tally, page: &Page, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let said = match (tally.waiting, tally.answered) {
            (0, 0) => return None,
            (0, answered) => format!("{answered} answered"),
            (1, _) => "1 note".to_string(),
            (waiting, _) => format!("{waiting} notes"),
        };
        let waiting = tally.waiting > 0;
        let hue = look.color(token::STATUS_AWAITING_REVIEW);
        let spot = page.keys.spot(key, cx);
        let (press_key, enter_key) = (key.to_string(), key.to_string());
        let (press_first, enter_first) = (tally.first.clone(), tally.first.clone());
        let judges: Vec<String> = tally.judges.iter().map(|one| crate::judge_types::name_of(one)).collect();
        let dots: Vec<_> = tally.judges.iter().map(|one| div().flex_none().size(look.length(token::SPACE_2)).rounded_full().bg(judge_hue(one, look))).collect();
        Some(
            labelled(
                div()
                    .id(SharedString::from(key.to_string()))
                    .track_focus(&spot.focus)
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .px(look.length(token::SPACE_2))
                    .rounded_full()
                    .border(look.length(token::BORDER_WIDTH))
                    .text_size(look.length(token::TEXT_2XS))
                    .line_height(look.length(token::LEADING_2XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .map(|chip| {
                        if waiting {
                            chip.border_color(hue).bg(look.color(token::STATUS_AWAITING_REVIEW_BG)).text_color(hue)
                        } else {
                            chip.border_color(look.color(token::BORDER_DEFAULT)).text_color(look.color(token::FG_MUTED)).hover(|style| style.text_color(look.color(token::FG_DEFAULT)))
                        }
                    })
                    .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                    .when(waiting, |chip| chip.tooltip(tip(format!("From {}", judges.join(" and ")))))
                    .children(dots)
                    .child(SharedString::from(said.clone()))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        // The row under the chip opens on its own press; this one is the chip's.
                        cx.stop_propagation();
                        this.flip_notes(ix, &press_key, press_first.clone(), window, cx);
                    }))
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") && !event.keystroke.modifiers.modified() {
                            cx.stop_propagation();
                            this.flip_notes(ix, &enter_key, enter_first.clone(), window, cx);
                        }
                    })),
                Role::Button,
                format!("{said} on {subject}"),
            )
            .into_any_element(),
        )
    }

    /// Open a chip's notes or shut them, kept with the card's other folds so a redraw keeps it. Opened, the keys pass to its
    /// first note waiting; shut, they stay on the chip, as the notes are no longer drawn.
    fn flip_notes(&mut self, ix: usize, key: &str, first: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.judge_job() else { return };
        if let Some(page) = self.pages.get_mut(&job) {
            let open = !page.cards.opened.remove(key);
            if open {
                page.cards.opened.insert(key.to_string());
            }
            let to = first.filter(|_| open).unwrap_or_else(|| key.to_string());
            let spot = page.keys.spot(&to, cx);
            window.focus(&spot.focus, cx);
        }
        self.card_changed(ix, cx);
    }

    /// Open the chip that holds the first note waiting, the whole plan's before any group's, where no note is drawn yet: so
    /// Read the notes has a note to give the keys to.
    fn open_first_notes(&mut self, job: &SharedString, cx: &mut Context<Self>) {
        let Some(page) = self.pages.get(job) else { return };
        if !page.keys.found_all().is_empty() {
            return;
        }
        let Some(card) = self.thread(job, cx).and_then(|held| held.head.plan.clone()) else { return };
        let Some(record) = self.record(job, cx) else { return };
        let Some(plan) = record.plan.as_ref().filter(|plan| plan.version == card.version) else { return };
        let pinned = Pinned::of_plan(0, &card.id, record, plan);
        let chips = std::iter::once((whole_key(&card.id), vec![None])).chain(plan.groups.iter().map(|group| (group_key(&card.id, &group.id), parts_of(group))));
        let Some(key) = chips.into_iter().find(|(_, parts)| tally(&pinned, parts, page).waiting > 0).map(|(key, _)| key) else { return };
        if let Some(page) = self.pages.get_mut(job) {
            page.cards.opened.insert(key);
        }
    }

    /// A list of notes: each a claim with its acts, or, acted on, one muted line. `judged` draws the judge's column, where
    /// several judges' notes stand together; elsewhere the caller's own head names the judge.
    pub(super) fn notes_list(&self, at: &Pinned, notes: Vec<&JudgeNote>, label: String, page: &Page, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        self.listed(at, notes, label, false, page, look, cx)
    }

    #[allow(clippy::too_many_arguments)]
    fn listed(&self, at: &Pinned, notes: Vec<&JudgeNote>, label: String, judged: bool, page: &Page, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        if notes.is_empty() {
            return None;
        }
        let label = match at.raised_on() {
            Some(raised) => format!("{label}, raised on plan {raised}"),
            None => label,
        };
        let id = format!("notes:{}:{}:{label}", at.key, at.reading.id);
        let rows: Vec<AnyElement> = notes
            .into_iter()
            .map(|note| match how_of(page, at.reading, note) {
                None => self.finding_row(at, note, judged, page, look, cx),
                Some(how) => self.settled_row(at, note, how, look),
            })
            .collect();
        Some(labelled(div().id(SharedString::from(id)).flex().flex_col().self_stretch().min_w_0().gap(look.length(token::SPACE_1)).children(rows), Role::List, label).into_any_element())
    }

    /// Open a note or fold it, or show what it says in full: kept by its key with the card's other folds, so a redraw keeps it.
    fn flip_note(&mut self, ix: usize, key: &str, cx: &mut Context<Self>) {
        let Some(job) = self.judge_job() else { return };
        if let Some(page) = self.pages.get_mut(&job) {
            if !page.cards.opened.remove(key) {
                page.cards.opened.insert(key.to_string());
            }
        }
        self.card_changed(ix, cx);
    }

    /// A note waiting: folded, one line of its claim, its answers shown while the pointer or the keys are on it; opened, the
    /// claim whole, what was expected and found, who it hurts and the files it cites, then its answers.
    fn finding_row(&self, at: &Pinned, note: &JudgeNote, judged: bool, page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        let found = Found { key: finding_key(at, note), reading: at.reading.id.clone(), note: note.id.clone() };
        let spot = page.keys.spot(&found.key, cx);
        page.keys.found(found.clone());
        let focused = page.keys.held_focus(&found.key);
        let hover = SharedString::from(format!("note-row:{}", found.key));
        let (ix, plan_key) = (at.ix, at.key.to_string());
        let (open_key, all_key) = (format!("note:{}", found.key), format!("note-all:{}", found.key));
        let open = page.cards.opened.contains(&open_key);
        let whole = page.cards.opened.contains(&all_key);
        // The claim's first line sits level with the buttons, however many lines it wraps to.
        let line_pad = (look.length(token::H_CONTROL) - look.length(token::LEADING_SM)) * 0.5;
        let judge_wide = look.length(token::SPACE_12) * 2.;
        // Folded, Send to Job and Dismiss are two icons side by side: all the claim gives up for them.
        let acts_wide = look.length(token::H_CONTROL_SM) * 2. + look.length(token::SPACE_1);
        // What opens under the claim starts past the chevron, where the judge's column does, so it has the row's width.
        let indent = look.length(token::H_CONTROL_SM) + look.length(token::SPACE_2);
        let icon_act = |id: &'static str, said: &'static str, icon: &'static str, how: JudgeNoteHow, shortcut: &'static str| {
            let (found, plan_key) = (found.clone(), plan_key.clone());
            let lit = SharedString::from(format!("{id}-lit:{}", found.key));
            labelled(
                div()
                    .id(SharedString::from(format!("{id}:{}", found.key)))
                    .group(lit.clone())
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(look.length(token::H_CONTROL_SM))
                    .rounded(look.length(token::RADIUS_SM))
                    .cursor_pointer()
                    .tooltip(tip(format!("{said} ({shortcut})")))
                    .child(glyph(look, icon, Size::Small, look.color(token::FG_MUTED)).group_hover(lit, |style| style.text_color(look.color(token::FG_DEFAULT))))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.judge_settle(ix, &plan_key, &found, how, window, cx);
                    })),
                Role::Button,
                said,
            )
        };
        let act = |id: &'static str, said: &'static str, tone: Tone, hint: &'static str, how: JudgeNoteHow, shortcut: &'static str| {
            let (found, plan_key) = (found.clone(), plan_key.clone());
            labelled(
                button(look, SharedString::from(format!("{id}:{}", found.key)), said, tone, false, None, true)
                    .tooltip(tip(format!("{hint} ({shortcut})")))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.judge_settle(ix, &plan_key, &found, how, window, cx);
                    })),
                Role::Button,
                said,
            )
        };
        let raised = at.raised_on();
        let name = match &raised {
            Some(raised) => format!("Finding raised on plan {raised}: {}", note.claim),
            None => format!("Finding: {}", note.claim),
        };
        let flip = |key: &String| {
            let key = key.clone();
            cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                cx.stop_propagation();
                this.flip_note(ix, &key, cx);
            })
        };
        let chevron = labelled(
            div()
                .id(SharedString::from(format!("note-fold:{}", found.key)))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .w(look.length(token::H_CONTROL_SM))
                .h(look.length(token::H_CONTROL))
                .rounded(look.length(token::RADIUS_SM))
                .cursor_pointer()
                .child(super::rows::chevron(look, open))
                .on_click(flip(&open_key)),
            Role::Button,
            format!("{} {}", if open { "Close" } else { "Open" }, note.claim),
        );
        let judge = judged.then(|| {
            let judge = crate::judge_types::name_of(at.reading);
            labelled(
                div()
                    .id(SharedString::from(format!("note-judge:{}", found.key)))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .w(judge_wide)
                    .h(look.length(token::H_CONTROL))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_MUTED))
                    .child(div().flex_none().size(look.length(token::SPACE_2)).rounded_full().bg(judge_hue(at.reading, look)))
                    .child(div().min_w_0().truncate().child(SharedString::from(judge.clone()))),
                Role::Group,
                format!("From {judge}"),
            )
        });
        let claim = div()
            .id(SharedString::from(format!("claim:{}", found.key)))
            .flex_1()
            .min_w_0()
            .py(line_pad)
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(look.color(token::STATUS_AWAITING_REVIEW))
            .cursor_pointer()
            .when(!open, |claim| claim.truncate().tooltip(tip(note.claim.clone())))
            .child(SharedString::from(note.claim.clone()))
            .on_click(flip(&open_key));
        let mark = raised.map(|raised| {
            labelled(
                div()
                    .id(SharedString::from(format!("raised:{}", found.key)))
                    .flex_none()
                    .flex()
                    .items_center()
                    .h(look.length(token::H_CONTROL))
                    .font_family(mono(look))
                    .text_size(look.length(token::TEXT_2XS))
                    .text_color(look.color(token::FG_SUBTLE))
                    .tooltip(tip(format!("Raised on plan {raised}")))
                    .child(SharedString::from(raised.clone())),
                Role::Group,
                format!("Raised on plan {raised}"),
            )
        });
        let acts = labelled(
            div()
                .id(SharedString::from(format!("finding-acts:{}", found.key)))
                .flex_none()
                .flex()
                .items_center()
                // Folded, the answers are two icons waiting unseen at the row's end until the pointer or the keys come to
                // the note, when the claim gives up their width; the rest of the time the claim has the row's width. They
                // stay in the tree, so VoiceOver and the keys still reach them.
                .when(!open, |acts| {
                    acts.absolute()
                        .top_0()
                        .right(look.length(token::SPACE_2))
                        .w(acts_wide)
                        .h(look.length(token::H_CONTROL))
                        .justify_end()
                        .gap(look.length(token::SPACE_1))
                        .child(icon_act("finding-send", "Send to Job", "send", JudgeNoteHow::Sent, shortcut_of("judge_note_send")))
                        .child(icon_act("finding-dismiss", "Dismiss", "ban", JudgeNoteHow::Dismissed, shortcut_of("judge_note_dismiss")))
                })
                .when(!open && !focused, |acts| acts.opacity(0.).group_hover(hover.clone(), |style| style.opacity(1.)))
                // Opened, they are words under what the note says, so the claim has the card's width to wrap in.
                .when(open, |row| {
                    row.gap(look.length(token::SPACE_2))
                        .pl(indent)
                        .child(act("finding-send", "Send to Job", Tone::Secondary, "Goes to the Job as your message", JudgeNoteHow::Sent, shortcut_of("judge_note_send")))
                        .child(act("finding-dismiss", "Dismiss", Tone::Ghost, "Leaves it unsent", JudgeNoteHow::Dismissed, shortcut_of("judge_note_dismiss")))
                }),
            Role::Group,
            "Answers",
        );
        let (beside, under) = if open { (None, Some(acts)) } else { (Some(acts), None) };
        let head = div()
            .id(SharedString::from(format!("note-head:{}", found.key)))
            .flex()
            .items_start()
            .gap(look.length(token::SPACE_2))
            .min_w_0()
            .when(!open && focused, |head| head.pr(acts_wide + look.length(token::SPACE_2)))
            .when(!open, |head| head.group_hover(hover.clone(), |style| style.pr(acts_wide + look.length(token::SPACE_2))))
            .child(chevron)
            .children(judge)
            .child(claim)
            .children(mark)
            .children(beside);
        let body = open.then(|| self.note_body(at, note, &found.key, &all_key, whole, indent, look, cx));
        labelled(
            div()
                .id(SharedString::from(found.key.clone()))
                .group(hover)
                .track_focus(&spot.focus)
                .relative()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .min_w_0()
                .pl(look.length(token::SPACE_1))
                .pr(look.length(token::SPACE_2))
                .when(open, |row| row.pb(look.length(token::SPACE_2)))
                .rounded(look.length(token::RADIUS_MD))
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .focus(|style| style.bg(look.color(token::BG_HOVER)))
                .on_mouse_down(MouseButton::Left, {
                    let focus = spot.focus.clone();
                    move |_, window, cx| {
                        window.focus(&focus, cx);
                    }
                })
                .child(head)
                .children(body)
                .children(under),
            Role::Group,
            name,
        )
        .into_any_element()
    }

    /// What an opened note says under its claim, from `indent` in: Expected, Found and Who it hurts, each held to two lines
    /// until Read all, then the files it cites.
    #[allow(clippy::too_many_arguments)]
    fn note_body(&self, at: &Pinned, note: &JudgeNote, key: &str, all_key: &str, whole: bool, indent: gpui::Pixels, look: &Look, cx: &Context<Self>) -> AnyElement {
        let ix = at.ix;
        let fields: Vec<(&'static str, &String)> = [("Expected", &note.expected), ("Found", &note.found), ("Who it hurts", &note.impact)]
            .into_iter()
            .filter_map(|(label, value)| value.as_ref().filter(|value| !value.trim().is_empty()).map(|value| (label, value)))
            .collect();
        let rows = fields.iter().map(|(label, value)| {
            labelled(
                div()
                    .id(SharedString::from(format!("note-{label}:{key}")))
                    .flex()
                    .items_start()
                    .gap(look.length(token::SPACE_3))
                    .min_w_0()
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_SM))
                    .child(div().flex_none().w(look.length(token::SPACE_12) * 2.).text_color(look.color(token::FG_MUTED)).child(*label))
                    .child(div().flex_1().min_w_0().text_color(look.color(token::FG_DEFAULT)).when(!whole, |value| value.line_clamp(2).text_ellipsis()).child(SharedString::from((*value).clone()))),
                Role::Group,
                format!("{label}: {value}"),
            )
        });
        let read_all = (!fields.is_empty()).then(|| {
            let said = if whole { "Show less" } else { "Read all" };
            let all_key = all_key.to_string();
            labelled(
                div()
                    .id(SharedString::from(format!("note-read-all:{key}")))
                    .flex_none()
                    .self_start()
                    .text_size(look.length(token::TEXT_2XS))
                    .line_height(look.length(token::LEADING_2XS))
                    .text_color(look.color(token::ACCENT))
                    .cursor_pointer()
                    .hover(|style| style.underline())
                    .child(said)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.flip_note(ix, &all_key, cx);
                    })),
                Role::Button,
                said,
            )
        });
        // The place it says it is, as the note gives it, then each file it cites, once each.
        let mut cites: Vec<&String> = note.r#where.iter().filter(|place| !at.names_itself(place)).collect();
        for cite in &note.cites {
            if !cites.contains(&cite) {
                cites.push(cite);
            }
        }
        let chips = (!cites.is_empty()).then(|| {
            labelled(
                div()
                    .id(SharedString::from(format!("cites:{key}")))
                    .flex()
                    .flex_wrap()
                    .gap(look.length(token::SPACE_1))
                    .min_w_0()
                    .children(cites.iter().enumerate().map(|(nth, path)| {
                        labelled(
                            div()
                                .id(SharedString::from(format!("cite:{key}:{nth}")))
                                // A path is never broken inside its name: one line, cut short, whole on hover (`ConcernCites`).
                                .min_w_0()
                                .max_w_full()
                                .truncate()
                                .px(look.length(token::SPACE_2))
                                .rounded(look.length(token::RADIUS_SM))
                                .border(look.length(token::BORDER_WIDTH))
                                .border_color(look.color(token::BORDER_DEFAULT))
                                .bg(look.color(token::BG_SUNKEN))
                                .font_family(mono(look))
                                .text_size(look.length(token::TEXT_2XS))
                                .line_height(look.length(token::LEADING_SM))
                                .text_color(look.color(token::FG_DEFAULT))
                                .tooltip(tip((*path).clone()))
                                .child(SharedString::from((*path).clone())),
                            Role::ListItem,
                            (*path).clone(),
                        )
                    })),
                Role::List,
                "Cites",
            )
        });
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .min_w_0()
            .pl(indent)
            .children(rows)
            .children(read_all)
            .children(chips)
            .into_any_element()
    }

    /// A note acted on, as one muted line: a mark with its tooltip, then the claim.
    fn settled_row(&self, at: &Pinned, note: &JudgeNote, how: JudgeNoteHow, look: &Look) -> AnyElement {
        let (icon, said) = match how {
            JudgeNoteHow::Sent => ("arrow-right", "Sent"),
            JudgeNoteHow::Dismissed => ("ban", "Dismissed"),
        };
        let id = format!("settled:{}:{}", at.reading.id, note.id);
        labelled(
            div()
                .id(SharedString::from(id.clone()))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_2))
                .py(look.length(token::SPACE_1))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_SUBTLE))
                .child(
                    div()
                        .id(SharedString::from(format!("{id}:mark")))
                        .flex_none()
                        .w(look.length(token::SPACE_4))
                        .tooltip(tip(said))
                        .child(glyph(look, icon, Size::Small, look.color(token::FG_MUTED))),
                )
                .child(div().min_w_0().truncate().child(SharedString::from(note.claim.clone()))),
            Role::Group,
            format!("Finding {}: {}", said.to_lowercase(), note.claim),
        )
        .into_any_element()
    }

    /// What a group's chip opens to: the notes on the group itself, then each task a note names, in the plan's order, under
    /// a muted line of the task's words. Every note stands; the press already asked for them.
    pub(super) fn group_findings(&self, at: &[Pinned], group: &SessionPlanGroup, page: &Page, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let first = at.first()?;
        if !page.cards.opened.contains(&group_key(first.key, &group.id)) {
            return None;
        }
        let list = |one: &Pinned, notes: Vec<&JudgeNote>, subject: &str| self.listed(one, notes, format!("Findings on {subject} from {}", crate::judge_types::name_of(one.reading)), true, page, look, cx);
        let own: Vec<AnyElement> = at.iter().filter_map(|one| list(one, one.at(&group.id), &group.title)).collect();
        let tasks: Vec<AnyElement> = group
            .tasks
            .iter()
            .filter_map(|task| {
                let lists: Vec<AnyElement> = at.iter().filter_map(|one| list(one, one.at(&task.id), &task.text)).collect();
                (!lists.is_empty()).then(|| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_1))
                        .min_w_0()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .pl(look.length(token::SPACE_1))
                                .pt(look.length(token::SPACE_1))
                                .text_size(look.length(token::TEXT_2XS))
                                .line_height(look.length(token::LEADING_2XS))
                                .text_color(look.color(token::FG_MUTED))
                                .child(SharedString::from(task.text.clone())),
                        )
                        .children(lists)
                        .into_any_element()
                })
            })
            .collect();
        if own.is_empty() && tasks.is_empty() {
            return None;
        }
        Some(
            div()
                .id(SharedString::from(format!("anchored:{}:{}", first.key, group.id)))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .min_w_0()
                .mt(look.length(token::SPACE_1))
                .mb(look.length(token::SPACE_2))
                .children(own)
                .children(tasks)
                .into_any_element(),
        )
    }
}

/// The key a group's chip keeps its open state under, with the card's other folds.
fn group_key(card: &str, group: &str) -> String {
    format!("notes-open:{card}:{group}")
}

/// The key the whole plan's chip keeps its open state under.
fn whole_key(card: &str) -> String {
    format!("notes-whole:{card}")
}

/// The parts of the plan a group's chip counts the notes of: the group, then its tasks.
fn parts_of(group: &SessionPlanGroup) -> Vec<Option<&str>> {
    std::iter::once(Some(group.id.as_str())).chain(group.tasks.iter().map(|task| Some(task.id.as_str()))).collect()
}

/// What a chip says of the notes behind it: how many wait and how many are answered, the judges with one waiting, and
/// the first waiting in the order the chip opens to them.
struct Tally<'a> {
    waiting: usize,
    answered: usize,
    judges: Vec<&'a JudgeReading>,
    first: Option<String>,
}

/// The notes on `parts`, each judge's in turn on each part; `None` is the plan as a whole.
fn tally<'a>(at: &[Pinned<'a>], parts: &[Option<&str>], page: &Page) -> Tally<'a> {
    let mut tally = Tally { waiting: 0, answered: 0, judges: Vec::new(), first: None };
    for part in parts {
        for one in at {
            let notes = match part {
                None => one.whole(),
                Some(id) => one.at(id),
            };
            for note in notes {
                if how_of(page, one.reading, note).is_some() {
                    tally.answered += 1;
                    continue;
                }
                tally.waiting += 1;
                tally.first.get_or_insert_with(|| finding_key(one, note));
                let judge = crate::judge_types::judge_of(one.reading);
                if !tally.judges.iter().any(|seen| crate::judge_types::judge_of(seen) == judge) {
                    tally.judges.push(one.reading);
                }
            }
        }
    }
    tally
}

/// The key a note's row is focused and moved through by.
fn finding_key(at: &Pinned, note: &JudgeNote) -> String {
    format!("finding:{}:{}{}", at.reading.id, note.id, if at.twin { ":judged" } else { "" })
}

/// A judge's own hue: a chart hue picked by the judge's id, so a judge keeps its colour on every card and two judges tell
/// apart. Orange and amber are left out: a note waiting is amber already.
pub(super) fn judge_hue(reading: &JudgeReading, look: &Look) -> gpui::Hsla {
    let series = [token::CHART_1, token::CHART_3, token::CHART_5, token::CHART_6];
    let at = crate::judge_types::judge_of(reading).bytes().fold(0usize, |sum, byte| sum.wrapping_mul(31).wrapping_add(usize::from(byte))) % series.len();
    look.color(series[at])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(wire: &str) -> JudgeReading {
        ipc::decode::<JudgeReading>("a reading", wire.as_bytes()).expect("a reading")
    }

    const DONE: &str = r#"{"id":"r1","artifact":{"kind":"plan","id":"2","title":"Plan v2"},"prompt":"","state":"done","asked_at":"2026-11-09T10:00:00Z","read":false,
        "notes":[{"id":"n1","claim":"No rollback"},{"id":"n2","about":"g1","claim":"Slow"},{"id":"n3","about":"gone","claim":"Stale"}]}"#;

    #[test]
    fn an_unread_reading_with_notes_waiting_shows_the_dot() {
        let one = reading(DONE);
        assert_eq!(press_of(Some(&one), false, |_| true), Press::Unread);
        assert_eq!(press_of(Some(&one), false, |_| false), Press::Idle);
    }

    #[test]
    fn a_reading_with_no_notes_is_a_clean_check_and_a_press_in_flight_is_reading() {
        let clean = reading(&DONE.replace(
            r#""notes":[{"id":"n1","claim":"No rollback"},{"id":"n2","about":"g1","claim":"Slow"},{"id":"n3","about":"gone","claim":"Stale"}]"#,
            r#""notes":[]"#,
        ));
        assert_eq!(press_of(Some(&clean), false, |_| true), Press::Clean);
        assert_eq!(press_of(Some(&clean), true, |_| true), Press::Reading);
        assert_eq!(press_of(None, false, |_| true), Press::Idle);
    }

    #[test]
    fn a_failed_reading_is_never_a_result() {
        let failed = reading(&DONE.replace(r#""state":"done""#, r#""state":"failed","failed":"The call timed out""#));
        assert_eq!(press_of(Some(&failed), false, |_| true), Press::Failed);
    }

    fn plan(groups: &str) -> SessionPlan {
        let wire = format!(r#"{{"version":2,"summary":"","recorded_at":"2026-11-09T10:00:00Z","approved":false,"scope":[],"groups":[{groups}]}}"#);
        ipc::decode::<SessionPlan>("a plan", wire.as_bytes()).expect("a plan")
    }

    #[test]
    fn a_note_about_a_part_the_plan_no_longer_holds_is_about_the_plan() {
        let one = reading(DONE);
        let plan = plan(r#"{"id":"g1","agent":"a","title":"G","paths":[],"tasks":[{"id":"t1","text":"T","state":"open"}]}"#);
        let pinned = Pinned::new(0, "plan:v2", Some(&one), &plan).expect("a finished reading");
        let whole: Vec<&str> = pinned.whole().iter().map(|note| note.id.as_str()).collect();
        assert_eq!(whole, ["n1", "n3"]);
        assert_eq!(pinned.at("g1").len(), 1);
        assert!(pinned.at("t1").is_empty());
    }

    #[test]
    fn a_reading_still_going_pins_nothing() {
        let going = reading(&DONE.replace(r#""state":"done""#, r#""state":"reading""#));
        assert!(Pinned::new(0, "plan:v2", Some(&going), &plan("")).is_none());
    }

    /// A reading of plan `version`, its notes given as `id:about` with `!` before the id of one already settled.
    fn plan_reading_of(version: u32, notes: &[&str]) -> JudgeReading {
        let notes: Vec<String> = notes
            .iter()
            .map(|note| {
                let (settled, note) = note.strip_prefix('!').map_or((false, *note), |rest| (true, rest));
                let (id, about) = note.split_once(':').map_or((note, None), |(id, about)| (id, Some(about)));
                let about = about.map(|about| format!(r#""about":"{about}","#)).unwrap_or_default();
                let settled = if settled { r#","settled":{"how":"sent","at":"2026-11-09T11:00:00Z"}"# } else { "" };
                format!(r#"{{"id":"{id}",{about}"claim":"Claim {id}"{settled}}}"#)
            })
            .collect();
        reading(
            &DONE
                .replace(r#""id":"r1""#, &format!(r#""id":"r{version}""#))
                .replace(r#""id":"2","title":"Plan v2""#, &format!(r#""id":"{version}","title":"Plan v{version}""#))
                .replace(r#"[{"id":"n1","claim":"No rollback"},{"id":"n2","about":"g1","claim":"Slow"},{"id":"n3","about":"gone","claim":"Stale"}]"#, &format!("[{}]", notes.join(","))),
        )
    }

    fn record_of(readings: Vec<JudgeReading>) -> SessionRecord {
        let mut record = crate::mock::jobs("jobs-screens").expect("the fixture decodes").into_iter().next().expect("a Job");
        record.judge_readings = readings;
        record
    }

    #[test]
    fn a_new_plan_version_keeps_the_open_notes_of_earlier_readings() {
        let mut failed = plan_reading_of(1, &["f1"]);
        failed.state = JudgeState::Failed;
        let mut whole = plan_reading_of(1, &["j1"]);
        whole.artifact.kind = JudgeKind::Job;
        let record = record_of(vec![plan_reading_of(2, &["a1", "!a2"]), plan_reading_of(1, &["!b1", "b2"]), plan_reading_of(3, &["c1"]), plan_reading_of(4, &["!d1"]), failed, whole]);
        let ids = |version| earlier_plan_readings(&record, version).iter().map(|one| one.id.clone()).collect::<Vec<_>>();
        // Oldest first; the current version's own reading, a later one, a failed one and the whole Job's are not carried.
        assert_eq!(ids(3), ["r1", "r2"]);
        assert_eq!(ids(2), ["r1"]);
        assert!(ids(1).is_empty());
        // A version whose every note is settled carries nothing.
        assert_eq!(ids(5), ["r1", "r2", "r3"]);
        assert!(earlier_plan_readings(&record_of(vec![plan_reading_of(2, &["!a1", "!a2"])]), 3).is_empty());
    }

    #[test]
    fn an_earlier_versions_notes_stand_on_the_card_while_they_wait_and_send_by_their_own_reading() {
        let earlier = plan_reading_of(2, &["n1", "n2:g1", "n3:gone", "!n4"]);
        let plan = plan(r#"{"id":"g1","agent":"a","title":"G","paths":[],"tasks":[{"id":"t1","text":"T","state":"open"}]}"#);
        // The current version has no reading at all: its earlier notes still stand.
        let on_card = Pinned::on_card(0, "plan:v3", &[], &[&earlier], &plan);
        assert_eq!(on_card.len(), 1);
        let carried = &on_card[0];
        assert_eq!(carried.raised_on().as_deref(), Some("v2"));
        assert_eq!(carried.whole().iter().map(|note| note.id.as_str()).collect::<Vec<_>>(), ["n1", "n3"], "a part the plan lost is listed with the plan's own, and a settled note is not drawn");
        assert_eq!(carried.at("g1").iter().map(|note| note.id.as_str()).collect::<Vec<_>>(), ["n2"], "a part the plan still holds keeps it");
        assert_eq!(carried.reading.id, "r2");
        // The current reading comes first and is never marked.
        let current = plan_reading_of(3, &["!c1", "c2"]);
        let on_card = Pinned::on_card(0, "plan:v3", &[&current], &[&earlier], &plan);
        assert_eq!(on_card.len(), 2);
        assert_eq!(on_card[0].raised_on(), None);
        assert_eq!(on_card[0].whole().len(), 2, "this version's own settled note stays as a muted line");
        assert_eq!(on_card[1].raised_on().as_deref(), Some("v2"));
    }

    /// `reading` as judge type `judge`, named `name`, with its own id.
    fn as_judge(mut reading: JudgeReading, judge: &str, name: &str) -> JudgeReading {
        reading.id = format!("{}-{judge}", reading.id);
        reading.judge = Some(judge.to_string());
        reading.judge_name = Some(name.to_string());
        reading
    }

    #[test]
    fn each_judges_reading_of_the_plan_pins_its_own_notes() {
        let code = as_judge(plan_reading_of(3, &["c1", "c2:g1"]), "code", "Code");
        let adversarial = as_judge(plan_reading_of(3, &["a1"]), "adversarial", "Adversarial");
        let record = record_of(vec![code, adversarial, plan_reading_of(2, &["!e1"])]);
        let readings = plan_version_readings(&record, 3);
        assert_eq!(readings.iter().map(|one| one.id.as_str()).collect::<Vec<_>>(), ["r3-adversarial", "r3-code"], "one a judge, in the order of their names, and no other version's");
        let plan = plan(r#"{"id":"g1","agent":"a","title":"G","paths":[],"tasks":[]}"#);
        let on_card = Pinned::on_card(0, "plan:v3", &readings, &[], &plan);
        let whole: Vec<Vec<&str>> = on_card.iter().map(|one| one.whole().iter().map(|note| note.id.as_str()).collect()).collect();
        assert_eq!(whole, [vec!["a1"], vec!["c1"]], "neither judge's notes hide the other's");
        assert_eq!(on_card[1].at("g1").len(), 1, "and each stands at the part it is about");
    }

    #[test]
    fn several_judges_make_one_press_that_waits_on_notes_before_it_says_clean() {
        assert_eq!(press_of_all(&[Press::Clean, Press::Unread]), Press::Unread, "one judge's notes waiting is the press's dot");
        assert_eq!(press_of_all(&[Press::Unread, Press::Reading]), Press::Reading, "one judge reading is the press reading");
        assert_eq!(press_of_all(&[Press::Clean, Press::Clean]), Press::Clean, "nothing missed only where no judge missed anything");
        assert_eq!(press_of_all(&[Press::Clean, Press::Failed]), Press::Idle, "a failed judge leaves no check");
        assert_eq!(press_of_all(&[Press::Failed, Press::Failed]), Press::Failed);
        assert_eq!(press_of_all(&[]), Press::Idle);
    }

    #[test]
    fn a_press_waits_on_the_judge_it_asked_and_not_on_another() {
        let code = as_judge(reading(DONE), "code", "Code");
        let adversarial = as_judge(reading(DONE), "adversarial", "Adversarial");
        let asked = |judge: &str, held: Option<&str>| Answer::Judging { judge: judge.to_string(), held: held.map(str::to_string) };
        let both = [&adversarial, &code];
        assert!(judging_in(Some(&asked("code", Some("r1-code"))), &both), "Code's reading is still the one it held");
        assert!(!judging_in(Some(&asked("code", None)), &both), "Code read for the first time: its reading came");
        assert!(judging_in(Some(&asked("security", None)), &both), "a judge with no reading yet is still reading, whoever else has read");
        assert!(!judging_in(Some(&asked("adversarial", Some("an-older-one"))), &both), "Adversarial's new reading answers it");
        assert!(!judging_in(None, &both));
    }

    #[test]
    fn open_notes_of_earlier_versions_count_as_waiting_on_the_press() {
        assert_eq!(with_earlier(Press::Idle, Some(true)), Press::Unread);
        assert_eq!(with_earlier(Press::Clean, Some(true)), Press::Unread);
        assert_eq!(with_earlier(Press::Idle, Some(false)), Press::Idle, "read already: no dot");
        assert_eq!(with_earlier(Press::Clean, Some(false)), Press::Idle, "nothing missed would be untrue");
        assert_eq!(with_earlier(Press::Clean, None), Press::Clean);
        assert_eq!(with_earlier(Press::Reading, Some(true)), Press::Reading);
        assert_eq!(with_earlier(Press::Failed, Some(true)), Press::Failed);
    }

    #[test]
    fn a_note_placed_on_its_own_pull_request_names_no_place() {
        let one = reading(DONE);
        let pinned = Pinned::whole_job(0, "ledger:pr:2418", &one).expect("a finished reading");
        assert!(pinned.names_itself("#2418"));
        assert!(!pinned.names_itself("#2419"));
        assert!(!pinned.names_itself("crates/api/src/auth/tokens.rs:41"));
        let plan = Pinned::whole_job(0, "plan:v2", &one).expect("a finished reading");
        assert!(!plan.names_itself("#2418"));
    }

    /// `plan-two-judges`' first Job, its plan waiting with Adversarial's and Code's notes, read whole in the review sheet, in a
    /// window tall enough for the track.
    fn two_judges_plan(cx: &mut gpui::TestAppContext) -> &mut gpui::VisualTestContext {
        two_judges_view(cx, |_| {}).1
    }

    /// The plan asks first, so it is a line on the Needs you card: Read it opens its track in the sheet.
    fn two_judges_view(cx: &mut gpui::TestAppContext, tune: impl FnOnce(&mut Vec<SessionRecord>)) -> (Entity<JobView>, &mut gpui::VisualTestContext) {
        let (view, cx) = super::super::parts_fold::rooted_job(cx, "plan-two-judges", "mock-01", gpui::size(gpui::px(1440.), gpui::px(6000.)), tune);
        press(cx, Role::Button, "Read it");
        (view, cx)
    }

    fn press(cx: &mut gpui::VisualTestContext, role: Role, name: &str) {
        let at = cx
            .update(|window, cx| cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().rev().find(|one| one.role == role && one.name == name).map(|one| one.bounds))
            .unwrap_or_else(|| panic!("{name} was not drawn"));
        cx.simulate_click(at.center(), gpui::Modifiers::none());
        super::super::parts_fold::redraw(cx);
    }

    const WIRE: &str = "The plan adds a field to the wire without a protocol bump or a default for an older Fleet";

    /// The notes drawn and waiting, by their claims.
    fn waiting_drawn(cx: &mut gpui::VisualTestContext) -> Vec<String> {
        super::super::parts_fold::drawn_like(cx, Role::Group, "Finding: ")
    }

    #[gpui::test]
    fn a_group_with_notes_shows_its_count_and_no_note_until_its_chip_is_pressed(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, drawn_like};
        let (view, cx) = two_judges_view(cx, |_| {});
        let group = "Chip reads the stale state";
        assert!(drawn(cx, Role::Button, &format!("7 notes on {group}")), "the group's own notes and its tasks' still waiting, counted on its row");
        assert!(drawn(cx, Role::Button, "1 note on Write it down"));
        assert!(drawn(cx, Role::Button, "2 notes on the whole plan"), "the whole plan's line carries a chip of its own");
        assert!(waiting_drawn(cx).is_empty() && drawn_like(cx, Role::Group, "Finding dismissed").is_empty(), "no note stands until its chip opens");
        assert!(drawn_like(cx, Role::Group, "Notes from").is_empty(), "and no judge has a band");

        press(cx, Role::Button, &format!("7 notes on {group}"));
        let waiting = waiting_drawn(cx);
        assert_eq!(waiting.len(), 7, "the chip opens to its own notes: {waiting:?}");
        assert!(drawn(cx, Role::Group, "Finding: The tooltip names a figure no row carries yet"), "a task's notes stand under its words");
        assert!(drawn(cx, Role::Group, "Finding dismissed: A row refreshed mid-press shows the old colour"), "a settled note stands as its muted line");
        assert!(drawn(cx, Role::Group, "From Adversarial") && drawn(cx, Role::Group, "From Code"), "each note names its judge in its column");
        let (opened, first, order) = cx.update(|window, cx| {
            let page = view.read(cx).pages.get(&SharedString::from("mock-01")).expect("the Job's page");
            let first = page.keys.found_focused(window).map(|at| page.keys.found_all()[at].note.clone());
            let order: Vec<String> = page.keys.found_all().into_iter().map(|one| one.note).collect();
            (page.cards.opened.iter().any(|key| key.contains(":step:g1")), first, order)
        });
        assert!(!opened, "the press on the chip leaves the row folded");
        assert_eq!(first.as_deref(), Some("a2"), "the keys pass to the first note, of {order:?}");

        press(cx, Role::Button, &format!("7 notes on {group}"));
        assert!(waiting_drawn(cx).is_empty(), "a second press shuts it");
    }

    #[gpui::test]
    fn a_pressed_chip_shows_every_note_with_none_folded(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, drawn_like};
        let cx = two_judges_plan(cx);
        press(cx, Role::Button, "7 notes on Fleet reports how far behind");
        assert_eq!(waiting_drawn(cx).len(), 7);
        assert!(drawn(cx, Role::Group, "Finding: A fetch that fails leaves the old count with no mark that it is old"));
        assert!(drawn(cx, Role::Group, "Finding: behind_by is a u32 that git can overflow on a long-lived fork"), "past three a judge's notes still stand");
        assert!(drawn_like(cx, Role::Button, "").iter().all(|name| !name.contains("more note")), "no row folds the rest");
        assert!(drawn(cx, Role::Button, "Send to Job"), "each note keeps its answers in the tree while they are unseen");
    }

    #[gpui::test]
    fn the_whole_plan_line_opens_to_its_notes(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::drawn;
        let cx = two_judges_plan(cx);
        assert!(!drawn(cx, Role::Group, &format!("Finding: {WIRE}")));
        press(cx, Role::Button, "2 notes on the whole plan");
        assert!(drawn(cx, Role::Group, &format!("Finding: {WIRE}")), "Code's note on the whole plan");
        assert!(drawn(cx, Role::Group, "Finding: The plan never says what the chip shows while Fleet is still counting how far behind the branch is"), "and Adversarial's");
        assert_eq!(waiting_drawn(cx).len(), 2, "and no group's");
    }

    #[gpui::test]
    fn a_group_whose_notes_are_all_answered_keeps_a_muted_chip(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::drawn;
        let (_view, cx) = two_judges_view(cx, |jobs| {
            let one = jobs.iter_mut().find(|one| one.id.as_str() == "mock-01").expect("the Job");
            let settled = one.judge_readings.iter().flat_map(|reading| &reading.notes).find(|note| note.id == "a6").and_then(|note| note.settled.clone());
            let code = one.judge_readings.iter_mut().find(|reading| reading.id == "reading-plan-code").expect("Code's reading");
            code.notes.iter_mut().find(|note| note.id == "c10").expect("the note on Write it down").settled = settled;
        });
        assert!(drawn(cx, Role::Button, "1 answered on Write it down"));
        press(cx, Role::Button, "1 answered on Write it down");
        assert!(drawn(cx, Role::Group, "Finding dismissed: The page describes amber without the tooltip's words"), "the answered note can still be read");
    }

    #[gpui::test]
    fn a_note_is_one_line_until_it_opens(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::drawn;
        let cx = two_judges_plan(cx);
        press(cx, Role::Button, "2 notes on the whole plan");
        assert!(drawn(cx, Role::Group, &format!("Finding: {WIRE}")), "the note waits");
        assert!(drawn(cx, Role::Button, &format!("Open {WIRE}")), "folded, with a press that opens it");
        assert!(!drawn(cx, Role::Button, "Read all"), "nothing opened yet");
        assert!(!drawn(cx, Role::ListItem, "crates/ipc/src/protocol.rs"), "its cites wait inside it");

        press(cx, Role::Button, &format!("Open {WIRE}"));
        assert!(drawn(cx, Role::Button, &format!("Close {WIRE}")), "open, the press folds it again");
        assert!(drawn_starting(cx, Role::Group, "Expected: behind_by arrives"), "what was expected");
        assert!(drawn_starting(cx, Role::Group, "Who it hurts: After an update"), "and who it hurts");
        assert!(drawn(cx, Role::ListItem, "crates/ipc/src/protocol.rs"), "each cited file is a chip");
        assert!(drawn(cx, Role::Button, "Send to Job"), "its answers stay");

        press(cx, Role::Button, "Read all");
        assert!(drawn(cx, Role::Button, "Show less"), "Read all shows every line");

        press(cx, Role::Button, &format!("Close {WIRE}"));
        assert!(drawn(cx, Role::Button, &format!("Open {WIRE}")), "folded again");
        assert!(!drawn(cx, Role::Button, "Show less"));
    }

    fn drawn_starting(cx: &mut gpui::VisualTestContext, role: Role, prefix: &str) -> bool {
        !super::super::parts_fold::drawn_like(cx, role, prefix).is_empty()
    }
}
