//! The Needs you panel as he reads it when he takes a Job's work in as pictures (`take_in` = look). A press on a row,
//! except a walk's, which starts the walk, swaps the list for that one item, under a head that reads Needs you and where it stands among the items; Esc or ←
//! goes back and ↑ ↓ move between items. A command is its steps as a row of chips with the command under them, and a
//! question whose options carry pictures is `look_question.rs`'s. At the default way, `read`, none of this is drawn and the
//! panel is as it was.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{div, prelude::*, AnyElement, Bounds, ClipboardItem, Context, Pixels, FontWeight, Image, ImageFormat, Role, SharedString, Window};
use ipc::{LeadPicture, NeedsYouAct, NeedsYouRow};

use super::acts::{button, Tone};
use super::dock::{row_options, Thing};
use super::look_mix::Taken;
use super::rows::{glyph, tip, Size};
use super::wire::encoded;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::ways;

/// A still of a question's option, as far as it has been read.
pub(super) enum Still {
    Reading,
    Ready(Arc<Image>),
    /// Fleet would not give it: the option is drawn without one.
    Unread,
}

/// What a finished Job's last picture reads as.
#[derive(Default, Clone)]
pub(super) enum Lead {
    #[default]
    Unasked,
    /// Asked of Fleet for the `done_since` it holds, and not answered yet.
    Asked,
    /// The Job showed none before it said it was done: the card leads with its summary.
    Absent,
    Is(LeadPicture),
}

/// What the panel remembers of one Job's Look: the stills it read, the parts taken into each question's mix, and the
/// picture the done card leads with.
#[derive(Default)]
pub(super) struct Looked {
    pub stills: HashMap<String, Still>,
    pub taken: HashMap<String, Vec<Taken>>,
    pub lead: Lead,
    /// The `done_since` the lead was asked for.
    pub lead_for: Option<String>,
    /// Where the Your mix bar was last drawn, so the panel can scroll it clear of its edge.
    pub mix_at: Rc<Cell<Bounds<Pixels>>>,
    /// The mix changed: the bar, once drawn at its new height, scrolls itself whole into the panel's view.
    pub reveal_mix: Rc<Cell<bool>>,
    /// How wide each option's picture was last drawn, by item and option, so its labels are placed by the width it has.
    pub widths: Rc<std::cell::RefCell<HashMap<String, f32>>>,
}

/// Whether a row opens as a page of its own in Look: a question asked in pictures, a sketch, a walk or a command.
fn pages_itself(row: &NeedsYouRow) -> bool {
    match &row.act {
        NeedsYouAct::Answer { options, .. } => options.iter().any(|option| option.picture.is_some()),
        NeedsYouAct::OpenSketch { .. } | NeedsYouAct::Walk { .. } | NeedsYouAct::Run { .. } => true,
        NeedsYouAct::Steps { command, .. } => command.is_some(),
        _ => false,
    }
}

/// Whether Look opens the row whole where it is pressed, which every question already did. A walk
/// is not: its press starts the walk, one press as at read, and ↑ ↓ still reach its stops.
pub(super) fn opens_whole(act: &NeedsYouAct) -> bool {
    matches!(act, NeedsYouAct::OpenSketch { .. } | NeedsYouAct::Run { .. } | NeedsYouAct::Steps { command: Some(_), .. })
}

/// Whether a thing of the list has a page of its own to open: the items ↑ ↓ move between.
fn has_page(thing: &Thing) -> bool {
    match thing {
        Thing::Ask(_) | Thing::Lapsed(_) => true,
        Thing::Row(row) => !row_options(row).is_empty() || pages_itself(row),
        Thing::Sheet(_) => false,
    }
}

/// The format a still is in, read from its first bytes, for gpui to draw.
fn format_of(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(ImageFormat::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        Some(ImageFormat::Jpeg)
    } else if bytes.starts_with(b"GIF8") {
        Some(ImageFormat::Gif)
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some(ImageFormat::Webp)
    } else {
        None
    }
}

impl JobView {
    /// The things the panel can open whole, in the list's order, by their keys.
    fn look_order(&self, id: &str, cx: &gpui::App) -> Vec<String> {
        self.things(id, cx).0.iter().filter(|thing| has_page(thing)).map(Self::thing_key).collect()
    }

    /// Where Fleet serves a picture an option or the Job carries: an address of its own, or a file the Job showed.
    pub(super) fn still_path(job: &str, image: &str) -> String {
        if image.starts_with("/sessions/") || image.starts_with("/files/") {
            image.to_string()
        } else {
            format!("/sessions/shown?session_id={}&path={}", encoded(job), encoded(image))
        }
    }

    /// Read what is drawn that is not on the wire already: the picture the Job's done card shows, and in Look the stills of
    /// its questions. Called as the Job's views change; a still is read once.
    pub(super) fn want_looks(&mut self, id: &gpui::SharedString, cx: &mut Context<Self>) {
        if self.shown.as_ref() != Some(id) {
            return;
        }
        self.want_lead(id, cx);
        if !ways::looks() {
            return;
        }
        let wanted: Vec<String> = self
            .needs_of(id, cx)
            .into_iter()
            .flat_map(|view| view.sections.iter().flat_map(|section| section.rows.iter()))
            .flat_map(|row| row_options(row).iter().filter_map(|option| option.picture.as_ref().map(|picture| picture.image.clone())))
            .collect();
        for image in wanted {
            if self.pages.get(id).is_none_or(|page| page.dock.looked.stills.contains_key(&image)) {
                continue;
            }
            if let Some(page) = self.pages.get_mut(id) {
                page.dock.looked.stills.insert(image.clone(), Still::Reading);
            }
            let path = Self::still_path(id, &image);
            self.read_still(id.clone(), image, path, cx);
        }
    }

    /// One still, kept under `key`, off the main thread; with no Fleet, the mock's own.
    pub(super) fn read_still(&mut self, job: gpui::SharedString, key: String, path: String, cx: &mut Context<Self>) {
        self.fetch(
            path,
            cx,
            move |this, answer, cx| {
                let bytes = answer.ok().filter(|(status, _)| (200..300).contains(status)).map(|(_, bytes)| bytes);
                this.keep_still(&job, key, bytes, cx);
            },
            |name| crate::mock::still(name).map(<[u8]>::to_vec),
        );
    }

    /// Ask Fleet for `path` off the main thread and run `done` with its answer on it. With no Fleet, as on mock data,
    /// `mocked` answers for the whole path, and the answer lands after the draw that asked.
    pub(super) fn fetch(
        &mut self,
        path: String,
        cx: &mut Context<Self>,
        done: impl FnOnce(&mut JobView, Result<(u16, Vec<u8>), String>, &mut Context<JobView>) + 'static,
        mocked: impl FnOnce(&str) -> Option<Vec<u8>> + 'static,
    ) {
        let Some(port) = self.port(cx) else {
            let bytes = mocked(&path);
            cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |this, cx| match bytes {
                    Some(bytes) => done(this, Ok((200, bytes)), cx),
                    None => done(this, Ok((404, Vec::new())), cx),
                });
            })
            .detach();
            return;
        };
        cx.spawn(async move |this, cx| {
            let answer = cx
                .background_executor()
                .spawn(async move {
                    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
                    runtime.block_on(crate::transport::get(port, &path))
                })
                .await;
            let _ = this.update(cx, |this, cx| done(this, answer, cx));
        })
        .detach();
    }

    fn keep_still(&mut self, job: &str, image: String, bytes: Option<Vec<u8>>, cx: &mut Context<Self>) {
        let still = match bytes.and_then(|bytes| format_of(&bytes).map(|format| Image::from_bytes(format, bytes))) {
            Some(image) => Still::Ready(Arc::new(image)),
            None => Still::Unread,
        };
        if let Some(page) = self.pages.get_mut(job) {
            page.dock.looked.stills.insert(image, still);
        }
        cx.notify();
    }

    // ---- The panel ---------------------------------------------------------------------------------------------

    /// ↑ ↓ in an open item: the previous or the next item, where there is one.
    pub(super) fn look_step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let order = self.look_order(&id, cx);
        let here = self.dock_of(&id).and_then(|dock| dock.detail.as_ref()).and_then(|key| order.iter().position(|one| one == key));
        let Some(here) = here else { return };
        let to = here as isize + by;
        if to < 0 || to as usize >= order.len() {
            return;
        }
        self.set_needs(true, Some(order[to as usize].clone()), window, cx);
    }

    /// Where the open item stands among the ones that open whole: `None` when the open item is not one of them.
    pub(super) fn look_place(&self, id: &str, cx: &gpui::App) -> Option<Place> {
        let key = self.dock_of(id).and_then(|dock| dock.detail.clone())?;
        let order = self.look_order(id, cx);
        let at = order.iter().position(|one| *one == key)?;
        Some(Place { at, total: order.len() })
    }

    /// The pieces of an open item's head that the amber Needs you band carries: Back at its left, where the item
    /// stands beside the words Needs you, and the way to the previous and next item at its right.
    pub(super) fn look_band_keys(&self, place: Place, look: &Look, cx: &Context<Self>) -> BandKeys {
        let (before, after) = (place.at > 0, place.at + 1 < place.total);
        let ink = look.color(token::FG_INVERSE);
        let key = |name: &'static str, said: &'static str, icon: &'static str, on: bool| {
            let press = div()
                .id(name)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::H_CONTROL_SM))
                .rounded(look.length(token::RADIUS_MD))
                .tooltip(tip(said))
                .child(glyph(look, icon, Size::Small, ink));
            if on {
                press.cursor_pointer().hover(|style| style.bg(ink.opacity(0.2)))
            } else {
                press.opacity(0.4)
            }
        };
        let back = labelled(
            key("needs-back", "Back", "chevron-left", true).on_click(cx.listener(|this, _, window, cx| {
                cx.stop_propagation();
                this.set_needs(true, None, window, cx)
            })),
            Role::Button,
            "Back",
        )
        .into_any_element();
        let step = |name: &'static str, said: &'static str, icon: &'static str, by: isize, on: bool| {
            labelled(
                key(name, said, icon, on).when(on, |press| {
                    press.on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.look_step(by, window, cx)
                    }))
                }),
                Role::Button,
                said,
            )
            .into_any_element()
        };
        let said = format!("{} of {}", place.at + 1, place.total);
        let stands = labelled(
            div()
                .id("needs-place")
                .flex_none()
                .text_size(look.length(token::TEXT_XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .child(SharedString::from(said.clone())),
            Role::Status,
            said,
        )
        .into_any_element();
        BandKeys {
            back,
            stands,
            previous: step("needs-previous", "Previous item", "chevron-up", -1, before),
            next: step("needs-next", "Next item", "chevron-down", 1, after),
        }
    }

    /// The title of an open item, as a question is titled.
    pub(super) fn look_title(&self, text: &str, look: &Look) -> AnyElement {
        div()
            .id("needs-title")
            .text_size(look.length(token::TEXT_LG))
            .line_height(look.length(token::LEADING_LG))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .text_color(look.color(token::FG_DEFAULT))
            .child(SharedString::from(text.to_string()))
            .into_any_element()
    }

    // ---- A command ---------------------------------------------------------------------------------------------

    /// A command or a procedure whole, as the card draws it: its words with Run, Copy, Done and ×, the numbered steps with a command
    /// in backticks as code, then the command in a mono well, and its run under it. A command meant for another Mac has no Run: a
    /// chip names that Mac, and Copy stands in its place. A procedure with no command has the steps alone.
    pub(super) fn look_command(&self, id: &SharedString, row: &NeedsYouRow, command: Option<&str>, steps: &[String], look: &Look, cx: &Context<Self>) -> AnyElement {
        let mark = command.and_then(|command| self.dock_of(id).and_then(|dock| dock.runs.get(command).cloned()));
        let held = matches!(mark, Some(super::dock::RunMark::Running | super::dock::RunMark::Passed));
        let macs = crate::pairing::macs(cx);
        let away = super::run_mac::elsewhere(macs, row.on.as_deref());
        let on = command.and(away.as_deref()).map(|name| {
            let hue = macs.iter().find(|one| one.name == name).map_or_else(|| look.color(token::FG_MUTED), |one| crate::settings::macs::colour_of(look, one.colour));
            crate::pairing::pill_capped(look, "look-run-on".into(), &format!("On {name}"), hue)
        });
        // Run runs it where the Job works; for a command meant for another Mac, Copy stands in its place.
        let run = command.filter(|_| away.is_none()).map(|command| {
            let run_text = command.to_string();
            labelled(
                button(look, "look-run", "Run", Tone::Primary, false, None, !held).when(!held, |press| {
                    press.on_click(cx.listener(move |this, _, window, cx| this.run_item(run_text.clone(), window, cx)))
                }),
                Role::Button,
                "Run",
            )
        });
        let copy = command.map(|command| {
            let copy_text = command.to_string();
            labelled(
                button(look, "look-copy", "Copy", Tone::Secondary, false, None, true)
                    .tooltip(tip("Copy the command, to run it on another Mac"))
                    .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copy_text.clone()))),
                Role::Button,
                "Copy",
            )
        });
        // He did it himself, here or on another Mac: Done closes it, as a To do row's Done does.
        let done = (row.source == ipc::WaitingSource::Agent).then(|| {
            let item = row.id.clone();
            labelled(
                button(look, "look-done", "Done", Tone::Secondary, false, None, true)
                    .tooltip(tip("You did it: close this and tell the Job"))
                    .on_click(cx.listener(move |this, _, window, cx| this.done_row(&item, None, window, cx))),
                Role::Button,
                "Done",
            )
        });
        let ran = mark.as_ref().map(|mark| {
            let (icon, said) = mark.look();
            div().id("look-run-mark").flex_none().tooltip(tip(said)).child(glyph(look, icon, Size::Small, look.color(token::FG_MUTED)))
        });
        let well = command.map(|command| {
            let well_text = command.to_string();
            labelled(
                div()
                    .id("look-command")
                    .w_full()
                    .cursor_pointer()
                    .tooltip(tip("Press to copy"))
                    .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(well_text.clone())))
                    .p(look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_SM))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_SUBTLE))
                    .bg(look.color(token::SURFACE_WELL))
                    .font_family(super::rows::mono(look))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(SharedString::from(command.to_string())),
                Role::Group,
                "Command",
            )
        });
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .child(div().flex_1().min_w_0().child(self.look_title(&row.text, look)))
                    .children(ran)
                    .children(on)
                    .children(copy)
                    .children(done)
                    .children(run)
                    .children(self.away_button(row, look, cx)),
            )
            // The steps in order, a command in backticks as code, as the To do's steps are drawn.
            .children((!steps.is_empty()).then(|| labelled(div().id("look-steps").w_full().child(self.step_lines(&row.id, steps, look)), Role::List, "Steps")))
            .children(well)
            .children(command.and_then(|command| crate::terminal::run::under_item(id, command, cx)))
            .into_any_element()
    }
}

/// Where the open item stands among those that open whole: its place, from 0, and how many there are.
#[derive(Clone, Copy)]
pub(super) struct Place {
    pub at: usize,
    pub total: usize,
}

/// The parts of an open item's head the amber band carries.
pub(super) struct BandKeys {
    pub back: AnyElement,
    pub stands: AnyElement,
    pub previous: AnyElement,
    pub next: AnyElement,
}
