//! A Job's workflow in the Spine, as Armada Classic's `StoryColumn` draws it: the head with the
//! workflow's name and its picker (`WorkflowHead`), and a zone for each step with Skip, Undo and Jump
//! here (`StepSkip`, `StepJump`). A plan whose groups end on gates is the workflow instead
//! (`stretches.ts`): a zone for each stretch whose gate closed, headed by the fact that closed it
//! (`GateClosed`), and Now as the stretches still to finish (`PlanChunks`).
//!
//! A pick, a skip and a jump show at once and stand until Fleet's record says otherwise; a refusal
//! takes them back and is said in a toast. The Open group is Fleet's `bridge.openGroup` setting, as
//! Classic keeps it, so hiding it hides it in both apps.

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, FixedOffset};
use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString, Window};
use ipc::{GateChecks, GateClose, GateHeld, JumpSessionStep, PlanGate, SessionId, SessionPlanGroup, SessionRecord, SetSessionWorkflow, SkipSessionStep};

use super::head::{below_left, drawn, tip};
use super::rows::{glyph, Size};
use super::side::Stands;
use super::JobView;
use crate::dropdown::Entry;
use crate::labels::labelled;
use crate::look::{token, Look};

/// The workflow a Job follows and where it is, as Classic's `workflowOf` and `WorkflowHead` read it.
pub(super) struct Work {
    /// The workflow's name where the Job follows one: the one Fleet holds, else its id.
    pub(super) name: Option<String>,
    /// Its steps' words, in order. Empty where Fleet does not hold the workflow.
    pub(super) steps: Vec<String>,
    /// The step the Job is at. Fleet leaves it off after the last step's pull request merged.
    pub(super) at: Option<usize>,
    /// When the Job came to each step it visited.
    pub(super) visits: Vec<(usize, String)>,
    pub(super) skipped: HashSet<usize>,
    /// Workflows are off on this machine (`features.workflows`).
    pub(super) off: bool,
    /// The picker is offered: a hosted Job, with Fleet's workflows read.
    pub(super) picking: bool,
    /// The workflow the picker has ticked, by id.
    pub(super) chosen: Option<String>,
    /// The proposer picked it and nobody has changed it since.
    pub(super) proposed: bool,
    /// The Job carries a proposal.
    pub(super) proposal: bool,
    /// What the picker offers: the workflows of the Job's repository, and those of none.
    pub(super) choices: Vec<(String, String)>,
    /// What the held workflow ends in, as Fleet resolves it (`landsOf`).
    pub(super) lands: Option<ipc::Lands>,
}

impl Work {
    /// The zones are the workflow's steps (`stepped`).
    pub(super) fn stepped(&self) -> bool {
        !self.off && !self.steps.is_empty() && self.at.is_some()
    }

    /// The workflow names a step so: a step of the route by that name is that step, not a second row.
    pub(super) fn names(&self, label: &str) -> bool {
        self.steps.iter().any(|step| step.eq_ignore_ascii_case(label))
    }

    /// The head stands at the top of the Spine: on a workflow, or with a proposal and the picker
    /// offered (`StoryColumn` 538-543). A Job on none and with no proposal has no head.
    pub(super) fn head(&self) -> bool {
        !self.off && (self.name.is_some() || (self.proposal && self.picking))
    }

    pub(super) fn state(&self, step: usize) -> StretchState {
        match self.at {
            Some(at) if step < at => StretchState::Done,
            Some(at) if step == at => StretchState::Now,
            _ => StretchState::Next,
        }
    }
}

/// Where a step or a stretch stands (`stateOf`, `StretchState`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum StretchState {
    Done,
    Now,
    Next,
}

/// A stretch's gate, as its last group carries it.
#[derive(Clone)]
pub(super) struct Gate {
    pub(super) kind: PlanGate,
    pub(super) closed: Option<GateClose>,
    pub(super) checks: Option<GateChecks>,
    /// The Job is held on this gate, waiting on him: since when.
    pub(super) held: Option<String>,
}

/// One run of groups up to a gate (`Stretch`).
pub(super) struct Stretch<'a> {
    pub(super) groups: Vec<&'a SessionPlanGroup>,
    pub(super) gate: Option<Gate>,
    pub(super) state: StretchState,
}

/// Whether the plan carries gates at all (`gated`).
pub(super) fn gated(groups: &[SessionPlanGroup]) -> bool {
    groups.iter().any(|group| group.gate != PlanGate::None)
}

/// The plan read as gates: each run of groups up to the next gate is one stretch, and the Job is in
/// the first stretch whose gate is open (`stretchesOf`).
pub(super) fn stretches_of<'a>(groups: &'a [SessionPlanGroup], held: Option<&GateHeld>) -> Vec<Stretch<'a>> {
    let mut runs: Vec<Vec<&SessionPlanGroup>> = Vec::new();
    let mut run = Vec::new();
    for group in groups {
        run.push(group);
        if group.gate != PlanGate::None {
            runs.push(std::mem::take(&mut run));
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    let mut live = false;
    runs.into_iter()
        .map(|one| {
            let end = one[one.len() - 1];
            let gate = (end.gate != PlanGate::None).then(|| Gate {
                kind: end.gate,
                closed: end.gate_closed.clone(),
                checks: end.gate_checks.clone(),
                held: held.filter(|held| held.group == end.id && end.gate_closed.is_none()).map(|held| held.since.as_str().to_string()),
            });
            let closed = gate.as_ref().is_some_and(|gate| gate.closed.is_some());
            let state = if closed {
                StretchState::Done
            } else if live {
                StretchState::Next
            } else {
                StretchState::Now
            };
            if !closed {
                live = true;
            }
            Stretch {
                groups: one,
                gate,
                state,
            }
        })
        .collect()
}

/// Where each group of a gated plan stands: where its stretch does, whatever its tasks say.
pub(super) fn gate_places(groups: &[SessionPlanGroup], held: Option<&GateHeld>) -> HashMap<String, Stands> {
    stretches_of(groups, held)
        .into_iter()
        .flat_map(|stretch| {
            let stands = match stretch.state {
                StretchState::Done => Stands::Done,
                StretchState::Now => Stands::Working,
                StretchState::Next => Stands::Coming,
            };
            stretch.groups.into_iter().map(move |group| (group.id.clone(), stands))
        })
        .collect()
}

/// What an open gate ends its stretch on, after "Ends when" (`GATE_ENDS`).
fn gate_ends(kind: PlanGate) -> &'static str {
    match kind {
        PlanGate::PlanApproved => "you approve the plan",
        PlanGate::WalkApproved => "you approve the walk",
        PlanGate::SketchApproved => "you approve the sketch",
        PlanGate::DocumentApproved => "you approve the document",
        PlanGate::YouApproved => "you approve",
        PlanGate::ChecksGreen => "Checks pass at the pushed commit",
        PlanGate::Merged => "it merges into main",
        PlanGate::JobsEnded => "every Job it started has merged or ended",
        PlanGate::None => "",
    }
}

/// A gate's glyph (`GATE_GLYPH`), from the one gate table; no gate takes the Jobs tab's link.
fn gate_glyph(kind: PlanGate) -> &'static str {
    super::workflow_card::gate_mark(kind).map_or("link", |mark| mark.glyph)
}

/// How a gate reads (`readGate`).
struct GateRead {
    said: String,
    glyph: String,
    failed: Vec<String>,
    red: Vec<String>,
}

fn read_gate(gate: &Gate) -> GateRead {
    let checks = gate.closed.is_none().then_some(gate.checks.as_ref()).flatten();
    let said = match (&gate.closed, checks) {
        (Some(closed), _) => closed.fact.clone(),
        (None, None) => format!("Ends when {}", gate_ends(gate.kind)),
        (None, Some(checks)) if checks.state == "running" => format!("Checks running at {}", checks.commit),
        (None, Some(checks)) => format!("Checks failed at {}", checks.commit),
    };
    let glyph = if gate.closed.is_some() {
        "Gate, closed by Fleet".to_string()
    } else if gate.held.is_some() {
        "Gate, the Job is held on you".to_string()
    } else {
        format!("Ends when {}", gate_ends(gate.kind))
    };
    let red_checks = checks.filter(|checks| checks.state == "red");
    GateRead {
        said,
        glyph,
        failed: red_checks.map(|checks| checks.failed.clone()).unwrap_or_default(),
        red: gate.closed.as_ref().map(|closed| closed.already_red.clone()).or_else(|| checks.map(|checks| checks.already_red.clone())).unwrap_or_default(),
    }
}

pub(super) fn parse(at: &str) -> Option<DateTime<FixedOffset>> {
    DateTime::parse_from_rfc3339(at).ok()
}

/// Index ids for a menu's dynamic rows: an entry id is `&'static str`.
pub(super) const PICKS: [&str; 24] = ["w0", "w1", "w2", "w3", "w4", "w5", "w6", "w7", "w8", "w9", "w10", "w11", "w12", "w13", "w14", "w15", "w16", "w17", "w18", "w19", "w20", "w21", "w22", "w23"];

impl JobView {
    /// The workflow the Job follows and where it is, with what he pressed that Fleet has not answered yet.
    pub(super) fn work(&self, job: &SessionRecord, cx: &gpui::App) -> Work {
        let (off, workflows) = match self.fleet.as_ref() {
            Some(fleet) => {
                let held = fleet.read(cx).held();
                (held.workflows_off, held.workflows.clone())
            }
            None => (false, Some(crate::mock::workflows())),
        };
        let side = self.pages.get(job.id.as_str()).map(|page| &page.side);
        // The workflow he picked stands until the record names another.
        let workflow = match side.and_then(|side| side.flow_pick.as_ref()) {
            Some((was, picked)) if *was == job.workflow => picked.clone(),
            _ => job.workflow.clone(),
        };
        let all = workflows.clone().unwrap_or_default();
        let held = workflow.as_ref().and_then(|id| {
            job.workflow_copy.clone().filter(|copy| copy.id.as_str() == id).or_else(|| {
                all.iter().find(|one| one.id.as_str() == id && job.manifest_id.as_ref().is_none_or(|manifest| *manifest == one.manifest_id)).or_else(|| all.iter().find(|one| one.id.as_str() == id)).cloned()
            })
        });
        let steps: Vec<String> = held.as_ref().map(|held| held.steps.iter().map(|step| step.label.clone()).collect()).unwrap_or_default();
        let at = match side.and_then(|side| side.jumped) {
            Some((was, to)) if was == job.workflow_step => Some(to),
            _ => job.workflow_step,
        }
        .map(|at| at as usize)
        .filter(|at| *at < steps.len());
        let mut skipped: HashSet<usize> = job.skipped_steps.iter().map(|step| *step as usize).collect();
        if let Some(side) = side {
            for (step, (was, now)) in &side.skips {
                let step = *step as usize;
                if skipped.contains(&step) == *was {
                    if *now {
                        skipped.insert(step);
                    } else {
                        skipped.remove(&step);
                    }
                }
            }
        }
        let choices: Vec<(String, String)> = all.iter().filter(|one| job.manifest_id.as_ref().is_none_or(|manifest| *manifest == one.manifest_id)).map(|one| (one.id.as_str().to_string(), one.name.clone())).collect();
        let unpicked = side.is_some_and(|side| side.unpicked);
        let name = held.as_ref().map(|held| held.name.clone()).or_else(|| workflow.clone());
        Work {
            name: if off { None } else { name },
            steps: if off { Vec::new() } else { steps },
            at: if off { None } else { at },
            visits: job.workflow_visits.iter().map(|visit| (visit.step as usize, visit.since.as_str().to_string())).collect(),
            skipped,
            off,
            picking: job.hosted.is_some() && workflows.is_some(),
            chosen: workflow,
            proposed: !off && !unpicked && job.proposal.as_ref().is_some_and(|proposal| proposal.picked.iter().any(|field| field.as_wire() == "workflow")),
            proposal: job.proposal.is_some(),
            choices,
            lands: if off { None } else { held.as_ref().map(|held| held.lands) },
        }
    }

    /// A plan whose groups end on gates is the workflow: approved, not being edited, with a gate.
    pub(super) fn by_gates(&self, id: &str, job: &SessionRecord) -> bool {
        job.plan.as_ref().is_some_and(|plan| plan.approved && self.plan_marks(id).is_empty() && gated(&plan.groups))
    }

    /// The workflow's name at the head of the Plan tab, with its picker where it can be changed, and the proposer's mark
    /// where he has not changed its pick (`WorkflowHead`).
    pub(super) fn workflow_named(&self, work: &Work, look: &Look, cx: &Context<Self>) -> Vec<AnyElement> {
        let name = work.chosen.as_ref().and_then(|chosen| work.choices.iter().find(|(id, _)| id == chosen)).map(|(_, name)| name.clone()).or_else(|| work.name.clone()).unwrap_or_else(|| "None".to_string());
        let title = div()
            .min_w_0()
            .truncate()
            .text_color(look.color(token::FG_DEFAULT))
            .font_family(look.font_stack(token::FONT_SANS).into_iter().next().unwrap_or_default())
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .child(SharedString::from(name.clone()));
        let key = gpui::Keystroke::parse("alt-w").ok();
        let named: AnyElement = if work.picking {
            let open = self.pop_named("Workflow", cx);
            labelled(
                div()
                    .id("workflow-pick")
                    .track_focus(&self.spine.head_plan)
                    .flex()
                    .flex_shrink(1.)
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .min_w_0()
                    .px(look.length(token::SPACE_2))
                    .py(look.length(token::SPACE_1))
                    .ml(-look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_MD))
                    .text_color(look.color(token::FG_SUBTLE))
                    .cursor_pointer()
                    .when(open, |pick| pick.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT)))
                    .hover(|style| style.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT)))
                    .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
                    .aria_expanded(open)
                    .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new("Workflow").key_binding(key.clone().map(gpui_component::kbd::Kbd::new)).build(window, cx))
                    .child(title)
                    .child(glyph(look, "chevron-down", Size::Small, look.color(token::FG_SUBTLE)))
                    .on_click(cx.listener(|this, _, window, cx| this.workflow_menu(window, cx)))
                    .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                        let keys = &event.keystroke;
                        // Enter and Space open it too, as every press on the Plan tab does.
                        if matches!(keys.key.as_str(), "down" | "enter" | "space") && !keys.modifiers.modified() {
                            this.workflow_menu(window, cx);
                            cx.stop_propagation();
                        }
                    })),
                Role::Button,
                format!("Workflow {name}"),
            )
            .into_any_element()
        } else {
            div().id("workflow-name").min_w_0().flex().tooltip(tip("Workflow".into())).child(title).into_any_element()
        };
        let proposed = work.proposed.then(|| labelled(div().id("workflow-proposed").flex_none().tooltip(tip("Picked by the proposer".into())).child(glyph(look, "lightbulb", Size::Small, look.color(token::FG_SUBTLE))), Role::Image, "Picked by the proposer").into_any_element());
        std::iter::once(named).chain(proposed).collect()
    }

    /// Whether the named menu is up.
    fn pop_named(&self, name: &str, cx: &gpui::App) -> bool {
        self.pop.as_ref().is_some_and(|pop| pop.menu.read(cx).name().as_ref() == name)
    }

    /// The picker under the head's name: None, then each workflow, the Job's ticked.
    pub(super) fn workflow_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let Some(job) = self.record(&id, cx).cloned() else { return };
        let work = self.work(&job, cx);
        if !work.picking {
            return;
        }
        let mut entries = vec![Entry::Choice { id: "none", label: "None".into(), on: work.chosen.is_none() }];
        let ids: Vec<String> = work.choices.iter().take(PICKS.len()).map(|(id, _)| id.clone()).collect();
        entries.extend(work.choices.iter().take(PICKS.len()).enumerate().map(|(at, (one, name))| Entry::Choice { id: PICKS[at], label: name.clone().into(), on: work.chosen.as_deref() == Some(one.as_str()) }));
        let at = drawn(window, cx, Role::Button, &format!("Workflow {}", work.chosen.as_ref().and_then(|chosen| work.choices.iter().find(|(id, _)| id == chosen)).map(|(_, name)| name.clone()).or(work.name.clone()).unwrap_or_else(|| "None".to_string())))
            .map_or_else(|| window.mouse_position(), below_left);
        let back = Some(self.spine.head_plan.clone());
        self.open_button_menu(
            "Workflow",
            entries,
            at,
            back,
            move |this, picked, window, cx| {
                let pick = PICKS.iter().position(|one| *one == picked).and_then(|at| ids.get(at).cloned());
                this.choose_workflow(pick, window, cx);
            },
            window,
            cx,
        );
    }

    /// A workflow picked from the head: from the next turn the Job follows it.
    pub(super) fn choose_workflow(&mut self, pick: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let Some(job) = self.record(&id, cx).cloned() else { return };
        let was = job.workflow.clone();
        if let Some(page) = self.pages.get_mut(&id) {
            page.side.flow_pick = Some((was, pick.clone()));
            page.side.unpicked = true;
        }
        cx.notify();
        let owner = id.clone();
        let body = ipc::encode(&SetSessionWorkflow { session_id: SessionId::carried(id.to_string()), workflow: pick }).map_err(|why| format!("{why:?}"));
        self.post_with(
            id,
            "/sessions/workflow",
            body,
            move |this, why, cx| {
                if let Some(page) = this.pages.get_mut(&owner) {
                    page.side.flow_pick = None;
                }
                cx.notify();
                cx.defer(move |cx| crate::toasts::tell(why, cx));
            },
            window,
            cx,
        );
    }

    /// Skip a step, or undo its skip. Fleet answers the record, which moves the Job past a skipped step.
    pub(super) fn skip_step(&mut self, step: usize, skip: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let Some(job) = self.record(&id, cx).cloned() else { return };
        let step = step as u32;
        let was = job.skipped_steps.contains(&step);
        if let Some(page) = self.pages.get_mut(&id) {
            page.side.skips.insert(step, (was, skip));
        }
        cx.notify();
        let owner = id.clone();
        let body = ipc::encode(&SkipSessionStep { session_id: SessionId::carried(id.to_string()), step, skipped: skip }).map_err(|why| format!("{why:?}"));
        self.post_with(
            id,
            "/sessions/step-skip",
            body,
            move |this, why, cx| {
                if let Some(page) = this.pages.get_mut(&owner) {
                    page.side.skips.remove(&step);
                }
                cx.notify();
                cx.defer(move |cx| crate::toasts::tell(why, cx));
            },
            window,
            cx,
        );
    }

    /// Move the Job straight to a step to come; Fleet skips the steps between.
    pub(super) fn jump_step(&mut self, step: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let Some(job) = self.record(&id, cx).cloned() else { return };
        let step = step as u32;
        if let Some(page) = self.pages.get_mut(&id) {
            page.side.jumped = Some((job.workflow_step, step));
        }
        cx.notify();
        let owner = id.clone();
        let body = ipc::encode(&JumpSessionStep { session_id: SessionId::carried(id.to_string()), step }).map_err(|why| format!("{why:?}"));
        self.post_with(
            id,
            "/sessions/step-jump",
            body,
            move |this, why, cx| {
                if let Some(page) = this.pages.get_mut(&owner) {
                    page.side.jumped = None;
                }
                cx.notify();
                cx.defer(move |cx| crate::toasts::tell(why, cx));
            },
            window,
            cx,
        );
    }

    /// The tests a Checks gate names: those that hold it, then those red on main too (`GateTests`).
    fn gate_tests(read: &GateRead, key: &str, look: &Look) -> Option<AnyElement> {
        if read.failed.is_empty() && read.red.is_empty() {
            return None;
        }
        let chip = |test: &String, failed: bool, at: usize| {
            let said: SharedString = if failed { "Failed here, and passes on main: holds the gate".into() } else { "Red on main too, so it does not hold the gate".into() };
            let ink = if failed { token::STEP_FAILED } else { token::FG_MUTED };
            div()
                .id(SharedString::from(format!("{key}-test:{}:{at}", if failed { "failed" } else { "red" })))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .px(look.length(token::SPACE_1))
                .rounded(look.length(token::RADIUS_SM))
                .bg(look.color(token::BG_SUNKEN))
                .text_color(look.color(ink))
                .font_family(super::rows::mono(look))
                .text_size(look.length(token::TEXT_2XS))
                .tab_index(0)
                .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
                .max_w_full()
                .tooltip(tip(said))
                .child(glyph(look, if failed { "shield-x" } else { "shield-minus" }, Size::Small, look.color(ink)))
                .child(div().min_w_0().truncate().child(SharedString::from(test.clone())))
        };
        let chips = read.failed.iter().enumerate().map(|(at, test)| chip(test, true, at)).chain(read.red.iter().enumerate().map(|(at, test)| chip(test, false, at)));
        Some(labelled(div().id(SharedString::from(format!("{key}-tests"))).flex().flex_wrap().gap(look.length(token::SPACE_1)).pb(look.length(token::SPACE_1)).children(chips), Role::List, "Tests").into_any_element())
    }

    /// At the head of a finished stretch in Done: the gate that ended it, the fact Fleet saw close it,
    /// and when (`GateClosed`).
    pub(super) fn gate_closed(&self, gate: Option<&Gate>, key: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let gate = gate.filter(|gate| gate.closed.is_some())?;
        let read = read_gate(gate);
        let at = gate.closed.as_ref().map(|closed| self.stamp_sized(&closed.at, look, chrono::Local::now(), false, (token::TEXT_2XS, token::LEADING_2XS), cx));
        Some(
            div()
                .flex()
                .flex_col()
                .pb(look.length(token::SPACE_1))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .text_size(look.length(token::TEXT_2XS))
                        .line_height(look.length(token::LEADING_2XS))
                        .text_color(look.color(token::FG_SUBTLE))
                        .child(labelled(div().id(SharedString::from(format!("{key}-gate"))).flex_none().w(look.length(token::SPACE_4)).flex().justify_center().tooltip(tip(read.glyph.clone().into())).child(glyph(look, gate_glyph(gate.kind), Size::Small, look.color(token::STEP_ADVANCED))), Role::Image, read.glyph.clone()))
                        .child(div().flex_1().min_w_0().truncate().child(SharedString::from(read.said.clone())))
                        .children(at),
                )
                .children(JobView::gate_tests(&read, key, look).map(|tests| div().pl(look.length(token::SPACE_4) + look.length(token::SPACE_2)).pt(look.length(token::SPACE_1)).child(tests)))
                .into_any_element(),
        )
    }

    /// The subagents at work in the live stretch: each one's task, and the group it works on. A press
    /// opens its thread (`Helpers`).
    pub(super) fn helpers(&self, job: &SessionRecord, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let groups: &[SessionPlanGroup] = job.plan.as_ref().map_or(&[], |plan| plan.groups.as_slice());
        let rows: Vec<AnyElement> = job
            .attachments
            .iter()
            .filter(|one| one.kind == "subagent" && one.state == ipc::AttachmentState::Standing)
            .map(|one| {
                let id = one.target.clone();
                let task = super::ledger::subagent_of(one).task;
                let on = one.detail.get("group").and_then(|group| groups.iter().find(|each| each.id == *group)).map(|group| group.title.clone());
                let open = id.clone();
                labelled(
                    div()
                        .id(SharedString::from(format!("helper:{id}")))
                        .flex()
                        .items_start()
                        .gap(look.length(token::SPACE_2))
                        .rounded(look.length(token::RADIUS_SM))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .text_color(look.color(token::FG_DEFAULT))
                        .cursor_pointer()
                        .hover(|style| style.bg(look.color(token::BG_HOVER)))
                        .tab_index(0)
                        .focus_visible(|style| style.border_1().border_color(look.color(token::ACCENT)))
                        .child(div().id(SharedString::from(format!("helper-mark:{id}"))).flex_none().w(look.length(token::SPACE_4)).flex().justify_center().tooltip(tip("Subagent".into())).child(glyph(look, "drone", Size::Small, look.color(token::STEP_RUNNING))))
                        .child(div().flex_1().min_w_0().flex().flex_col().child(SharedString::from(task.clone())).children(on.map(|on| div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(on)))))
                        .on_click(cx.listener(move |this, _, window, cx| this.open_subagent_tab(&open, window, cx))),
                    Role::Button,
                    task,
                )
                .into_any_element()
            })
            .collect();
        (!rows.is_empty()).then(|| labelled(div().id("helpers").flex().flex_col().gap(look.length(token::SPACE_1)).children(rows), Role::List, "Subagents at work").into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(id: &str, gate: PlanGate, closed: bool) -> SessionPlanGroup {
        let mut group: SessionPlanGroup = ipc::decode("SessionPlanGroup", format!(r#"{{"id":"{id}","title":"{id}","agent":"general-purpose","paths":[],"tasks":[]}}"#).as_bytes()).expect("a group");
        group.gate = gate;
        if closed {
            group.gate_closed = Some(ipc::decode("GateClose", br#"{"at":"2026-11-10T10:00:00Z","fact":"Pull request #1 merged"}"#).expect("a close"));
        }
        group
    }

    #[test]
    fn a_stretch_runs_to_its_gate_and_the_first_open_one_is_now() {
        let groups = vec![group("a", PlanGate::None, false), group("b", PlanGate::Merged, true), group("c", PlanGate::ChecksGreen, false), group("d", PlanGate::None, false)];
        let stretches = stretches_of(&groups, None);
        let read: Vec<(String, StretchState)> = stretches.iter().map(|one| (one.groups.iter().map(|group| group.id.as_str()).collect::<Vec<_>>().join("+"), one.state)).collect();
        let want: Vec<(String, StretchState)> = vec![("a+b".into(), StretchState::Done), ("c".into(), StretchState::Now), ("d".into(), StretchState::Next)];
        assert_eq!(read, want);
    }
}
