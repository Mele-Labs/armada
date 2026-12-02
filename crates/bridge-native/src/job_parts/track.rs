//! A Job's steps as the strip over its right column and its Jobs list row read them, worked out from the record with
//! nothing drawn but the row's small bars, so what a step reads can be tested without a window.

use std::collections::HashSet;

use chrono::{DateTime, FixedOffset, Utc};
use gpui::{div, prelude::*, AnyElement, Role, SharedString};

use super::glyphs::tip;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// What one cell of the strip says of its step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PipState {
    Done,
    Now,
    Next,
    /// The person skipped it; the rail counts it passed.
    Skipped,
    /// The step under way has stood past its usual time with no move. Amber.
    Stalled,
    /// A step done that was passed without his Approve: work ahead of it was seen. Amber.
    Unapproved,
}

impl PipState {
    /// The step the Job is on, moving or not.
    pub(crate) fn is_now(self) -> bool {
        matches!(self, PipState::Now | PipState::Stalled)
    }
}

/// A feature the Job is on, as a chip of the line says it: its slug for the page it opens, its title and its area's hue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StripFeature {
    pub slug: String,
    pub title: String,
    pub hue: Token,
}

/// How many feature chips the line draws before `+N`.
pub(crate) const CHIPS: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pip {
    pub name: String,
    pub state: PipState,
    /// How long the step took, on a step done. Absent while a step has no closed visit.
    pub time: Option<String>,
}

/// The strip's words, as the header and the cells read them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Strip {
    /// The workflow's name, or `No workflow`.
    pub flow: String,
    /// `Step 2 of 3` on a workflow; `own plan` where the cells are the plan's groups. Empty where there is none to say.
    pub place: String,
    /// `40m on Walk` on a workflow; how long the Job has run where it follows none.
    pub time: Option<String>,
    /// Only the span of `time` on a workflow: `40m`.
    pub step_time: Option<String>,
    pub pips: Vec<Pip>,
    /// What the step waits on, as the rail words it, each its own line.
    pub waits: Vec<String>,
    /// The step has stood past its usual time with no move: why, and the acts that move it.
    pub stalled: Option<Stalled>,
    /// The features the Job is on, most touched first. Held by the Story tab, so [`strip_of`] leaves it empty.
    pub features: Vec<StripFeature>,
}

/// A step that is not moving, as the strip's amber box says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Stalled {
    /// Fleet's sentence: what the step waits on, and whose it is.
    pub cause: String,
    /// The step, by its index, and its words: what Ask the Job names, and what Skip passes.
    pub step: usize,
    pub name: String,
    /// The step Skip moves the Job to: the next one not done or skipped. None on the last step.
    pub next: Option<String>,
}

/// A span of minutes as the strip says it: `<1m`, `40m`, `3h`, `1h 10m`.
pub(crate) fn spoken(minutes: i64) -> String {
    match minutes.max(0) {
        0 => "<1m".to_string(),
        m @ 1..=59 => format!("{m}m"),
        m if m % 60 == 0 => format!("{}h", m / 60),
        m => format!("{}h {:02}m", m / 60, m % 60),
    }
}

pub(crate) fn minutes_between(from: &str, to: DateTime<Utc>) -> Option<i64> {
    let from = parse(from)?;
    Some((to - from.with_timezone(&Utc)).num_minutes())
}

/// The minutes the Job has spent in `step`: each visit to it lasts until the next visit began. The visit the Job is
/// still in is not counted here, since it has no end.
fn closed_minutes(visits: &[(usize, String)], step: usize) -> Option<i64> {
    let mut total = None;
    for (at, (visited, since)) in visits.iter().enumerate() {
        let Some((_, until)) = visits.get(at + 1) else { break };
        if *visited != step {
            continue;
        }
        let (Some(from), Some(until)) = (parse(since), parse(until)) else { continue };
        *total.get_or_insert(0) += (until - from).num_minutes();
    }
    total
}

/// The strip of a Job that follows a workflow: `steps` are its steps' words, `at` the one it is on and `visits` when it
/// came to each. A Job whose workflow Fleet does not hold has a name and no cells.
pub(crate) fn strip_of(name: &str, steps: &[String], at: Option<usize>, visits: &[(usize, String)], skipped: &HashSet<usize>, waits: &[String], now: DateTime<Utc>) -> Strip {
    // Fleet leaves the step off once the last step's pull request merged: every step is done then.
    let finished = at.is_none() && !visits.is_empty();
    let pips = steps
        .iter()
        .enumerate()
        .map(|(step, word)| {
            let state = match at {
                _ if skipped.contains(&step) => PipState::Skipped,
                Some(at) if step < at => PipState::Done,
                Some(at) if step == at => PipState::Now,
                Some(_) => PipState::Next,
                None if finished => PipState::Done,
                None => PipState::Next,
            };
            let time = (state == PipState::Done).then(|| closed_minutes(visits, step).map(spoken)).flatten();
            Pip { name: word.clone(), state, time }
        })
        .collect();
    let place = at.filter(|_| !steps.is_empty()).map(|at| format!("Step {} of {}", at + 1, steps.len())).unwrap_or_default();
    let on_step = at.and_then(|at| steps.get(at).map(|word| (at, word))).and_then(|(at, word)| {
        let since = visits.iter().rev().find(|(step, _)| *step == at).map(|(_, since)| since)?;
        Some((spoken(minutes_between(since, now)?), word))
    });
    let time = on_step.as_ref().map(|(span, word)| format!("{span} on {word}"));
    Strip { flow: name.to_string(), place, time, step_time: on_step.map(|(span, _)| span), pips, waits: waits.to_vec(), stalled: None, features: Vec::new() }
}

fn parse(at: &str) -> Option<DateTime<FixedOffset>> {
    DateTime::parse_from_rfc3339(at).ok()
}

impl Strip {
    /// The chips the line draws, and how many features are left for `+N`.
    pub(crate) fn chips(&self) -> (&[StripFeature], usize) {
        let shown = CHIPS.min(self.features.len());
        (&self.features[..shown], self.features.len() - shown)
    }

    /// What a bar says: its step, its state, and on the step under way where it stands among the steps.
    pub(crate) fn step_said(&self, at: usize) -> String {
        let pip = &self.pips[at];
        match (pip.state.is_now(), self.place.is_empty()) {
            (true, false) => format!("{}, {} \u{b7} {}", pip.name, pip_said(pip.state), self.place),
            _ => format!("{}, {}", pip.name, pip_said(pip.state)),
        }
    }

    /// The step under way, and how long the Job has been on it, as the line says them after the workflow.
    pub(crate) fn now(&self) -> (Option<&str>, Option<&str>) {
        (self.pips.iter().find(|pip| pip.state.is_now()).map(|pip| pip.name.as_str()), self.step_time.as_deref().or(self.time.as_deref()))
    }

    /// Fleet's reading of the step laid over the strip: a step done that work ahead passed is amber, and the step under way
    /// is amber with its cause where it stands past its usual time. A Job Fleet sent no reading of is left as it is.
    pub(crate) fn read_by(mut self, wire: Option<&ipc::WorkflowStrip>) -> Strip {
        let Some(wire) = wire else { return self };
        for (at, pip) in self.pips.iter_mut().enumerate() {
            if pip.state == PipState::Done && wire.passed_unapproved.contains(&(at as u32)) {
                pip.state = PipState::Unapproved;
            }
        }
        let Some(stalled) = wire.stalled.as_ref() else { return self };
        let Some(at) = self.pips.iter().position(|pip| pip.state == PipState::Now) else { return self };
        let next = self.pips.iter().skip(at + 1).find(|pip| pip.state == PipState::Next).map(|pip| pip.name.clone());
        self.pips[at].state = PipState::Stalled;
        self.pips[at].time = self.step_time.clone();
        self.stalled = Some(Stalled { cause: stalled.cause.clone(), step: at, name: self.pips[at].name.clone(), next });
        self
    }
}

/// What a Jobs list row says of the Job's steps: a bar for each, the step it is on and how long it has been on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Track {
    pub pips: Vec<PipState>,
    pub step: Option<String>,
    pub time: Option<String>,
    /// Why the step is not moving, in Fleet's words, where it stands past its usual time.
    pub stalled: Option<String>,
}

/// The track of a Job that follows a workflow Fleet holds, or whose own copy it carries. None where it follows none, or Fleet holds
/// no definition of the one it follows.
pub(crate) fn track_of(job: &ipc::SessionRecord, held: &[ipc::WorkflowSummary], now: DateTime<Utc>) -> Option<Track> {
    let id = job.workflow.as_deref()?;
    let def = job
        .workflow_copy
        .as_ref()
        .filter(|copy| copy.id.as_str() == id)
        .or_else(|| held.iter().find(|one| one.id.as_str() == id && job.manifest_id.as_ref().is_none_or(|manifest| *manifest == one.manifest_id)))
        .or_else(|| held.iter().find(|one| one.id.as_str() == id))?;
    let steps: Vec<String> = def.steps.iter().map(|step| step.label.clone()).collect();
    let at = job.workflow_step.map(|at| at as usize).filter(|at| *at < steps.len());
    let visits: Vec<(usize, String)> = job.workflow_visits.iter().map(|visit| (visit.step as usize, visit.since.as_str().to_string())).collect();
    let skipped: HashSet<usize> = job.skipped_steps.iter().map(|step| *step as usize).collect();
    let strip = strip_of(&def.name, &steps, at, &visits, &skipped, &[], now).read_by(job.workflow_strip.as_ref());
    Some(Track { pips: strip.pips.iter().map(|pip| pip.state).collect(), step: at.map(|at| steps[at].clone()), time: strip.step_time.clone(), stalled: strip.stalled.map(|stalled| stalled.cause) })
}

/// A Job's steps as small bars, one for each, in the state each is in: done in the muted ink, the step under way in the accent,
/// and the rest in the hairline's. Said once as a whole, so a reader of the screen hears the steps and not each bar.
pub(crate) fn pip_hue(look: &Look, state: PipState) -> gpui::Hsla {
    match state {
        PipState::Done => look.color(token::FG_MUTED),
        PipState::Now => look.color(token::ACCENT),
        PipState::Stalled | PipState::Unapproved => look.color(token::STATUS_AWAITING_REVIEW),
        PipState::Skipped => look.color(token::FG_SUBTLE),
        PipState::Next => look.color(token::BORDER_DEFAULT),
    }
}

/// What a step in this state is, in the words a tooltip and a reader of the screen say.
fn pip_said(state: PipState) -> &'static str {
    match state {
        PipState::Done => "Done",
        PipState::Now => "Under way",
        PipState::Stalled => "Not moving",
        PipState::Unapproved => "Passed without your Approve",
        PipState::Next => "Not started",
        PipState::Skipped => "Skipped",
    }
}

pub(crate) fn pips_bar(look: &Look, id: impl Into<gpui::ElementId>, states: &[PipState], said: impl Into<SharedString>) -> AnyElement {
    let said: SharedString = said.into();
    labelled(
        div().id(id).flex_none().flex().items_center().gap(look.length(token::SPACE_1) / 2.).tooltip(tip(said.clone())).children(states.iter().map(|state| {
            let hue = pip_hue(look, *state);
            div().flex_none().w(look.length(token::SPACE_3)).h(look.length(token::SPACE_1)).rounded(look.length(token::RADIUS_SM)).bg(hue)
        })),
        Role::Image,
        said,
    )
    .into_any_element()
}
