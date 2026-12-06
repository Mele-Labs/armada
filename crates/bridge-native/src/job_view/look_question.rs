//! A question asked in pictures (`WaitingOption.picture`), in the Needs you panel when he looks: the options side by
//! side as stills, the Job's pick ringed in accent, parts outlined to take across the pictures, and the Your mix bar
//! under them. A press on a picture outside its parts takes the option whole, as `1` to `9` do; Send mix (↵) posts the
//! parts taken to `answer_waiting_parts`. With `look_questions` at `pictures_whole` a press takes the whole option and
//! no part is outlined and no mix is built.
//!
//! **Stills for now**: each option is the image Fleet hands over, with its part boxes drawn over it. Live drawing
//! waits on the browser embedding in the documents reader talk.
//!
//! **Parts are outlined with gpui's own dashed border.** A pointer press lands on the picture, which finds the part under
//! it by position (`look_mix::part_at`); each part is also a stop of its own for the keyboard, where Enter or Space takes it.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{canvas, div, img, prelude::*, px, relative, AnyElement, Bounds, ClickEvent, Context, FontWeight, ObjectFit, Pixels, Role, SharedString, Window};
use ipc::{NeedsYouRow, WaitingOption};

use super::acts::{button, kbd, Tone};
use super::look_dock::Still;
use super::look_mix::{body, fractions, is_taken, label_drops, part_at, pill, toggled, Tab, Taken};
use super::rows::{glyph, tip, Size};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::ways;

/// Whether a question's pictures carry named parts to mix, which the Needs you card then draws as `look_pictures` does and not as
/// flat stills. A question with no parts, or with the mix off, keeps the flat card.
pub(super) fn pictured_parts(options: &[WaitingOption]) -> bool {
    ways::mixes_parts() && options.iter().any(|option| option.picture.as_ref().is_some_and(|picture| !picture.parts.is_empty()))
}

/// The narrowest an option's card is drawn, in `--space-12`s, before the panel stands them in fewer columns, never below two.
const NARROWEST: f32 = 4.;

impl JobView {
    /// The question's title, then its pictures and the Your mix bar.
    pub(super) fn look_question(&self, id: &SharedString, row: &NeedsYouRow, options: &[WaitingOption], look: &Look, cx: &Context<Self>) -> AnyElement {
        div()
            .id("look-question")
            .w_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .child(self.look_title(&row.text, look))
            .child(self.look_pictures(id, row, options, look, cx))
            .into_any_element()
    }

    /// The hint, the options as cards with their parts outlined, and the Your mix bar: the question without its title, as the
    /// Needs you card draws it under its own.
    pub(super) fn look_pictures(&self, id: &SharedString, row: &NeedsYouRow, options: &[WaitingOption], look: &Look, cx: &Context<Self>) -> AnyElement {
        let mixes = ways::mixes_parts();
        let taken: Vec<Taken> = self.dock_of(id).and_then(|dock| dock.looked.taken.get(&row.id).cloned()).unwrap_or_default();
        let pick = ways::pick_of(options);
        // With pictures_whole there are no parts to press, and the hint is left out.
        let hint = mixes.then_some("Press a picture to take it whole, or press labelled parts across pictures.");
        let across = self.look_across(id, options.len(), look);
        let rows = options.chunks(across).enumerate().map(|(line, chunk)| {
            let cards = chunk.iter().enumerate().map(|(at, option)| {
                let at = line * across + at;
                self.look_option(id, row, at, option, pick == Some(at), &taken, mixes, look, cx)
            });
            // A short last row keeps the width of the others.
            let blanks = (0..across - chunk.len()).map(|_| div().flex_1().min_w_0().into_any_element());
            div().w_full().flex().items_start().gap(look.length(token::SPACE_3)).children(cards).children(blanks).into_any_element()
        });
        div()
            .id("look-pictures")
            .w_full()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .children(hint.map(|hint| div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_MUTED)).child(hint)))
            .children(rows)
            .children(mixes.then(|| self.look_mix_bar(id, row, options, &taken, look, cx)))
            .into_any_element()
    }

    /// How many options stand side by side: as many as the panel holds at their narrowest, and never fewer than two.
    fn look_across(&self, id: &SharedString, options: usize, look: &Look) -> usize {
        let panel = self.pages.get(id).map(|page| f32::from(page.list.viewport_bounds().size.width)).unwrap_or_default();
        let gap = f32::from(look.length(token::SPACE_3));
        // The panel's own sides and its card's padding come off what the thread holds.
        let inside = panel - f32::from(look.length(token::SPACE_4)) * 2. - f32::from(look.length(token::BORDER_WIDTH)) * 2.;
        let narrowest = f32::from(look.length(token::SPACE_12)) * NARROWEST;
        if panel <= 0. {
            return options.max(1);
        }
        // Never fewer than two side by side: a narrow panel scales the pictures down rather than stacking them.
        (((inside + gap) / (narrowest + gap)).floor() as usize).clamp(options.min(2).max(1), options.max(1))
    }

    /// One option: its head, and its still in a well with its parts over it.
    #[allow(clippy::too_many_arguments)]
    fn look_option(
        &self,
        id: &SharedString,
        row: &NeedsYouRow,
        at: usize,
        option: &WaitingOption,
        pick: bool,
        taken: &[Taken],
        mixes: bool,
        look: &Look,
        cx: &Context<Self>,
    ) -> AnyElement {
        let name = ways::name_of(&option.label).to_string();
        let edge = look.length(token::BORDER_WIDTH);
        let accent = look.color(token::ACCENT);
        let still = option.picture.as_ref().map(|picture| (picture, self.dock_of(id).and_then(|dock| dock.looked.stills.get(&picture.image))));
        let key = at + 1;
        let whole_item = row.id.clone();
        let cap = div()
            .id(SharedString::from(format!("look-key:{}:{at}", row.id)))
            .flex_none()
            .tooltip(tip(format!("Takes {name} whole")))
            .child(kbd(look, &key.to_string()));
        // The name, then the pill and the key cap at the right end; a card too narrow for all three wraps the pill and cap under the name.
        let head = div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .child(
                div()
                    .flex_grow(1.)
                    .max_w_full()
                    .text_size(look.length(token::TEXT_2XS))
                    .line_height(look.length(token::LEADING_2XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(SharedString::from(name.clone())),
            )
            .child(
                div()
                    .flex_none()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .children(pick.then(|| {
                        div()
                            .id(SharedString::from(format!("look-pick:{}:{at}", row.id)))
                            .flex_none()
                            .px(look.length(token::SPACE_2))
                            .rounded_full()
                            .bg(look.color(token::ACCENT_MUTED))
                            .text_size(look.length(token::TEXT_2XS))
                            .line_height(look.length(token::LEADING_2XS))
                            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                            .text_color(accent)
                            .child("My pick")
                    }))
                    .child(cap),
            );
        let picture = still.map(|(picture, read)| {
            let ratio = picture.width.max(1) as f32 / picture.height.max(1) as f32;
            let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
            let measured = bounds.clone();
            // The width this picture was drawn at the last time: a frame knows its own only once it has been laid out.
            let (widths, width_key) = (self.dock_of(id).map(|dock| dock.looked.widths.clone()), format!("{}:{at}", row.id));
            let wide = widths.as_ref().and_then(|widths| widths.borrow().get(&width_key).copied()).unwrap_or(0.);
            let pressed = (picture.clone(), bounds, whole_item.clone());
            let body = match read {
                Some(Still::Ready(image)) => img(image.clone()).absolute().size_full().object_fit(ObjectFit::Fill).into_any_element(),
                Some(Still::Unread) => div().absolute().size_full().bg(look.color(token::BG_HOVER)).into_any_element(),
                _ => div().absolute().size_full().rounded(look.length(token::RADIUS_SM)).bg(look.color(token::FG_DEFAULT).opacity(0.07)).into_any_element(),
            };
            // Labels are about ten points on a picture drawn wide and shrink with a narrow one, so they stay clear of one another.
            let squeeze = 0.7 + 0.15 * if wide > 0. { (wide / (f32::from(look.length(token::SPACE_12)) * 6.)).clamp(0., 1.) } else { 1. };
            // A label starts at its part's top-left and steps down under any label it would cover, so no two overlap at any width.
            let drops = label_drops(
                picture,
                wide,
                Tab {
                    char_width: f32::from(look.length(token::TEXT_2XS)) * squeeze * 0.6,
                    height: f32::from(look.length(token::LEADING_2XS)) * squeeze + 2. * f32::from(edge),
                    lift: f32::from(look.length(token::SPACE_2)),
                    inset: f32::from(look.length(token::SPACE_1)) * 1.5,
                    pad: f32::from(look.length(token::SPACE_1) + edge),
                    gap: f32::from(edge),
                },
            );
            // Each part is a box and a label tab: the tabs are laid over every box, so a later part's edge never cuts an earlier part's label.
            let mut tabs = Vec::new();
            let parts: Vec<AnyElement> = picture.parts.iter().enumerate().filter(|_| mixes).map(|(index, part)| {
                let [x, y, w, h] = fractions(picture, part);
                let on = is_taken(taken, at as u32, &part.name);
                let said = format!("{} of {name}", part.label);
                let ink = if on { look.color(token::SKETCH_TEAL) } else { look.color(token::BORDER_STRONG) };
                let (item, taking) = (row.id.clone(), part.name.clone());
                let tab = div()
                    .absolute()
                    .top(px(drops.get(index).copied().unwrap_or(0.)) - look.length(token::SPACE_2))
                    .left(look.length(token::SPACE_1) * 1.5)
                    .px(look.length(token::SPACE_1))
                    .rounded(look.length(token::RADIUS_SM))
                    .border(edge)
                    .border_color(if on { look.color(token::SKETCH_TEAL) } else { look.color(token::BORDER_DEFAULT) })
                    .bg(if on { look.color(token::SKETCH_TEAL) } else { look.color(token::SURFACE_CARD) })
                    .text_size(look.length(token::TEXT_2XS) * squeeze)
                    .line_height(look.length(token::LEADING_2XS) * squeeze)
                    .text_color(if on { look.color(token::FG_INVERSE) } else { look.color(token::FG_MUTED) })
                    .whitespace_nowrap()
                    .child(SharedString::from(part.label.clone()));
                tabs.push(div().absolute().left(relative(x)).top(relative(y)).w(relative(w)).child(tab).into_any_element());
                labelled(
                    div()
                        .id(SharedString::from(format!("look-part:{}:{at}:{}", row.id, part.name)))
                        .absolute()
                        .left(relative(x))
                        .top(relative(y))
                        .w(relative(w))
                        .h(relative(h))
                        .rounded(look.length(token::RADIUS_SM))
                        .border(if on { edge * 2. } else { edge })
                        .border_color(ink)
                        .when(!on, |part| part.border_dashed())
                        .when(on, |part| part.bg(look.color(token::ACCENT_FAINT)))
                        .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                        .tab_index(0)
                        // A pointer press lands on the picture, which finds this part by where it fell; a key press is the part's own.
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            if event.mouse_position().is_none() {
                                this.look_take_part(&item, at as u32, &taking, window, cx);
                            }
                        })),
                    Role::Button,
                    said,
                )
                .into_any_element()
            }).collect();
            let whole_at = at;
            let taking_whole = format!("Take {name} whole");
            let drawn = div()
                .id(SharedString::from(format!("look-picture:{}:{at}", row.id)))
                .relative()
                .w_full()
                .aspect_ratio(ratio)
                .cursor_pointer()
                .child(body)
                .children(parts)
                .children(tabs)
                .child(
                    canvas(
                        move |area, window, _| {
                            // The labels are placed by the width drawn, which is known only once it has been: draw again when it changed.
                            if let Some(widths) = &widths {
                                let now = f32::from(area.size.width);
                                if widths.borrow().get(&width_key).is_none_or(|was| (was - now).abs() > 0.5) {
                                    widths.borrow_mut().insert(width_key.clone(), now);
                                    window.refresh();
                                }
                            }
                            measured.set(area)
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    let (picture, bounds, item) = (&pressed.0, &pressed.1, &pressed.2);
                    let area = bounds.get();
                    let part = event.mouse_position().filter(|_| ways::mixes_parts()).and_then(|at| {
                        let local = at - area.origin;
                        part_at(picture, f32::from(area.size.width), f32::from(local.x), f32::from(local.y))
                    });
                    match part.and_then(|part| picture.parts.get(part)) {
                        Some(part) => {
                            // The keys stay with the panel, so Return sends the mix.
                            window.focus(&this.dock_focus, cx);
                            this.look_take_part(item, whole_at as u32, &part.name.clone(), window, cx);
                        }
                        None => this.look_take_whole(item, whole_at, window, cx),
                    }
                }));
            labelled(drawn, Role::Button, taking_whole).into_any_element()
        });
        let well = div()
            .w_full()
            .p(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_SM))
            .border(edge)
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::SURFACE_WELL))
            .children(picture);
        let card = div()
            .id(SharedString::from(format!("look-option:{}:{at}", row.id)))
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .p(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .bg(look.color(token::SURFACE_CARD))
            .border(if pick { edge * 2. } else { edge })
            .border_color(if pick { accent } else { look.color(token::BORDER_DEFAULT) })
            .shadow(look.shadows(token::SHADOW_CARD))
            .child(head)
            .child(well);
        labelled(card, Role::Group, if pick { format!("{name}, my pick") } else { name }).into_any_element()
    }

    /// Your mix: what is taken, as pills, with Clear and Send mix at the end.
    fn look_mix_bar(&self, id: &SharedString, row: &NeedsYouRow, options: &[WaitingOption], taken: &[Taken], look: &Look, cx: &Context<Self>) -> AnyElement {
        let teal = look.color(token::SKETCH_TEAL);
        let pills = taken.iter().filter_map(|one| pill(options, one)).enumerate().map(|(at, said)| {
            labelled(
                div()
                    .id(SharedString::from(format!("look-pill:{at}")))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .h(look.length(token::H_CONTROL_SM))
                    .pl(look.length(token::SPACE_2))
                    .pr(look.length(token::SPACE_3))
                    .rounded_full()
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(teal)
                    .text_size(look.length(token::TEXT_XS))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child(glyph(look, "check", Size::Mark, teal))
                    .child(SharedString::from(said.clone())),
                Role::ListItem,
                said,
            )
            .into_any_element()
        });
        let some = !taken.is_empty();
        let (clear_item, send_item) = (row.id.clone(), row.id.clone());
        let clear = labelled(
            button(look, "look-clear", "Clear", Tone::Ghost, false, None, some).when(some, |press| press.on_click(cx.listener(move |this, _, window, cx| this.look_clear(&clear_item, window, cx)))),
            Role::Button,
            "Clear",
        );
        let send = labelled(
            button(look, "look-send-mix", "Send mix", Tone::Primary, false, Some("\u{21b5}"), some)
                .when(some, |press| press.on_click(cx.listener(move |this, _, window, cx| this.look_send_mix(&send_item, window, cx)))),
            Role::Button,
            "Send mix",
        );
        let measured = self.dock_of(id).map(|dock| dock.looked.mix_at.clone()).unwrap_or_default();
        let pending = self.dock_of(id).map(|dock| dock.looked.reveal_mix.clone()).unwrap_or_default();
        let scroll = self.dock_of(id).map(|dock| dock.scroll.clone()).unwrap_or_default();
        let gap = look.length(token::SPACE_4);
        labelled(
            div()
                .id("look-mix")
                .relative()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(look.length(token::SPACE_3))
                .pt(look.length(token::SPACE_3))
                .border_t(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .child(
                    div()
                        .flex_grow(1.)
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .child(div().flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child("Your mix"))
                        .children(pills),
                )
                .child(div().flex_none().ml_auto().flex().items_center().gap(look.length(token::SPACE_2)).child(clear).child(send))
                .child(
                    canvas(
                        move |area, window, _| {
                            measured.set(area);
                            if pending.replace(false) {
                                // Whole in the panel's view, clear of its foot by a gap: the offset moves now and the next draw shows it.
                                let view = scroll.bounds();
                                let at = scroll.offset();
                                if view.size.height > gpui::px(0.) {
                                    if area.bottom() + gap > view.bottom() {
                                        scroll.set_offset(gpui::point(at.x, at.y - (area.bottom() + gap - view.bottom())));
                                        window.refresh();
                                    } else if area.top() < view.top() {
                                        scroll.set_offset(gpui::point(at.x, at.y + (view.top() - area.top())));
                                        window.refresh();
                                    }
                                }
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                ),
            Role::Group,
            "Your mix",
        )
        .into_any_element()
    }

    // ---- What a press does -------------------------------------------------------------------------------------

    /// A part taken, or let go where it was taken.
    pub(super) fn look_take_part(&mut self, item: &str, option: u32, part: &str, _window: &mut Window, cx: &mut Context<Self>) {
        if !ways::mixes_parts() {
            return;
        }
        if let Some(dock) = self.dock_mut() {
            toggled(dock.looked.taken.entry(item.to_string()).or_default(), option, part);
        }
        self.reveal_mix(cx);
    }

    /// Bring the whole Your mix bar into view after it changed: the bar, once drawn at its new height, scrolls the
    /// panel itself, and a redraw follows.
    fn reveal_mix(&mut self, cx: &mut Context<Self>) {
        if let Some(dock) = self.dock_mut() {
            dock.looked.reveal_mix.set(true);
        }
        cx.notify();
    }

    /// Clear lets every part go.
    pub(super) fn look_clear(&mut self, item: &str, _window: &mut Window, cx: &mut Context<Self>) {
        if let Some(dock) = self.dock_mut() {
            dock.looked.taken.remove(item);
        }
        self.reveal_mix(cx);
    }

    /// An option taken whole: the normal answer, its choice the option's index.
    pub(super) fn look_take_whole(&mut self, item: &str, option: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.answer_row(item, option, window, cx);
    }

    /// Send mix: the parts taken, as `answer_waiting_parts` takes them. With none taken nothing goes. The item goes at once, as
    /// any answered question does; Fleet's refusal brings it back with its reason and the parts as they were.
    pub(super) fn look_send_mix(&mut self, item: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        let taken = self.dock_of(&job).and_then(|dock| dock.looked.taken.get(item).cloned()).unwrap_or_default();
        if taken.is_empty() {
            return;
        }
        let body = ipc::encode(&body(&self.ask_owner(&job, item, cx), item, &taken));
        self.settle_row(item, "/sessions/waiting/answer_parts", body.map_err(|why| format!("{why:?}")), window, cx);
    }

    /// `1` to `9` in an open picture question take that option whole. Whether the key was this panel's.
    pub(super) fn look_digit(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.shown.clone() else { return false };
        let Some(key) = self.dock_of(&id).and_then(|dock| dock.detail.clone()) else { return false };
        let Some(item) = key.strip_prefix("item:") else { return false };
        let options = self
            .needs_of(&id, cx)
            .into_iter()
            .flat_map(|view| view.sections.iter().flat_map(|section| section.rows.iter()))
            .find(|row| row.id == item)
            .map(|row| super::dock::row_options(row).to_vec())
            .unwrap_or_default();
        if n == 0 || n > options.len() || !options.iter().any(|option| option.picture.is_some()) {
            return false;
        }
        let item = item.to_string();
        self.look_take_whole(&item, n - 1, window, cx);
        true
    }
}

#[cfg(test)]
mod tests {
    use gpui::{px, size, Role};

    use super::super::parts_fold::{drawn, rooted_job};

    const ASK: &str = "ask-layout";

    fn hidden(view: &gpui::Entity<super::JobView>, cx: &mut gpui::VisualTestContext) -> bool {
        view.read_with(cx, |view, _| view.pages.get("mock-01").is_some_and(|page| page.dock.hidden.contains(ASK)))
    }

    #[gpui::test]
    fn a_question_with_pictured_parts_offers_its_parts_and_its_mix_on_the_card(cx: &mut gpui::TestAppContext) {
        let (_, cx) = rooted_job(cx, "ways-look", "mock-01", size(px(1100.), px(820.)), |_| {});
        assert!(drawn(cx, Role::Button, "Header of Stacked"), "a part of a picture is a button to take it");
        assert!(drawn(cx, Role::Button, "List of Split"), "so is a part of another picture");
        assert!(drawn(cx, Role::Group, "Your mix"), "the mix stands under the pictures");
        assert!(drawn(cx, Role::Button, "Send mix"), "with Send mix");
        assert!(drawn(cx, Role::Button, "Stacked"), "and the numbered buttons still take an option whole");
    }

    #[gpui::test]
    fn a_part_taken_on_the_card_joins_the_mix_and_clear_lets_it_go(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "ways-look", "mock-01", size(px(1100.), px(820.)), |_| {});
        view.update_in(cx, |view, window, cx| {
            view.look_take_part(ASK, 0, "header", window, cx);
            view.look_take_part(ASK, 2, "list", window, cx);
        });
        super::super::parts_fold::redraw(cx);
        assert!(drawn(cx, Role::ListItem, "Header from Stacked"), "one part of the first picture is in the mix");
        assert!(drawn(cx, Role::ListItem, "List from Split"), "and one of the third");
        view.update_in(cx, |view, window, cx| view.look_clear(ASK, window, cx));
        super::super::parts_fold::redraw(cx);
        assert!(!drawn(cx, Role::ListItem, "Header from Stacked"), "Clear lets every part go");
    }

    #[gpui::test]
    fn send_mix_puts_the_question_away_at_once(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job(cx, "ways-look", "mock-01", size(px(1100.), px(820.)), |_| {});
        view.update_in(cx, |view, window, cx| view.look_send_mix(ASK, window, cx));
        assert!(!hidden(&view, cx), "with no part taken nothing goes");
        view.update_in(cx, |view, window, cx| {
            view.look_take_part(ASK, 0, "header", window, cx);
            view.look_send_mix(ASK, window, cx);
        });
        assert!(hidden(&view, cx), "the question is gone from the card while Fleet answers");
    }

    #[gpui::test]
    fn a_question_whose_pictures_are_taken_whole_keeps_the_flat_card(cx: &mut gpui::TestAppContext) {
        let (_, cx) = rooted_job(cx, "ways-look", "mock-01", size(px(1100.), px(820.)), |_| {});
        // Held after the Job opens: opening it reads the scenario's own preferences back.
        crate::ways::set_look(ipc::TakeIn::Look, ipc::LookQuestions::PicturesWhole, ipc::LookResults::PictureEvery);
        super::super::parts_fold::redraw(cx);
        assert!(drawn(cx, Role::Button, "Choose Stacked (Recommended)"), "the numbered buttons stand as they did");
        assert!(!drawn(cx, Role::Button, "Header of Stacked"), "with no part to take");
        assert!(!drawn(cx, Role::Group, "Your mix"), "and no mix");
    }
}
