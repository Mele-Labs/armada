//! What it worked with, the retro's part after its items: each feature and design entry the Job read or changed, one
//! suggestion under each for its feature page, the house patterns or a doc, and the ticked ones handed to the same Job,
//! which holds each until it lands. The owner's ruling, 4 Dec 2026.
//!
//! **Fleet serves it** (`get_retro_worked_with`): the entries are its record, each suggestion its retro's, and Send to
//! the Job posts the ticked ones (`hand_retro_worked_with`), which go to the Job as one message of his and come back
//! `handed`. On mock data the fixture stands in for the read and the send is taken at once.

use std::collections::HashSet;

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString, Toggled, Window};
use ipc::{
    HandWorked, WorkedChange as Change, WorkedEntry as Entry, WorkedKind as Kind, WorkedLands as Lands, WorkedMark as Mark, WorkedOffer as Offer,
    WorkedSuggestion as Suggestion, WorkedTouched as Touched, WorkedWith,
};

use super::acts::{button, Tone};
use super::records::chip;
use super::rows::{glyph, tip, Size};
use super::side_list::Tab;
use super::wire::encoded;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

const TITLE: &str = "What it worked with";
const HAND: &str = "Send to the Job";
const NONE: &str = "No feature or design entry read or changed";
const WITH_JOB: &str = "With this Job until it lands";
const WRITE: &str = "Write it";
const OPEN_PAGE: &str = "Open the page";
const NOTHING: &str = "Read, nothing to add";

/// What the part holds for one Job.
#[derive(Default)]
pub(super) struct WorkedHeld {
    read: Option<WorkedWith>,
    /// Suggestions ticked, by id.
    ticked: HashSet<String>,
    /// Suggestions handed to the Job, by id.
    handed: HashSet<String>,
}

/// A kind's glyph, hue and word.
fn kind_look(kind: Kind) -> (&'static str, Token, &'static str) {
    match kind {
        Kind::Feature => ("blocks", token::ACCENT, "Feature page"),
        Kind::Design => ("swatch-book", token::TOOL_LOOK, "Design entry"),
    }
}

/// What the entry is and what the Job did with it: `Feature page, changed`.
fn entry_said(entry: &Entry) -> String {
    let touched = match entry.touched {
        Touched::Read => "read",
        Touched::Changed => "changed",
    };
    format!("{}, {touched}", kind_look(entry.kind).2)
}

/// The lines the suggestion's box draws, in page order. Where Fleet could not read the page they are its words, each
/// line added, or taken out on a remove.
fn drawn_lines(suggestion: &Suggestion) -> Vec<(Mark, &str)> {
    if !suggestion.lines.is_empty() {
        return suggestion.lines.iter().map(|line| (line.mark, line.text.as_str())).collect();
    }
    let mark = if suggestion.change == Change::Remove { Mark::Removed } else { Mark::Added };
    suggestion.words.lines().filter(|line| !line.trim().is_empty()).map(|line| (mark, line)).collect()
}

/// What the box's band names: the feature page's section, or the file a pattern or a doc lands in.
fn band_said(suggestion: &Suggestion) -> String {
    match suggestion.kind {
        Offer::Section => offer_said(suggestion),
        Offer::Pattern | Offer::Doc => suggestion.place.clone(),
    }
}

/// The suggestion's word: `Test section`, `House pattern`, `Doc`.
fn offer_said(suggestion: &Suggestion) -> String {
    match suggestion.kind {
        Offer::Section => format!("{} section", suggestion.section.as_deref().unwrap_or("Feature")),
        Offer::Pattern => "House pattern".into(),
        Offer::Doc => "Doc".into(),
    }
}

/// A suggestion's name, as its tick and its Talk it over read: `Test section for Snooze a Job`.
fn named(entry: &Entry) -> String {
    format!("{} for {}", offer_said(&entry.suggestion), entry.name)
}

/// Where it lands, in words for the tooltip.
fn lands_said(suggestion: &Suggestion) -> &'static str {
    match (suggestion.kind, suggestion.lands) {
        (Offer::Section, _) => "On the feature's page in the feature catalog",
        (_, Lands::Armada) => "In Armada's docs",
        (_, Lands::Repository) => "In this repository",
    }
}

impl JobView {
    /// Read what the Job worked with, as its retro opens.
    pub(super) fn read_worked(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        let (job, mocked) = (id.clone(), id.to_string());
        self.fetch(
            format!("/sessions/{}/retro/worked_with", encoded(id)),
            cx,
            move |this, answer, cx| {
                let entries = match answer {
                    Ok((status, bytes)) if (200..300).contains(&status) => ipc::decode::<WorkedWith>("WorkedWith", &bytes).ok(),
                    _ => None,
                };
                if let Some(page) = this.pages.get_mut(&job) {
                    let held = &mut page.bands.goal.worked;
                    // What Fleet says was handed seeds the Job's marks, so they stand across a reopen.
                    held.handed.extend(entries.iter().flat_map(|read| &read.entries).filter(|entry| entry.suggestion.handed).map(|entry| entry.suggestion.id.clone()));
                    held.read = entries;
                    cx.notify();
                }
            },
            move |_| crate::data_source::get().worked_with(&mocked),
        );
    }

    fn worked_tick(&mut self, job: &SharedString, id: &str, cx: &mut Context<Self>) {
        let Some(held) = self.pages.get_mut(job).map(|page| &mut page.bands.goal.worked) else { return };
        if held.handed.contains(id) {
            return;
        }
        if !held.ticked.remove(id) {
            held.ticked.insert(id.to_string());
        }
        cx.notify();
    }

    /// The ticked suggestions go to this Job, which holds each until it lands. Marked handed at once; a refusal puts
    /// the ticks back and says why.
    fn worked_hand(&mut self, job: &SharedString, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.pages.get_mut(job) else { return };
        let held = &mut page.bands.goal.worked;
        let ticked: Vec<String> = held.ticked.drain().collect();
        held.handed.extend(ticked.iter().cloned());
        // Send to the Job waits again with nothing ticked and takes no keys, so they go back to the list.
        window.focus(&page.keys.spot(&format!("side-list:{}", Tab::Retro.id()), cx).focus, cx);
        cx.notify();
        let body = ipc::encode(&HandWorked { suggestion_ids: ticked.clone() });
        let back = job.clone();
        let done: super::wire::Done = Box::new(move |this, answer, _, cx| {
            let Err(why) = answer else { return };
            if let Some(page) = this.pages.get_mut(&back) {
                let held = &mut page.bands.goal.worked;
                for id in ticked {
                    held.handed.remove(&id);
                    held.ticked.insert(id);
                }
            }
            this.tell_failed("Send to the Job", why, cx);
            cx.notify();
        });
        self.post(format!("/sessions/{}/retro/worked_with/hand", encoded(job)), body, window, cx, done);
    }

    /// The suggestion goes into the Job's box as a quote, the caret under it. The retro shares the thread's pane, so
    /// the thread comes to the front to show the box; the retro's tab stays beside it.
    fn worked_talk(&mut self, entry: &Entry, window: &mut Window, cx: &mut Context<Self>) {
        let words = format!("{}, {}:\n{}", named(entry), entry.suggestion.place, entry.suggestion.words);
        self.front_thread();
        self.quote(&words, window, cx);
        cx.notify();
    }

    /// The part, after the retro's items. Nothing until Fleet answers, and nothing where it serves none.
    pub(super) fn worked_with(&self, job: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let held = &self.pages.get(job)?.bands.goal.worked;
        let read = held.read.as_ref()?;
        let entries = &read.entries;
        let any_ticked = !held.ticked.is_empty();
        let hand = {
            let job = job.clone();
            labelled(
                button(look, "worked-hand", HAND, Tone::Primary, false, None, any_ticked)
                    .tooltip(tip("The Job writes the ticked updates before it lands"))
                    .when(any_ticked, |press| {
                        press
                            .tab_index(0)
                            .focus_visible(|style| style.border_color(look.color(token::FG_DEFAULT)))
                            .on_click(cx.listener(move |this, _, window, cx| this.worked_hand(&job, window, cx)))
                    }),
                Role::Button,
                HAND,
            )
        };
        let head = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .min_h(look.length(token::H_CONTROL_LG))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .bg(look.color(token::BG_RAISED))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(labelled(
                div()
                    .id("worked-heading")
                    .flex_1()
                    .min_w_0()
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(TITLE),
                Role::Heading,
                TITLE,
            ))
            .children((!entries.is_empty()).then_some(hand));
        // The pages it read and had nothing to add to, one quiet line at the list's end.
        let nothing = (!read.nothing_to_add.is_empty()).then(|| {
            let said = format!("{NOTHING}: {}", read.nothing_to_add.join(", "));
            labelled(
                div()
                    .id("worked-nothing")
                    .px(look.length(token::SPACE_1))
                    .pt(look.length(token::SPACE_2))
                    .border_t(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_SUBTLE))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(look.color(token::FG_MUTED))
                    .child(SharedString::from(said.clone())),
                Role::Label,
                said,
            )
        });
        let body = if entries.is_empty() && nothing.is_none() {
            labelled(
                div()
                    .id("worked-none")
                    .p(look.length(token::SPACE_3))
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_MUTED))
                    .child(NONE),
                Role::Status,
                NONE,
            )
            .into_any_element()
        } else {
            labelled(
                div()
                    .id("worked-list")
                    .flex()
                    .flex_col()
                    .gap(look.length(token::SPACE_3))
                    .p(look.length(token::SPACE_2))
                    .children(entries.iter().map(|entry| self.worked_row(job, held, entry, look, cx)))
                    .children(nothing),
                Role::List,
                "Features and design entries",
            )
            .into_any_element()
        };
        let part = div()
            .id("worked-with")
            .flex_none()
            .flex()
            .flex_col()
            .mt(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_BASE))
            .overflow_hidden()
            .child(head)
            .child(body);
        Some(labelled(part, Role::Region, TITLE).into_any_element())
    }

    fn worked_row(&self, job: &SharedString, held: &WorkedHeld, entry: &Entry, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (kind_glyph, kind_hue, kind_said) = kind_look(entry.kind);
        let suggestion = &entry.suggestion;
        let name = named(entry);
        let handed = held.handed.contains(&suggestion.id);
        let ticked = !handed && held.ticked.contains(&suggestion.id);
        let small = || div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS));

        let tile = div()
            .id(SharedString::from(format!("worked-kind:{}", entry.id)))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(look.length(token::SPACE_6))
            .rounded(look.length(token::RADIUS_MD))
            .bg(look.color(kind_hue).opacity(0.18))
            .tooltip(tip(kind_said))
            .child(glyph(look, kind_glyph, Size::Large, look.color(kind_hue)));
        let said = entry_said(entry);
        let touched = labelled(
            small()
                .id(SharedString::from(format!("worked-touched:{}", entry.id)))
                .flex_none()
                .text_color(look.color(token::FG_MUTED))
                .tooltip(tip(entry.how.clone()))
                .child(SharedString::from(said.clone())),
            Role::Label,
            format!("{said}: {}", entry.name),
        );
        let head = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(tile)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(SharedString::from(entry.name.clone())),
            )
            .child(touched);

        // The page as it would read: a band naming the section and opening the page, then its lines in page order.
        let open = {
            let (job, place, title, section) = (job.clone(), suggestion.place.clone(), entry.name.clone(), suggestion.kind == Offer::Section);
            labelled(
                small()
                    .id(SharedString::from(format!("worked-open:{}", suggestion.id)))
                    .flex_none()
                    .text_color(look.color(token::ACCENT))
                    .cursor_pointer()
                    .tab_index(0)
                    .hover(|style| style.underline())
                    .focus_visible(|style| style.underline())
                    .tooltip(tip(lands_said(suggestion)))
                    .child(OPEN_PAGE)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this.shown.as_ref() != Some(&job) {
                            return;
                        }
                        if section {
                            this.open_feature_tab(&job, place.clone(), title.clone(), window, cx);
                        } else {
                            this.open_file_tab(place.clone(), cx);
                        }
                    })),
                Role::Link,
                format!("{OPEN_PAGE}: {name}"),
            )
        };
        let band = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_1))
            .bg(look.color(if ticked { token::ACCENT_FAINT } else { token::BG_RAISED }))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(
                small()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::FG_MUTED))
                    .child(SharedString::from(band_said(suggestion))),
            )
            .child(open);
        let lines = drawn_lines(suggestion).into_iter().enumerate().map(|(at, (mark, text))| {
            let (sign, said, ink, fill) = match mark {
                Mark::Kept => ("", "Kept", token::FG_MUTED, None),
                Mark::Removed => ("\u{2212}", "Taken out", token::STATUS_COMPLETED_FAILED, Some(token::STATUS_COMPLETED_FAILED_BG)),
                Mark::Added => ("+", "Added", token::STATUS_COMPLETED_SUCCESS, Some(token::STATUS_COMPLETED_SUCCESS_BG)),
            };
            let words = div()
                .flex_1()
                .min_w_0()
                .text_color(look.color(if mark == Mark::Kept { token::FG_MUTED } else { token::FG_DEFAULT }))
                .when(mark == Mark::Removed, |words| words.line_through())
                .child(SharedString::from(text.to_string()));
            labelled(
                div()
                    .id(SharedString::from(format!("worked-line:{}:{at}", suggestion.id)))
                    .flex()
                    .items_start()
                    .gap(look.length(token::SPACE_2))
                    .px(look.length(token::SPACE_3))
                    .py(look.length(token::SPACE_1))
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .when_some(fill, |line, fill| line.bg(look.color(fill)))
                    .child(div().flex_none().w(look.length(token::SPACE_3)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(ink)).child(sign))
                    .child(words),
                Role::Label,
                format!("{said}: {text}"),
            )
        });
        // Under the name, so the box and its acts start where the name does.
        let indent = look.length(token::SPACE_6) + look.length(token::SPACE_2);
        let page = labelled(
            div()
                .id(SharedString::from(format!("worked-page:{}", suggestion.id)))
                .ml(indent)
                .flex()
                .flex_col()
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(if ticked { token::ACCENT } else { token::BORDER_SUBTLE }))
                .bg(look.color(token::BG_BASE))
                .overflow_hidden()
                .child(band)
                .children(lines.collect::<Vec<_>>()),
            Role::Group,
            name.clone(),
        );

        // The tick and its word while it can be ticked, the Job's chip once handed.
        let mark = if handed {
            labelled(
                chip(look, token::STATUS_RUNNING, WITH_JOB).id(SharedString::from(format!("worked-held:{}", suggestion.id))),
                Role::Status,
                format!("{WITH_JOB}: {name}"),
            )
        } else {
            let (job, id) = (job.clone(), suggestion.id.clone());
            labelled(
                small()
                    .id(SharedString::from(format!("worked-tick:{}", suggestion.id)))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .px(look.length(token::SPACE_1))
                    .rounded(look.length(token::RADIUS_SM))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(gpui::transparent_black())
                    .text_color(look.color(token::FG_DEFAULT))
                    .cursor_pointer()
                    .tab_index(0)
                    .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                    .tooltip(tip(if ticked { "Ticked to send to the Job" } else { "Tick to send to the Job" }))
                    .aria_toggled(if ticked { Toggled::True } else { Toggled::False })
                    .child(glyph(look, if ticked { "square-check" } else { "square" }, Size::Small, look.color(if ticked { token::ACCENT } else { token::FG_MUTED })))
                    .child(WRITE)
                    .on_click(cx.listener(move |this, _, _, cx| this.worked_tick(&job, &id, cx))),
                Role::CheckBox,
                format!("{WRITE}: {name}"),
            )
        };
        let talk = {
            let (job, one) = (job.clone(), entry.clone());
            let said = format!("Talk it over: {name}");
            labelled(
                button(look, SharedString::from(format!("worked-talk:{}", suggestion.id)), "Talk it over", Tone::Ghost, false, None, true)
                    .tooltip(tip("Puts this suggestion in the Job's message box"))
                    .tab_index(0)
                    .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this.shown.as_ref() == Some(&job) {
                            this.worked_talk(&one, window, cx);
                        }
                    })),
                Role::Button,
                said,
            )
        };
        let acts = div().ml(indent).flex().items_center().gap(look.length(token::SPACE_3)).child(mark).child(talk);
        labelled(
            div()
                .id(SharedString::from(format!("worked-entry:{}", entry.id)))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .py(look.length(token::SPACE_1))
                .child(head)
                .child(page)
                .child(acts),
            Role::ListItem,
            entry.name.clone(),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_walks_fixture_reads_as_what_fleet_serves() {
        let read = ipc::decode::<ipc::WorkedWith>("WorkedWith", include_bytes!("../../fixtures/retro-worked-with.json")).expect("reads");
        assert_eq!(read.entries.len(), 6);
        let handed: Vec<&str> = read.entries.iter().filter(|entry| entry.suggestion.handed).map(|entry| entry.name.as_str()).collect();
        assert_eq!(handed, ["Quiet row"], "handed absent is not handed");
        assert_eq!(read.nothing_to_add, ["Pocket", "Settings", "Walk player"]);
    }

    #[test]
    fn a_suggestion_with_no_lines_draws_its_words_added_or_struck() {
        let read = ipc::decode::<ipc::WorkedWith>("WorkedWith", include_bytes!("../../fixtures/retro-worked-with.json")).expect("reads");
        let mut chip = read.entries.into_iter().find(|entry| entry.name == "Chip").expect("the doc with no lines").suggestion;
        assert_eq!(super::drawn_lines(&chip), [(ipc::WorkedMark::Added, chip.words.as_str())]);
        chip.change = ipc::WorkedChange::Remove;
        assert_eq!(super::drawn_lines(&chip), [(ipc::WorkedMark::Removed, chip.words.as_str())]);
    }
}
