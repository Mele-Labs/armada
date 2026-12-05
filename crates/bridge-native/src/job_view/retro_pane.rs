//! A Job's retro beside its thread, opened from the done card's Retro row (`docs/concepts/retro.md`): each item with who
//! reads it, what happened, the fix, the rows of the record that show it, and the acts its reader has. An item acted on
//! says what came of it in the same place.

use std::collections::{HashMap, HashSet};

use gpui::{div, prelude::*, AnyElement, Context, FocusHandle, FontWeight, Role, SharedString, Window};
use ipc::{Lesson, LessonSessionStarted, LessonState, Retro, RetroItem, RetroRecord, RetroState};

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
            Reader::You => &[Act::Resolve, Act::File, Act::Drop],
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
            Act::Resolve => "Resolve now",
            Act::File => "File",
            Act::KeepLine => "Keep the line",
            Act::Keep => "Keep",
            Act::Drop => "Drop",
        }
    }

    fn why(self) -> &'static str {
        match self {
            Act::Resolve => "Starts a Job on the fix",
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
                cx.notify();
            },
            move |_| crate::mock::retro(&mocked),
        );
    }

    /// Open the retro as a tab beside the thread.
    pub(super) fn open_retro(&mut self, id: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(since) = self.claim_since(id, cx) {
            self.read_retro(id, since, cx);
        }
        self.read_worked(id, cx);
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
                let written = retro.state == RetroState::Written;
                list.child(line(said.into())).children(self.worked_with(job, look, cx).filter(|_| written)).into_any_element()
            }
            Some(Ok(retro)) => list
                .child(labelled(
                    div().id("retro-items").flex().flex_col().gap(look.length(token::SPACE_2)).children(retro.items.iter().map(|item| self.retro_item(job, retro, item, look, cx))),
                    Role::List,
                    "Retro items",
                ))
                .children(self.worked_with(job, look, cx))
                .into_any_element(),
        }
    }

    fn retro_item(&self, job: &SharedString, retro: &Retro, item: &RetroItem, look: &Look, cx: &Context<Self>) -> AnyElement {
        let held = self.pages.get(job).map(|page| &page.bands.goal.retro);
        let title = title_of(item).to_string();
        let small = || div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS));
        let chips = div()
            .flex()
            .flex_wrap()
            .gap(look.length(token::SPACE_1))
            .children(item.reopened.is_some().then(|| super::records::chip(look, token::STATUS_COMPLETED_FAILED, BACK_AGAIN)))
            .child(reader_chip(look, reader_of(item), item.lands_in));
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
                .min_w_0()
                .gap(look.length(token::SPACE_2))
                .child(small().flex_none().text_color(look.color(token::FG_SUBTLE)).child("Earlier fix"))
                .child(div().flex().flex_1().min_w_0().overflow_hidden().child(came))
        });
        let acting = held.is_some_and(|held| held.acting.contains(&item.id));
        let foot = if is_open(item) {
            let acts = reader_of(item).acts().iter().enumerate().map(|(at, act)| {
                let (act, job, id) = (*act, job.clone(), item.id.clone());
                labelled(
                    button(look, SharedString::from(format!("retro-act:{}:{at}", item.id)), act.said(), if at == 0 { Tone::Secondary } else { Tone::Ghost }, false, None, !acting)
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
            Some(div().flex().gap(look.length(token::SPACE_2)).children(acts.collect::<Vec<_>>()).into_any_element())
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
        labelled(
            div()
                .id(SharedString::from(format!("retro-item:{}", item.id)))
                .when_some(held.and_then(|held| held.spots.get(&item.id)), |card, spot| card.track_focus(spot).tab_index(0))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .p(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::BG_BASE))
                .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                .child(chips)
                .child(
                    div()
                        .text_size(look.length(token::TEXT_SM))
                        .line_height(look.length(token::LEADING_SM))
                        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                        .text_color(look.color(token::FG_DEFAULT))
                        .child(SharedString::from(title.clone())),
                )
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
            // A long title ends in an ellipsis inside the card, and its tooltip reads it whole.
            let row = div()
                .flex()
                .items_center()
                .min_w_0()
                .overflow_hidden()
                .gap(look.length(token::SPACE_2))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .text_color(look.color(token::ACCENT))
                .tab_index(0)
                .child(glyph(look, "bot", Size::Small, look.color(token::ACCENT)))
                .child(div().id(SharedString::from(format!("{key}:name"))).flex_1().min_w_0().truncate().tooltip(tip(name.clone())).child(SharedString::from(name.clone())));
            return Some(self.opens(session, key, name, cx, row));
        }
        if let Some(issue) = issue {
            return Some(came_line(look, &key, "ticket", token::STATUS_HANDED_IN, &format!("Filed as {issue}")));
        }
        kept.then(|| came_line(look, &key, "check", token::STATUS_COMPLETED_SUCCESS, "Kept"))
    }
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
