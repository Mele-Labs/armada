//! A Job's retro beside its thread, opened from the done card's Retro row (`docs/concepts/retro.md`): each item with who
//! reads it, what happened, the fix, the rows of the record that show it, and the acts its reader has. An item acted on
//! says what came of it in the same place.
//!
//! **His items tick, and one press gives every ticked one to one Job** (`start_lessons_session`), from the bar at the
//! pane's foot. Where their repository keeps a cleanup queue, the same press files each there for the Cleanup Job
//! and each says its issue. Resolve alone stays on each card, at the far right, for one item now.

use std::collections::{HashMap, HashSet};

use gpui::{div, prelude::*, AnyElement, Context, FocusHandle, FontWeight, Role, SharedString, Window};
use ipc::{
    FiledHow, Lesson, LessonFiled, LessonSessionStarted, LessonState, LessonsSessionStarted, Retro, RetroItem, RetroRecord, RetroState,
    StartLessonsSession,
};

use super::acts::{button, refusal, Tone};
use super::rows::{glyph, mono, tip, Size};
use super::wire::{encoded, reason};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};

pub(super) const BACK_AGAIN: &str = "Back again";

/// The retro a Job's done card holds, read from Fleet.
#[derive(Default)]
pub(super) struct RetroHeld {
    /// The claim it was read for, by its `done_since`.
    since: Option<String>,
    read: Option<Result<Retro, SharedString>>,
    /// Items with an act out with Fleet.
    acting: HashSet<String>,
    /// Why an item's act was refused, by item.
    said: HashMap<String, SharedString>,
    /// Each item's focus, by item.
    spots: HashMap<String, FocusHandle>,
    /// His open items ticked for one Job.
    ticked: HashSet<String>,
    /// The one Job the foot bar's press started, which the bar names until it is cleared.
    together: Option<String>,
    /// The foot bar's press is out with Fleet.
    starting: bool,
    /// Why the foot bar's press was refused, or why its brief was not sent.
    together_said: Option<SharedString>,
    /// The issue each item filed for cleanup is in now, by item, from the press's answer.
    filed: HashMap<String, LessonFiled>,
}

impl RetroHeld {
    pub(super) fn is_of(&self, since: &str) -> bool {
        self.since.as_deref() == Some(since)
    }

    pub(super) fn reading(&self) -> bool {
        self.read.is_none()
    }

    pub(super) fn items(&self) -> &[RetroItem] {
        match &self.read {
            Some(Ok(retro)) => &retro.items,
            _ => &[],
        }
    }

    /// His open items ticked, in the retro's order.
    fn ticked_open(&self) -> Vec<String> {
        self.items().iter().filter(|item| self.ticked.contains(&item.id) && is_open(item) && reader_of(item) == Reader::You).map(|item| item.id.clone()).collect()
    }

    /// What the foot bar's press does: files for cleanup where every ticked item's repository keeps a queue.
    fn sends(&self) -> Together {
        let ticked = self.ticked_open();
        let cleanup = !ticked.is_empty() && self.items().iter().filter(|item| ticked.contains(&item.id)).all(|item| item.for_cleanup);
        if cleanup { Together::Cleanup } else { Together::OneJob }
    }

    /// Whether the foot bar is drawn: an item is ticked, it names the Job its press started, or an item is filing.
    fn bar_shown(&self) -> bool {
        !self.ticked_open().is_empty() || self.together.is_some() || self.filing()
    }

    /// Whether an item the press sent to the cleanup queue is not in it yet.
    fn filing(&self) -> bool {
        self.filed.values().any(|one| one.how == FiledHow::Filing)
    }

    /// Where each item stands in the cleanup queue, as Fleet's read says: a refused one shows Fleet's reason and is
    /// open again. Whether one is still filing.
    fn filing_read(&mut self) -> bool {
        let read: Vec<LessonFiled> = self.items().iter().filter_map(|item| item.cleanup_filing.clone()).collect();
        for one in read {
            match one.how {
                FiledHow::Refused => {
                    self.filed.remove(&one.lesson_id);
                    if let Some(why) = one.why.clone() {
                        self.said.insert(one.lesson_id.clone(), why.into());
                    }
                }
                _ => {
                    self.filed.insert(one.lesson_id.clone(), one);
                }
            }
        }
        self.filing()
    }

    fn item_mut(&mut self, item: &str) -> Option<&mut RetroItem> {
        match &mut self.read {
            Some(Ok(retro)) => retro.items.iter_mut().find(|one| one.id == item),
            _ => None,
        }
    }
}

/// Who reads an item, which says what can be done with it. One with no reader is his.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reader {
    You,
    FutureJobs,
    FirstMate,
}

pub(super) fn reader_of(item: &RetroItem) -> Reader {
    match item.reader.map(|reader| reader.as_wire()) {
        Some("future_jobs") => Reader::FutureJobs,
        Some("first_mate") => Reader::FirstMate,
        _ => Reader::You,
    }
}

impl Reader {
    fn said(self) -> &'static str {
        match self {
            Reader::You => "You",
            Reader::FutureJobs => "Future Jobs",
            Reader::FirstMate => "First mate",
        }
    }

    fn acts(self) -> &'static [Act] {
        match self {
            // Resolve alone is last, drawn apart at the far right, so a Job is never started by the first press.
            Reader::You => &[Act::File, Act::Drop, Act::Resolve],
            Reader::FutureJobs => &[Act::KeepLine, Act::Drop],
            Reader::FirstMate => &[Act::Keep, Act::Drop],
        }
    }
}

/// The chip that says who reads an item, and for his the place its fix lands in.
pub(super) fn reader_chip(look: &Look, reader: Reader, lands_in: Option<ipc::LandsIn>) -> gpui::Div {
    let hue = match reader {
        Reader::You => token::STATUS_AWAITING_REVIEW,
        Reader::FutureJobs => token::ACCENT,
        Reader::FirstMate => token::FG_MUTED,
    };
    let place = lands_in.filter(|_| reader == Reader::You).map(|place| match place.as_wire() {
        "armada" => "Armada",
        "kit" => "Kit",
        _ => "Manifest",
    });
    super::records::chip(look, hue, &place.map_or_else(|| reader.said().to_string(), |place| format!("{} \u{b7} {place}", reader.said())))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Resolve,
    File,
    KeepLine,
    Keep,
    Drop,
}

impl Act {
    fn said(self) -> &'static str {
        match self {
            Act::Resolve => "Resolve alone",
            Act::File => "File",
            Act::KeepLine => "Keep the line",
            Act::Keep => "Keep",
            Act::Drop => "Drop",
        }
    }

    fn why(self) -> &'static str {
        match self {
            Act::Resolve => "Starts a Job on this item alone, now",
            Act::File => "Files an issue for the fix",
            Act::KeepLine => "Puts the line in the Logbook, where later Jobs read it",
            Act::Keep => "Keeps the line for the first mate",
            Act::Drop => "Nothing changes",
        }
    }

    fn route(self) -> &'static str {
        match self {
            Act::Resolve => "session",
            Act::File => "file",
            Act::KeepLine | Act::Keep => "keep",
            Act::Drop => "disagree",
        }
    }

    /// The failure toast's headline.
    fn refused(self) -> &'static str {
        match self {
            Act::Resolve => "The Job was not started",
            Act::File => "The issue was not filed",
            Act::KeepLine | Act::Keep => "The line was not kept",
            Act::Drop => "The item was not dropped",
        }
    }
}

/// What the foot bar's press does with the ticked items, both by `start_lessons_session`: Fleet files them where
/// their repository keeps a cleanup queue, which each item says in `for_cleanup`. **A repository with a `.beads` folder
/// keeps one** until a project's own switch for cleanup exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Together {
    /// One Job takes every ticked item.
    OneJob,
    /// Each ticked item is filed as a cleanup issue, for the Cleanup Job.
    Cleanup,
}

impl Together {
    fn said(self) -> &'static str {
        match self {
            Together::OneJob => "Start one Job",
            Together::Cleanup => "File for cleanup",
        }
    }

    fn why(self) -> &'static str {
        match self {
            Together::OneJob => "Starts one Job on every ticked item",
            Together::Cleanup => "Each ticked item becomes a beads issue the Cleanup Job works",
        }
    }

    /// The failure toast's headline.
    fn refused(self) -> &'static str {
        match self {
            Together::OneJob => Act::Resolve.refused(),
            Together::Cleanup => "The items were not filed",
        }
    }
}

/// How long the pane waits before reading the retro again while an item is filing.
const FILING_READ: std::time::Duration = std::time::Duration::from_millis(1500);

/// What an item's issue chip says on hover.
fn filed_tip(filed: &LessonFiled) -> String {
    match (filed.how, filed.issue.as_deref()) {
        (FiledHow::Added, Some(issue)) => format!("Added to {issue}"),
        _ => "Filed for the Cleanup Job".to_string(),
    }
}

/// Whether an item still takes an act.
fn is_open(item: &RetroItem) -> bool {
    item.state.is_none_or(|state| state.as_wire() == "open") && item.session_proposed.is_none() && item.issue_filed.is_none() && item.logbook_entry.is_none()
}

/// What an item is called: its headline, or the prose of one kept before headlines.
fn title_of(item: &RetroItem) -> &str {
    item.title.as_deref().unwrap_or(&item.statement)
}

/// Where the item stands now, off Fleet's own.
fn fold(item: &mut RetroItem, lesson: Lesson) {
    item.state = Some(lesson.state);
    item.session_proposed = lesson.session_proposed;
    item.issue_filed = lesson.issue_filed;
    item.logbook_entry = lesson.logbook_entry;
}

/// Where an act leaves the item on mock data, which has no Fleet to say.
fn fold_mock(item: &mut RetroItem, act: Act) {
    let state = match act {
        Act::Resolve | Act::File => "agreed",
        Act::KeepLine | Act::Keep => "accepted",
        Act::Drop => "discarded",
    };
    item.state = LessonState::from_wire(state);
    match act {
        Act::Resolve => item.session_proposed = Some(crate::mock::LESSON_JOB.into()),
        Act::File => item.issue_filed = Some("armada-x1k2".into()),
        _ => {}
    }
}

/// The row of the record a cite names, in its own words.
fn cited(record: &RetroRecord, cite: &str) -> Option<String> {
    let tried = |row: &ipc::RecordRefusal| {
        let mut said = row.tool.clone();
        for more in row.tried.iter().chain(&row.because) {
            said.push_str(": ");
            said.push_str(more);
        }
        said
    };
    let said = |rows: &[ipc::RecordSaid]| rows.iter().find(|row| row.cite == cite).map(|row| row.said.clone());
    record
        .refusals
        .iter()
        .chain(&record.failed_tools)
        .find(|row| row.cite == cite)
        .map(tried)
        .or_else(|| record.restarts.iter().find(|row| row.cite == cite).map(|row| row.moved.clone()))
        .or_else(|| record.asks.iter().find(|row| row.cite == cite).map(|row| row.about.clone()))
        .or_else(|| record.landed.iter().find(|row| row.cite == cite).map(|row| row.what.clone()))
        .or_else(|| record.laters.iter().find(|row| row.cite == cite).map(|row| row.said.clone()))
        .or_else(|| [&record.notes, &record.corrections, &record.subagents, &record.promises].into_iter().find_map(|rows| said(rows)))
        .or_else(|| record.brief.as_ref().filter(|row| row.cite == cite).map(|row| row.said.clone()))
}

impl JobView {
    /// Read the retro the shown Job's claim started, once it is written and once for each claim.
    pub(super) fn want_retro(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        if self.shown.as_ref() != Some(id) || self.retro_stands(id, cx) != Some(ipc::ClaimRetro::Written) {
            return;
        }
        let Some(since) = self.claim_since(id, cx) else { return };
        if self.pages.get(id).is_some_and(|page| !page.bands.goal.retro.is_of(&since)) {
            self.read_retro(id, since, cx);
        }
    }

    /// Read it again in the place of the one held, which stays drawn until the answer comes.
    fn read_retro(&mut self, id: &SharedString, since: String, cx: &mut Context<Self>) {
        let Some(page) = self.pages.get_mut(id) else { return };
        let held = &mut page.bands.goal.retro;
        if !held.is_of(&since) {
            *held = RetroHeld { since: Some(since.clone()), ..RetroHeld::default() };
        }
        let (job, mocked) = (id.clone(), id.to_string());
        self.fetch(
            format!("/sessions/{}/retro", encoded(id)),
            cx,
            move |this, answer, cx| {
                let read: Result<Retro, SharedString> = match answer {
                    Ok((status, bytes)) if (200..300).contains(&status) => ipc::decode::<Retro>("Retro", &bytes).map_err(|why| why.to_string().into()),
                    Ok((status, bytes)) => Err(reason(status, &bytes).into()),
                    Err(why) => Err(why.into()),
                };
                let Some(held) = this.pages.get_mut(&job).map(|page| &mut page.bands.goal.retro).filter(|held| held.is_of(&since)) else { return };
                if let Ok(retro) = &read {
                    for item in &retro.items {
                        held.spots.entry(item.id.clone()).or_insert_with(|| cx.focus_handle().tab_stop(true));
                    }
                }
                // A read that failed leaves the one held where it is.
                if read.is_ok() || !matches!(held.read, Some(Ok(_))) {
                    held.read = Some(read);
                }
                if held.filing_read() {
                    this.read_filing_later(&job, cx);
                }
                cx.notify();
            },
            move |_| crate::mock::retro(&mocked),
        );
    }

    /// Open the retro in the Job's right pane.
    pub(super) fn open_retro(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(since) = self.claim_since(id, cx) {
            self.read_retro(id, since, cx);
        }
        self.open_retro_panel(id.clone(), window, cx);
    }

    /// `↑` `↓` in the pane: the item before or after the one that has the keys.
    pub(super) fn retro_key(&mut self, job: &SharedString, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.pages.get(job).map(|page| &page.bands.goal.retro) else { return };
        let spots: Vec<FocusHandle> = held.items().iter().filter_map(|item| held.spots.get(&item.id).cloned()).collect();
        let Some(last) = spots.len().checked_sub(1) else { return };
        let here = spots.iter().position(|spot| spot.contains_focused(window, cx));
        let to = match (here, down) {
            (Some(at), true) => (at + 1).min(last),
            (Some(at), false) => at.saturating_sub(1),
            (None, true) => 0,
            (None, false) => last,
        };
        window.focus(&spots[to], cx);
        cx.notify();
    }

    /// One act on an item. The item says what came of it in place, or why Fleet refused.
    fn retro_act(&mut self, job: &SharedString, item: String, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.pages.get_mut(job).map(|page| &mut page.bands.goal.retro) else { return };
        if !held.acting.insert(item.clone()) {
            return;
        }
        held.said.remove(&item);
        let path = format!("/lessons/{}/{}", encoded(&item), act.route());
        let job = job.clone();
        let done: super::wire::Done = Box::new(move |this, answer, window, cx| {
            let Some(held) = this.pages.get_mut(&job).map(|page| &mut page.bands.goal.retro) else { return };
            held.acting.remove(&item);
            match answer {
                Err(why) => {
                    held.said.insert(item, why.clone().into());
                    this.tell_failed(act.refused(), why, cx);
                }
                Ok(bytes) => {
                    held.ticked.remove(&item);
                    let spot = held.spots.get(&item).cloned();
                    let mut read = true;
                    if bytes.is_empty() {
                        if let Some(one) = held.item_mut(&item) {
                            fold_mock(one, act);
                        }
                    } else {
                        let lesson = if act == Act::Resolve {
                            ipc::decode::<LessonSessionStarted>("LessonSessionStarted", &bytes).ok().map(|started| {
                                if let Some(why) = started.send_failed {
                                    held.said.insert(item.clone(), why.into());
                                }
                                started.lesson
                            })
                        } else {
                            ipc::decode::<Lesson>("Lesson", &bytes).ok()
                        };
                        read = lesson.is_some();
                        if let (Some(lesson), Some(one)) = (lesson, held.item_mut(&item)) {
                            fold(one, lesson);
                        }
                    }
                    let since = held.since.clone();
                    // The press that went away gives the keys to its item.
                    if let Some(spot) = spot {
                        window.focus(&spot, cx);
                    }
                    if let (false, Some(since)) = (read, since) {
                        this.read_retro(&job, since, cx);
                    }
                }
            }
            cx.notify();
        });
        self.post_bare(path, window, cx, done);
        cx.notify();
    }

    /// His item ticked or unticked, by its box, its card's head, or Space on the card. A tick after a press starts
    /// a new set, so the bar stops naming the Job that press started.
    pub(super) fn retro_tick(&mut self, job: &SharedString, item: &str, cx: &mut Context<Self>) {
        let Some(held) = self.pages.get_mut(job).map(|page| &mut page.bands.goal.retro) else { return };
        if held.starting || held.acting.contains(item) || !held.items().iter().any(|one| one.id == item && is_open(one) && reader_of(one) == Reader::You) {
            return;
        }
        if !held.ticked.remove(item) {
            held.ticked.insert(item.to_string());
            held.together = None;
            held.together_said = None;
        }
        cx.notify();
    }

    /// The item whose card holds the keys itself, not one of its buttons: Space ticks it.
    pub(super) fn retro_focused(&self, job: &SharedString, window: &Window) -> Option<String> {
        let held = self.pages.get(job).map(|page| &page.bands.goal.retro)?;
        held.spots.iter().find(|(_, spot)| spot.is_focused(window)).map(|(item, _)| item.clone())
    }

    /// Clear, or Esc: the ticks go and the bar with them. Says whether there was a bar to clear.
    pub(super) fn retro_clear(&mut self, job: &SharedString, cx: &mut Context<Self>) -> bool {
        let Some(held) = self.pages.get_mut(job).map(|page| &mut page.bands.goal.retro) else { return false };
        // Items filing are not his to clear: they land on their own.
        if held.starting || (held.ticked_open().is_empty() && held.together.is_none()) {
            return false;
        }
        held.ticked.clear();
        held.together = None;
        held.together_said = None;
        cx.notify();
        true
    }

    /// The foot bar's press, or ⌘↩: every ticked item to one Job, each then saying it was started as Resolve alone
    /// says it. With cleanup on, each is filed for the Cleanup Job instead and wears its issue.
    pub(super) fn retro_together(&mut self, job: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.pages.get_mut(job).map(|page| &mut page.bands.goal.retro) else { return };
        let ids = held.ticked_open();
        if ids.is_empty() || held.starting {
            return;
        }
        let sends = held.sends();
        held.starting = true;
        held.together_said = None;
        held.acting.extend(ids.iter().cloned());
        // Each row says Filing from the press, not from Fleet's answer: `bd` runs for seconds an item.
        if sends == Together::Cleanup {
            for id in &ids {
                held.said.remove(id);
                held.filed.insert(id.clone(), LessonFiled { lesson_id: id.clone(), how: FiledHow::Filing, issue: None, why: None });
            }
        }
        let body = ipc::encode(&StartLessonsSession { lesson_ids: ids.clone() });
        let job = job.clone();
        let done: super::wire::Done = Box::new(move |this, answer, _, cx| {
            let Some(held) = this.pages.get_mut(&job).map(|page| &mut page.bands.goal.retro) else { return };
            held.starting = false;
            for id in &ids {
                held.acting.remove(id);
            }
            match answer {
                Err(why) => {
                    // Refused, so nothing was claimed: no row is filing.
                    for id in &ids {
                        held.filed.remove(id);
                    }
                    held.together_said = Some(why.clone().into());
                    this.tell_failed(sends.refused(), why, cx);
                }
                Ok(bytes) if bytes.is_empty() && sends == Together::Cleanup => {
                    for id in &ids {
                        if let Some(one) = held.item_mut(id) {
                            one.state = LessonState::from_wire("agreed");
                        }
                        held.ticked.remove(id);
                    }
                    this.land_mock_filing(&job, ids.clone(), cx);
                }
                Ok(bytes) => {
                    let started = if bytes.is_empty() {
                        for id in &ids {
                            if let Some(one) = held.item_mut(id) {
                                fold_mock(one, Act::Resolve);
                                one.session_proposed = Some(crate::mock::LESSONS_JOB.into());
                            }
                        }
                        Some(crate::mock::LESSONS_JOB.to_string())
                    } else {
                        ipc::decode::<LessonsSessionStarted>("LessonsSessionStarted", &bytes).ok().map(|started| {
                            for lesson in started.lessons {
                                if let Some(one) = held.item_mut(&lesson.id.clone()) {
                                    fold(one, lesson);
                                }
                            }
                            held.together_said = started.send_failed.map(SharedString::from);
                            for filed in started.filed {
                                held.filed.insert(filed.lesson_id.clone(), filed);
                            }
                            started.session_id
                        })
                    };
                    for id in &ids {
                        held.ticked.remove(id);
                    }
                    match started {
                        // Sent to the cleanup queue: no Job, and the retro is read again until each item lands.
                        Some(started) if started.is_empty() => {
                            if held.filing() {
                                this.read_filing_later(&job, cx);
                            }
                        }
                        Some(started) => held.together = Some(started),
                        // An answer that will not read: the retro is read again, so each item says where it stands.
                        None => {
                            if let Some(since) = held.since.clone() {
                                this.read_retro(&job, since, cx);
                            }
                        }
                    }
                }
            }
            cx.notify();
        });
        self.post("/lessons/session".into(), body, window, cx, done);
        cx.notify();
    }

    /// Read the retro again in a moment, while an item is still going to the cleanup queue.
    fn read_filing_later(&mut self, job: &SharedString, cx: &mut Context<Self>) {
        let Some(since) = self.pages.get(job).and_then(|page| page.bands.goal.retro.since.clone()) else { return };
        let job = job.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FILING_READ).await;
            let _ = this.update(cx, |this, cx| this.read_retro(&job, since, cx));
        })
        .detach();
    }

    /// On mock data, which has no Fleet: each item lands in the queue in turn, as `bd` takes seconds over each.
    fn land_mock_filing(&mut self, job: &SharedString, ids: Vec<String>, cx: &mut Context<Self>) {
        let job = job.clone();
        cx.spawn(async move |this, cx| {
            for filed in crate::mock::lessons_filed(&ids) {
                cx.background_executor().timer(crate::mock::FILING_EACH).await;
                let landed = this.update(cx, |this, cx| {
                    let Some(held) = this.pages.get_mut(&job).map(|page| &mut page.bands.goal.retro) else { return false };
                    if let Some(one) = held.item_mut(&filed.lesson_id) {
                        one.issue_filed = filed.issue.clone();
                    }
                    held.filed.insert(filed.lesson_id.clone(), filed);
                    cx.notify();
                    true
                });
                if !matches!(landed, Ok(true)) {
                    return;
                }
            }
        })
        .detach();
    }

    /// The bar at the pane's foot: while items are ticked, the press and Clear; once pressed, the Job it started, or
    /// Filing while an item goes to the cleanup queue.
    fn retro_bar(&self, job: &SharedString, held: &RetroHeld, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        if !held.bar_shown() {
            return None;
        }
        let filing = held.filing();
        let clear = (!filing).then(|| {
            let job = job.clone();
            labelled(
                button(look, "retro-clear", "Clear", Tone::Ghost, false, None, !held.starting)
                    .tooltip(tip("Unticks every item"))
                    .when(!held.starting, |press| {
                        press
                            .tab_index(0)
                            .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.retro_clear(&job, cx);
                            }))
                    }),
                Role::Button,
                "Clear",
            )
        });
        let lead = match held.together.as_deref().filter(|_| held.ticked_open().is_empty() && !filing) {
            // The Job the press started, named. Cleanup's switch joins it here once it exists.
            Some(started) => {
                let name = self.record(started, cx).and_then(|job| job.title.clone()).unwrap_or_else(|| "Job started".to_string());
                let row = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .text_color(look.color(token::ACCENT))
                    .tab_index(0)
                    .child(glyph(look, "bot", Size::Small, look.color(token::ACCENT)))
                    .child(div().min_w_0().truncate().child(SharedString::from(name.clone())));
                self.opens(started, "retro-together".into(), format!("Open {name}"), cx, row)
            }
            // Working, so no press and no toast: each row says when its item lands.
            None if filing => labelled(
                button(look, "retro-together", "Filing", Tone::Primary, false, None, false)
                    .child(super::walks_tab::spinning(glyph(look, "loader-circle", Size::Small, look.color(token::TEXT_ON_ACCENT)), "retro-filing", look))
                    .tooltip(tip("Each ticked item is going to the cleanup queue")),
                Role::Button,
                "Filing",
            )
            .into_any_element(),
            None => {
                let sends = held.sends();
                let job = job.clone();
                labelled(
                    button(look, "retro-together", sends.said(), Tone::Primary, false, Some("\u{2318}\u{21a9}"), !held.starting)
                        .tooltip(tip(sends.why()))
                        .when(!held.starting, |press| {
                            press
                                .tab_index(0)
                                .focus_visible(|style| style.border_color(look.color(token::FG_DEFAULT)))
                                .on_click(cx.listener(move |this, _, window, cx| this.retro_together(&job, window, cx)))
                        }),
                    Role::Button,
                    sends.said(),
                )
                .into_any_element()
            }
        };
        let bar = div()
            .id("retro-bar")
            .flex_none()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .border_t(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_RAISED))
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .child(div().flex().items_center().gap(look.length(token::SPACE_2)).child(lead).children(clear))
            .children(held.together_said.clone().map(|why| refusal(look, "retro-together-said", why)));
        Some(labelled(bar, Role::Toolbar, "Ticked items").into_any_element())
    }

    /// The pane's body.
    pub(super) fn retro_body(&self, job: &SharedString, look: &Look, cx: &Context<Self>) -> AnyElement {
        let Some(held) = self.pages.get(job).map(|page| &page.bands.goal.retro) else { return div().into_any_element() };
        let list = div().id("retro-list").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap(look.length(token::SPACE_2)).p(look.length(token::SPACE_3));
        let line = |said: SharedString| div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(said);
        match &held.read {
            None => labelled(list.child(shape(look)).child(shape(look)), Role::Status, "Loading the retro").into_any_element(),
            Some(Err(why)) => list.child(refusal(look, "retro", why.clone())).into_any_element(),
            Some(Ok(retro)) if retro.items.is_empty() => {
                let said: String = match retro.state {
                    RetroState::Pending => "Writing the retro".into(),
                    RetroState::Written => "Nothing got in the way".into(),
                    RetroState::Failed | RetroState::Skipped => retro.why.clone().unwrap_or_else(|| "The retro could not be written".into()),
                };
                list.child(line(said.into())).into_any_element()
            }
            Some(Ok(retro)) => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(labelled(list.children(retro.items.iter().map(|item| self.retro_item(job, retro, item, look, cx))), Role::List, "Retro items"))
                .children(self.retro_bar(job, held, look, cx))
                .into_any_element(),
        }
    }

    fn retro_item(&self, job: &SharedString, retro: &Retro, item: &RetroItem, look: &Look, cx: &Context<Self>) -> AnyElement {
        let held = self.pages.get(job).map(|page| &page.bands.goal.retro);
        let filed = held.and_then(|held| held.filed.get(&item.id));
        let landed = filed.filter(|one| one.how != FiledHow::Filing && one.issue.is_some());
        let title = title_of(item).to_string();
        let small = || div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS));
        let chips = div()
            .flex()
            .flex_wrap()
            .gap(look.length(token::SPACE_1))
            .children(item.reopened.is_some().then(|| super::records::chip(look, token::STATUS_COMPLETED_FAILED, BACK_AGAIN)))
            .child(reader_chip(look, reader_of(item), item.lands_in))
            .children(landed.and_then(|filed| Some((filed, filed.issue.clone()?))).map(|(filed, issue)| {
                let chip = super::records::chip(look, token::STATUS_HANDED_IN, &issue)
                    .id(SharedString::from(format!("retro-filed:{}", item.id)))
                    .font_family(mono(look))
                    .tooltip(tip(filed_tip(filed)));
                labelled(chip, Role::Label, issue)
            }));
        let cites = item.evidence.iter().enumerate().map(|(at, cite)| {
            let row = small()
                .id(SharedString::from(format!("retro-cite:{}:{at}", item.id)))
                .flex_none()
                .font_family(mono(look))
                .text_color(look.color(token::FG_SUBTLE))
                .when_some(cited(&retro.record, cite), |row, said| row.tooltip(tip(said)))
                .child(SharedString::from(cite.clone()));
            labelled(row, Role::Label, cite.clone())
        });
        let earlier = item.reopened.as_ref().and_then(|earlier| self.came_to(&item.id, "earlier", earlier.session_proposed.as_deref(), earlier.issue_filed.as_deref(), earlier.logbook_entry.is_some(), look, cx));
        let earlier = earlier.map(|came| {
            div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .child(small().flex_none().text_color(look.color(token::FG_SUBTLE)).child("Earlier fix"))
                .child(div().flex_1().min_w_0().child(came))
        });
        let acting = held.is_some_and(|held| held.acting.contains(&item.id));
        let his = reader_of(item) == Reader::You;
        let foot = if is_open(item) {
            let acts = reader_of(item).acts().iter().enumerate().map(|(at, act)| {
                let (act, job, id) = (*act, job.clone(), item.id.clone());
                // His acts are all quiet, so no press of them stands out as the one to make.
                let tone = if at == 0 && !his { Tone::Secondary } else { Tone::Ghost };
                labelled(
                    button(look, SharedString::from(format!("retro-act:{}:{at}", item.id)), act.said(), tone, false, None, !acting)
                        // Resolve alone stands apart at the far right, on a line of its own where the pane is narrow.
                        .when(act == Act::Resolve, |press| press.ml_auto())
                        .tooltip(tip(act.why()))
                        .when(!acting, |press| {
                            press
                                .tab_index(0)
                                .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                                .on_click(cx.listener(move |this, _, window, cx| this.retro_act(&job, id.clone(), act, window, cx)))
                        }),
                    Role::Button,
                    format!("{}: {title}", act.said()),
                )
            });
            Some(div().flex().flex_wrap().gap(look.length(token::SPACE_2)).children(acts.collect::<Vec<_>>()).into_any_element())
        } else if filed.is_some_and(|one| one.how == FiledHow::Filing) {
            Some(filing_line(look, &item.id, &title))
        } else if landed.is_some() {
            // Its issue chip says what came of it.
            None
        } else {
            let kept = item.logbook_entry.is_some() || item.state.is_some_and(|state| state.as_wire() == "accepted");
            self.came_to(&item.id, "now", item.session_proposed.as_deref(), item.issue_filed.as_deref(), kept, look, cx)
                .or_else(|| {
                    item.state
                        .is_some_and(|state| state.as_wire() == "discarded")
                        .then(|| came_line(look, &format!("retro-came:{}", item.id), "minus", token::FG_MUTED, "Dropped"))
                })
        };
        let said = held.and_then(|held| held.said.get(&item.id).cloned());
        // His open items tick: the box and the card's head toggle it.
        let tickable = his && is_open(item) && !acting && !held.is_some_and(|held| held.starting);
        let ticked = his && is_open(item) && held.is_some_and(|held| held.ticked.contains(&item.id));
        let toggle = || {
            let (job, item) = (job.clone(), item.id.clone());
            cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, _, cx| this.retro_tick(&job, &item, cx))
        };
        let head = div()
            .id(SharedString::from(format!("retro-head:{}", item.id)))
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .when(tickable, |head| head.cursor_pointer().on_click(toggle()))
            .child(chips)
            .child(
                div()
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(SharedString::from(title.clone())),
            );
        let tick = his.then(|| {
            let mark = div().id(SharedString::from(format!("retro-tick:{}", item.id))).flex_none().flex().items_center().h(look.length(token::LEADING_SM));
            if !is_open(item) {
                // An answered item of his keeps the column, so his cards' words stand in one line.
                return mark.w(look.length(token::SPACE_3)).into_any_element();
            }
            let ink = look.color(if ticked { token::ACCENT } else { token::FG_MUTED });
            labelled(
                mark.child(glyph(look, if ticked { "square-check" } else { "square" }, Size::Small, ink))
                    .aria_toggled(if ticked { gpui::Toggled::True } else { gpui::Toggled::False })
                    .tooltip(tip(match (ticked, item.for_cleanup) {
                        (true, false) => "Ticked for one Job",
                        (false, false) => "Tick for one Job",
                        (true, true) => "Ticked for cleanup",
                        (false, true) => "Tick for cleanup",
                    }))
                    .when(tickable, |mark| mark.cursor_pointer().on_click(toggle())),
                Role::CheckBox,
                format!("Tick {title}"),
            )
            .into_any_element()
        });
        labelled(
            div()
                .id(SharedString::from(format!("retro-item:{}", item.id)))
                .when_some(held.and_then(|held| held.spots.get(&item.id)), |card, spot| card.track_focus(spot).tab_index(0))
                .flex()
                .gap(look.length(token::SPACE_2))
                .p(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(if ticked { token::ACCENT } else { token::BORDER_SUBTLE }))
                .bg(look.color(if ticked { token::ACCENT_FAINT } else { token::BG_BASE }))
                .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                .aria_toggled(if ticked { gpui::Toggled::True } else { gpui::Toggled::False })
                .children(tick)
                .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .child(head)
                .children(item.what.clone().map(|what| small().text_color(look.color(token::FG_MUTED)).child(SharedString::from(what))))
                .children(item.fix.clone().map(|fix| {
                    small()
                        .flex()
                        .gap(look.length(token::SPACE_2))
                        .child(div().flex_none().text_color(look.color(token::FG_SUBTLE)).child("Fix"))
                        .child(div().flex_1().min_w_0().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(fix)))
                }))
                .children((!item.evidence.is_empty()).then(|| div().flex().flex_wrap().gap(look.length(token::SPACE_2)).children(cites)))
                .children(earlier)
                .children(foot)
                .children(said.map(|why| refusal(look, &item.id, why))),
                ),
            Role::ListItem,
            title,
        )
        .into_any_element()
    }

    /// What an item came to: the Job started for it, which a press opens, the issue filed, or the line kept.
    fn came_to(&self, item: &str, which: &str, session: Option<&str>, issue: Option<&str>, kept: bool, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let key = format!("retro-came:{item}:{which}");
        if let Some(session) = session {
            let name = self.record(session, cx).and_then(|job| job.title.clone()).map_or_else(|| "Job started".to_string(), |title| format!("Started {title}"));
            let row = div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .text_color(look.color(token::ACCENT))
                .tab_index(0)
                .child(glyph(look, "bot", Size::Small, look.color(token::ACCENT)))
                .child(div().min_w_0().truncate().child(SharedString::from(name.clone())));
            return Some(self.opens(session, key, name, cx, row));
        }
        if let Some(issue) = issue {
            return Some(came_line(look, &key, "ticket", token::STATUS_HANDED_IN, &format!("Filed as {issue}")));
        }
        kept.then(|| came_line(look, &key, "check", token::STATUS_COMPLETED_SUCCESS, "Kept"))
    }
}

/// An item on its way to the cleanup queue: a turning mark and Filing, until its chip lands.
fn filing_line(look: &Look, item: &str, title: &str) -> AnyElement {
    labelled(
        div()
            .id(SharedString::from(format!("retro-filing:{item}")))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .text_color(look.color(token::FG_MUTED))
            .child(super::walks_tab::spinning(glyph(look, "loader-circle", Size::Small, look.color(token::FG_MUTED)), &format!("retro-filing:{item}"), look))
            .child("Filing"),
        Role::Status,
        format!("Filing {title}"),
    )
    .into_any_element()
}

fn came_line(look: &Look, key: &str, icon: &'static str, hue: crate::look::Token, said: &str) -> AnyElement {
    labelled(
        div()
            .id(SharedString::from(key.to_string()))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .text_color(look.color(token::FG_MUTED))
            .child(glyph(look, icon, Size::Small, look.color(hue)))
            .child(SharedString::from(said.to_string())),
        Role::Status,
        said.to_string(),
    )
    .into_any_element()
}

/// An item's shape, while the retro is read.
fn shape(look: &Look) -> gpui::Div {
    let bone = |wide: f32| crate::settings::view::bone(look, look.length(token::SPACE_12) * wide, look.length(token::SPACE_3));
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
        .p(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE))
        .bg(look.color(token::BG_BASE))
        .child(bone(1.5))
        .child(bone(4.))
        .child(bone(3.))
}

#[cfg(test)]
#[path = "retro_pane_tests.rs"]
mod tests;
