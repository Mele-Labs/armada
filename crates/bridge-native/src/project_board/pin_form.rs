//! A pinned command's form and what its confirm adds: the row under a pin that asks for values, a select for an input
//! with choices and a field for any other, then Run and Cancel; and in the confirm, where it runs and what its dry run
//! printed. `docs/practices/protocol/projects.md`, *Pinned commands*.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, MouseButton, Pixels, Role, SharedString};
use gpui_component::input::Input;

use super::acts::{choice_name, Value};
use super::board::{Asking, Board};
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::settings::view::ring_colour;
use crate::titlebar::parts::{glyph, mono, tip};

/// How wide a select is in the form, in `SPACE_12`s, so the selects of two pins sit in one column.
const SELECT_UNITS: f32 = 2.;

impl Board {
    /// The form under the pin whose row is `key`, while it is open.
    pub(super) fn fill_row(&self, key: &str, look: &Look, cx: &mut Context<Self>) -> Option<AnyElement> {
        let filling = self.acts.filling.as_ref().filter(|one| format!("pinned-{}", one.id) == key)?;
        let ready = self.fill_ready(cx);
        let height = look.length(token::H_CONTROL_SM);
        let ring = ring_colour(look);
        let title = filling.title.clone();
        let fields: Vec<AnyElement> = filling
            .fields
            .iter()
            .enumerate()
            .map(|(at, field)| {
                let name = choice_name(&field.input, &title);
                let label = div().flex_none().text_size(look.length(token::TEXT_2XS)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_MUTED)).child(SharedString::from(field.input.label.clone()));
                let control = match &field.value {
                    Value::Typed { state, .. } => labelled(
                        div()
                            .id(SharedString::from(format!("{key}-input-{at}")))
                            .flex_1()
                            .min_w(look.length(token::SPACE_12) * 2.)
                            .h(height)
                            .px(look.length(token::SPACE_2))
                            .flex()
                            .items_center()
                            .rounded(look.length(token::RADIUS_MD))
                            .border(look.length(token::BORDER_WIDTH))
                            .border_color(look.color(token::BORDER_STRONG))
                            .bg(look.color(token::BG_SUNKEN))
                            .child(div().flex_1().min_w_0().key_context(crate::keymap::TEXT_BOX).text_size(look.length(token::TEXT_XS)).font_family(mono(look)).child(Input::new(state).appearance(false))),
                        Role::TextInput,
                        name,
                    )
                    .into_any_element(),
                    Value::Chosen(chosen) => self.select(key, at, chosen, name, height, look, cx),
                };
                div().flex().items_center().gap(look.length(token::SPACE_2)).when(matches!(field.value, Value::Typed { .. }), |pair| pair.flex_1().min_w_0()).child(label).child(control).into_any_element()
            })
            .collect();
        let text_button = |id: SharedString, word: &'static str, primary: bool, live: bool| {
            let (ground, edge, ink) = if primary { (look.color(token::ACCENT), look.color(token::ACCENT), look.color(token::TEXT_ON_ACCENT)) } else { (gpui::transparent_black(), look.color(token::BORDER_DEFAULT), look.color(token::FG_MUTED)) };
            div()
                .id(id)
                .flex_none()
                .h(height)
                .px(look.length(token::SPACE_2))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(edge)
                .bg(ground)
                .text_size(look.length(token::TEXT_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(ink)
                .when(!live, |button| button.opacity(0.5))
                .focusable()
                .tab_stop(live)
                .focus_visible(move |style| style.border_color(ring))
                .when(primary, |button| button.child(glyph("play", look.length(token::SPACE_3), ink)))
                .child(word)
        };
        let run_name = format!("Run {title} with these values");
        let run = text_button(SharedString::from(format!("{key}-fill-run")), "Run", true, ready).tooltip(tip(if ready { run_name.clone() } else { "Fill in every field first".to_string() }));
        let run = run.when(ready, |run| run.cursor_pointer()).on_click(cx.listener(|this, _, window, cx| this.send_fill(window, cx)));
        let cancel = text_button(SharedString::from(format!("{key}-fill-cancel")), "Cancel", false, true)
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .on_click(cx.listener(|this, _, window, cx| this.cancel_fill(window, cx)));
        Some(
            labelled(
                div()
                    .id(SharedString::from(format!("{key}-fill")))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .pl(look.length(token::SPACE_6) + look.length(token::SPACE_2))
                    .pr(look.length(token::SPACE_1))
                    .py(look.length(token::SPACE_1))
                    .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" {
                            this.cancel_fill(window, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .children(fields)
                    .child(div().flex().items_center().gap(look.length(token::SPACE_1)).child(labelled(run, Role::Button, run_name)).child(labelled(cancel, Role::Button, "Cancel"))),
                Role::Form,
                format!("Values for {title}"),
            )
            .into_any_element(),
        )
    }

    /// One input's select: what it holds and a caret, opening its choices under it on a press, Enter, Space or Down.
    #[allow(clippy::too_many_arguments)]
    fn select(&self, key: &str, at: usize, chosen: &str, name: String, height: Pixels, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let ring = ring_colour(look);
        let trigger = div()
            .id(SharedString::from(format!("{key}-choice-{at}")))
            .flex_none()
            .w(look.length(token::SPACE_12) * SELECT_UNITS)
            .h(height)
            .px(look.length(token::SPACE_2))
            .flex()
            .items_center()
            .justify_between()
            .gap(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_STRONG))
            .bg(look.color(token::BG_SUNKEN))
            // The size the field beside it types in, so a value reads the same in either.
            .text_size(look.length(token::TEXT_SM))
            .font_family(mono(look))
            .cursor_pointer()
            .focusable()
            .focus_visible(move |style| style.border_color(ring))
            .hover(|style| style.border_color(look.color(token::ACCENT)))
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                cx.stop_propagation();
                window.prevent_default();
            })
            .on_click(cx.listener(move |this, _, window, cx| this.open_choices(at, false, window, cx)))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space" | "down") {
                    this.open_choices(at, true, window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(div().min_w_0().truncate().child(SharedString::from(chosen.to_string())))
            .child(glyph("chevron-down", look.length(token::SPACE_3), look.color(token::FG_MUTED)));
        labelled(trigger, Role::ComboBox, name).into_any_element()
    }

    /// The menu of a field's choices, open over the board.
    pub(super) fn choices_menu(&self) -> Option<AnyElement> {
        self.acts.filling.as_ref().and_then(|one| one.menu.as_ref()).map(|(_, menu, _)| menu.clone().into_any_element())
    }
}

/// Where the confirm says it runs, where that is not the main checkout: a branch glyph and the words.
pub(super) fn place_line(asking: &Asking, look: &Look) -> Option<AnyElement> {
    let place = format!("Runs in {}", asking.place.as_ref()?);
    Some(
        labelled(
            div()
                .id("dashboard-confirm-place")
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_MUTED))
                .child(glyph("git-branch", look.length(token::SPACE_3), look.color(token::FG_MUTED)))
                .child(SharedString::from(place.clone())),
            Role::Label,
            place,
        )
        .into_any_element(),
    )
}

/// What the pin's dry run printed with his values: a header with its exit in the status hue, then the output, scrolled
/// where it is long.
pub(super) fn dry_run_log(asking: &Asking, look: &Look) -> Option<AnyElement> {
    let dry = asking.dry_run.as_ref()?;
    // A Check's own outcome glyphs: passed, failed, and outran its budget for a run that never exited.
    let (mark, hue, said) = match dry.exit {
        Some(0) => ("shield-check", look.color(token::STATUS_COMPLETED_SUCCESS), "Exited with code 0".to_string()),
        Some(code) => ("shield-x", look.color(token::STATUS_COMPLETED_FAILED), format!("Exited with code {code}")),
        None => ("clock", look.color(token::STATUS_ESCALATED), "Ended before it exited".to_string()),
    };
    let header = div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .px(look.length(token::SPACE_2))
        .py(look.length(token::SPACE_1))
        .bg(look.color(token::BG_OVERLAY))
        .border_b(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_DEFAULT))
        .text_size(look.length(token::TEXT_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .child(labelled(div().id("dashboard-confirm-dry-exit").flex().tooltip(tip(said.clone())).child(glyph(mark, look.length(token::SPACE_3), hue)), Role::Image, said))
        .child("Dry run")
        .when(dry.cut, |header| header.child(div().text_color(look.color(token::FG_SUBTLE)).font_weight(FontWeight(look.number(token::WEIGHT_BODY))).child("The start of its output")));
    let printed = if dry.printed.trim().is_empty() { "It printed nothing.".to_string() } else { dry.printed.trim_end().to_string() };
    let name = format!("Dry run of {}", asking.name);
    Some(
        div()
            .flex()
            .flex_col()
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .overflow_hidden()
            .child(header)
            .child(labelled(
                div()
                    .id("dashboard-confirm-dry-run")
                    .max_h(look.length(token::SPACE_12) * 5.)
                    .overflow_y_scroll()
                    .p(look.length(token::SPACE_2))
                    .bg(look.color(token::BG_SUNKEN))
                    .font_family(mono(look))
                    .text_size(look.length(token::TEXT_2XS))
                    .whitespace_normal()
                    .children(printed.lines().map(|line| div().min_h(look.length(token::TEXT_2XS)).child(SharedString::from(line.to_string())))),
                Role::Log,
                name,
            ))
            .into_any_element(),
    )
}
