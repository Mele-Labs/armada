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
    HandWorked, WorkedEntry as Entry, WorkedKind as Kind, WorkedLands as Lands, WorkedOffer as Offer, WorkedSuggestion as Suggestion,
    WorkedTouched as Touched, WorkedWith,
};

use super::acts::{button, Tone};
use super::records::chip;
use super::rows::{glyph, mono, tip, Size};
use super::side_list::Tab;
use super::wire::encoded;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

const TITLE: &str = "What it worked with";
const HAND: &str = "Send to the Job";
const NONE: &str = "No feature or design entry read or changed";
const WITH_JOB: &str = "With this Job until it lands";

/// What the part holds for one Job.
#[derive(Default)]
pub(super) struct WorkedHeld {
    read: Option<Vec<Entry>>,
    /// Suggestions ticked, by id.
    ticked: HashSet<String>,
    /// Suggestions handed to the Job, by id.
    handed: HashSet<String>,
}

/// A kind's glyph, hue and word.
fn kind_look(kind: Kind) -> (&'static str, Token, &'static str) {
    match kind {
        Kind::Feature => ("blocks", token::ACCENT, "Feature"),
        Kind::Design => ("swatch-book", token::TOOL_LOOK, "Design entry"),
    }
}

fn offer_look(offer: Offer) -> (&'static str, Token) {
    match offer {
        Offer::Section => ("blocks", token::ACCENT),
        Offer::Pattern => ("component", token::TOOL_RUN),
        Offer::Doc => ("file-text", token::TOOL_CHANGE),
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
                    Ok((status, bytes)) if (200..300).contains(&status) => ipc::decode::<WorkedWith>("WorkedWith", &bytes).ok().map(|read| read.entries),
                    _ => None,
                };
                if let Some(page) = this.pages.get_mut(&job) {
                    let held = &mut page.bands.goal.worked;
                    // What Fleet says was handed seeds the Job's marks, so they stand across a reopen.
                    held.handed.extend(entries.iter().flatten().filter(|entry| entry.suggestion.handed).map(|entry| entry.suggestion.id.clone()));
                    held.read = entries;
                    cx.notify();
                }
            },
            move |_| crate::mock::worked_with(&mocked),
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
        let entries = held.read.as_ref()?;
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
        let body = if entries.is_empty() {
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
                    .gap(look.length(token::SPACE_2))
                    .p(look.length(token::SPACE_2))
                    .children(entries.iter().map(|entry| self.worked_row(job, held, entry, look, cx))),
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
        let (touched_hue, touched_said) = match entry.touched {
            Touched::Read => (token::FG_MUTED, "Read"),
            Touched::Changed => (token::DIFF_ADD_FG, "Changed"),
        };
        let touched = labelled(
            chip(look, touched_hue, touched_said).id(SharedString::from(format!("worked-touched:{}", entry.id))).tooltip(tip(entry.how.clone())),
            Role::Label,
            format!("{touched_said}: {}", entry.name),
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

        // The tick's column: the box while it can be ticked, the Job's mark once handed.
        let mark = if handed {
            labelled(
                div()
                    .id(SharedString::from(format!("worked-with-job:{}", suggestion.id)))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(look.length(token::SPACE_4))
                    .tooltip(tip(WITH_JOB))
                    .child(glyph(look, "bot", Size::Small, look.color(token::STATUS_RUNNING))),
                Role::Image,
                format!("{WITH_JOB}: {name}"),
            )
        } else {
            let (job, id) = (job.clone(), suggestion.id.clone());
            labelled(
                div()
                    .id(SharedString::from(format!("worked-tick:{}", suggestion.id)))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(look.length(token::SPACE_4))
                    .rounded(look.length(token::RADIUS_SM))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(gpui::transparent_black())
                    .cursor_pointer()
                    .tab_index(0)
                    .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                    .tooltip(tip(if ticked { "Ticked to send to the Job" } else { "Tick to send to the Job" }))
                    .aria_toggled(if ticked { Toggled::True } else { Toggled::False })
                    .child(glyph(look, if ticked { "square-check" } else { "square" }, Size::Small, look.color(if ticked { token::ACCENT } else { token::FG_MUTED })))
                    .on_click(cx.listener(move |this, _, _, cx| this.worked_tick(&job, &id, cx))),
                Role::CheckBox,
                format!("Tick {name}"),
            )
        };
        let (offer_glyph, offer_hue) = offer_look(suggestion.kind);
        let offer = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_SM))
            .bg(look.color(offer_hue).opacity(0.18))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(look.color(offer_hue))
            .child(glyph(look, offer_glyph, Size::Small, look.color(offer_hue)))
            .child(SharedString::from(offer_said(suggestion)));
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
        let line = div().flex().items_center().gap(look.length(token::SPACE_2)).child(mark).child(offer);
        // Under the tick's column, so the words, the place and the Job's line start at one edge.
        let indent = look.length(token::SPACE_4) + look.length(token::SPACE_2);
        let place = small()
            .id(SharedString::from(format!("worked-place:{}", suggestion.id)))
            .flex_1()
            .min_w_0()
            .truncate()
            .font_family(mono(look))
            .text_color(look.color(token::FG_SUBTLE))
            .tooltip(tip(lands_said(suggestion)))
            .child(SharedString::from(suggestion.place.clone()));
        let with_job = handed.then(|| {
            labelled(
                small()
                    .id(SharedString::from(format!("worked-held:{}", suggestion.id)))
                    .pl(indent)
                    .text_color(look.color(token::STATUS_RUNNING))
                    .child(WITH_JOB),
                Role::Status,
                format!("{WITH_JOB}: {name}"),
            )
        });
        let fill = if handed {
            look.color(token::STATUS_RUNNING_BG)
        } else if ticked {
            look.color(token::ACCENT_FAINT)
        } else {
            look.color(token::BG_SUNKEN)
        };
        let edge = if ticked { look.color(token::ACCENT) } else { look.color(token::BORDER_SUBTLE) };
        let offered = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .p(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(edge)
            .bg(fill)
            .child(line)
            .child(small().pl(indent).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(suggestion.words.clone())))
            .children(with_job)
            // Talk it over at the foot's right, one column down the list, inside the pane however narrow.
            .child(div().flex().items_center().gap(look.length(token::SPACE_2)).pl(indent).child(place).child(talk));
        labelled(
            div()
                .id(SharedString::from(format!("worked-entry:{}", entry.id)))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .py(look.length(token::SPACE_1))
                .rounded(look.length(token::RADIUS_MD))
                .child(head)
                .child(offered),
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
        assert!(read.entries.iter().all(|entry| !entry.suggestion.handed), "handed absent is not handed");
    }
}
