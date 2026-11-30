//! The tiles Limits and Tuning share: a head band in the page's hue, then each group's small head over a grid of tiles,
//! one setting to a tile (its title, what it does, and its control at the foot). A count is stepped, a size or a figure
//! typed with its unit inside, a flag switched. A value changed from what ships is drawn in the accent, with what ships
//! and a Reset beside it. A page hands this its groups and the prefix its element ids start with.

use gpui::{div, prelude::*, px, svg, AnyElement, App, Context, FocusHandle, Focusable, FontWeight, Hsla, KeyDownEvent, Role, SharedString, Window};
use gpui_component::input::Input;
use ipc::{Setting, SettingKind, SettingValue};

use super::entries::Entry;
use super::limits::{changed, current, frame_ink, stepped, unit_shown};
use super::overlay::{SettingsOverlay, Typed};
use super::view::{bone, refusal, ringed, small, switch_track, tip, NOT_LIVE};
use crate::assets::icon_path;
use crate::labels::labelled;
use crate::look::{token, Look};

/// The narrowest a tile is drawn: a page too narrow for another column of this keeps fewer, never squeezed ones.
const TILE_MIN: f32 = 240.;
/// How many tiles stand in a row at most.
const COLUMNS: usize = 3;
/// How wide a typed figure's field is drawn.
const FIELD_W: f32 = 148.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Control {
    Stepper,
    Switch,
    Field,
    /// A kind this page has no tile control for: drawn by the generic form, inside the tile.
    Generic,
}

/// One group on a page: its head, the glyph on each of its tiles, and its settings in the order they are drawn.
pub struct Tiled<'a> {
    pub name: &'static str,
    pub glyph: &'static str,
    pub rows: Vec<&'a Setting>,
}

/// A page of tiles: which element ids it starts with (`limits-tile-…`, `tuning-tile-…`), and what each group holds.
pub struct Tiles<'a> {
    pub ids: &'static str,
    /// `None` while Fleet has not answered: the page draws bones.
    pub groups: Option<Vec<Tiled<'a>>>,
}

fn control_of(one: &Setting) -> Control {
    match one.kind {
        SettingKind::Boolean => Control::Switch,
        SettingKind::Integer { .. } if super::limits::COUNTS.contains(&one.key.as_str()) || super::tuning::steps(one) => Control::Stepper,
        SettingKind::Integer { .. } | SettingKind::Seconds { .. } => Control::Field,
        _ => Control::Generic,
    }
}

/// Whether the count is drawn as a stepper, whose presses are its only controls.
pub fn is_stepped(one: &Setting) -> bool {
    control_of(one) == Control::Stepper
}

/// How many tiles stand in a row where the grid is `wide` across.
fn columns(wide: f32, gap: f32) -> usize {
    (((wide + gap) / (TILE_MIN + gap)).floor() as usize).clamp(1, COLUMNS)
}

/// What ships, as a word or a figure.
fn shipped_word(one: &Setting) -> String {
    match &one.default {
        SettingValue::Bool(true) => "on".into(),
        SettingValue::Bool(false) => "off".into(),
        SettingValue::Integer(n) => n.to_string(),
        other => super::overlay::held_text(other),
    }
}

/// The stops of a page of tiles, in the order they are drawn: Open, then each tile's controls.
pub fn stops(this: &SettingsOverlay, groups: &[Tiled], cx: &App) -> Vec<FocusHandle> {
    let mut stops = vec![this.file_stop.clone()];
    for group in groups {
        for one in &group.rows {
            let Some(held) = this.stops.get(&one.key) else { continue };
            match control_of(one) {
                Control::Stepper => {
                    stops.push(held.control.clone());
                    stops.push(held.more.clone());
                }
                Control::Switch => stops.push(held.control.clone()),
                Control::Field | Control::Generic => {
                    match this.typed.get(&one.key) {
                        Some(typed) => stops.push(typed.focus(cx)),
                        None => stops.push(held.control.clone()),
                    }
                    if this.dirty(&one.key, cx) || this.saving.as_deref() == Some(one.key.as_str()) {
                        stops.push(held.save.clone());
                    }
                }
            }
            let reset = if control_of(one) == Control::Generic { one.saved.is_some() } else { changed(one) };
            if reset {
                stops.push(held.reset.clone());
            }
        }
    }
    stops
}

fn press_keys(event: &KeyDownEvent) -> bool {
    matches!(event.keystroke.key.as_str(), "enter" | "space")
}

impl SettingsOverlay {
    /// The page: its band, then each group of tiles, or bones while Fleet has not answered.
    pub(super) fn tiles_page(&self, entry: &Entry, page: Tiles, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let ids = page.ids;
        let hue = look.color(entry.hue);
        let band = self.page_band(entry, super::rows::purpose_of(entry).into(), ids, false, true, look, window, cx);
        let edge = look.length(token::BORDER_WIDTH);
        let pad = look.length(token::SPACE_6);
        let gap = look.length(token::SPACE_3) + edge * 2.;
        let mut body: Vec<AnyElement> = Vec::new();
        let notes = self.file_note(look);
        if !notes.is_empty() {
            body.push(div().flex().flex_col().gap(look.length(token::SPACE_2)).px(pad).pt(look.length(token::SPACE_4)).children(notes).into_any_element());
        }
        let mut groups = div().flex().flex_col().gap(pad).p(pad);
        match (&self.list, page.groups) {
            (None, _) | (Some(_), None) => {
                let tile = |n: usize| {
                    labelled(
                        div()
                            .id(SharedString::from(format!("{ids}-bone-{n}")))
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(look.length(token::SPACE_3))
                            .p(look.length(token::SPACE_4))
                            .rounded(look.length(token::RADIUS_LG))
                            .border(edge)
                            .border_color(look.color(token::BORDER_DEFAULT))
                            .bg(look.color(token::BG_GLASS))
                            .child(bone(look, px(140.), look.length(token::LEADING_SM)))
                            .child(bone(look, px(200.), look.length(token::LEADING_XS)))
                            .child(bone(look, px(96.), look.length(token::H_CONTROL))),
                        Role::Image,
                        "Loading",
                    )
                    .into_any_element()
                };
                groups = groups.child(div().flex().gap(gap).children((0..COLUMNS).map(tile)));
            }
            (Some(_), Some(tiled)) => {
                if !self.live {
                    body.push(div().px(pad).pt(look.length(token::SPACE_4)).child(labelled(small(look, NOT_LIVE, look.color(token::FG_MUTED)).id("settings-not-live"), Role::Status, NOT_LIVE)).into_any_element());
                }
                let across = self.page_width(look, window, cx) - pad * 2.;
                let cols = columns(f32::from(across), f32::from(gap));
                for group in &tiled {
                    groups = groups.child(self.tile_group(ids, group, cols, hue, look, window, cx));
                }
            }
        }
        body.push(groups.into_any_element());
        let scroll = labelled(
            div().id("settings-page-scroll").size_full().overflow_y_scroll().flex().flex_col().child(band).children(body),
            Role::Region,
            entry.label,
        );
        div()
            .id("settings-page")
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded(look.length(token::RADIUS_LG))
            .border(edge)
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::SURFACE_CARD))
            .overflow_hidden()
            .child(scroll)
            .into_any_element()
    }

    /// One group: its head with the hue's bar, then its tiles in rows of `cols`, the last row left short.
    #[allow(clippy::too_many_arguments)]
    fn tile_group(&self, ids: &str, group: &Tiled, cols: usize, hue: Hsla, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let edge = look.length(token::BORDER_WIDTH);
        let gap = look.length(token::SPACE_3) + edge * 2.;
        let head = labelled(
            div()
                .id(SharedString::from(format!("{ids}-group-{}", group.name)))
                .self_start()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .child(div().flex_none().w(edge * 3.).h(look.length(token::SPACE_3) + edge).rounded(edge * 2.).bg(hue))
                .child(
                    div()
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                        .text_color(look.color(token::FG_MUTED))
                        .child(group.name),
                ),
            Role::Heading,
            group.name,
        );
        let mut grid = div().flex().flex_col().gap(gap);
        for chunk in group.rows.chunks(cols) {
            let mut line = div().flex().gap(gap);
            for one in chunk {
                line = line.child(self.tile(ids, one, group.glyph, hue, look, window, cx));
            }
            for _ in chunk.len()..cols {
                // The same padding and edge as a tile, so the empty cells take the width a tile's cell would.
                line = line.child(div().flex_1().min_w_0().px(look.length(token::SPACE_4)).border(edge));
            }
            grid = grid.child(line);
        }
        div().flex().flex_col().gap(look.length(token::SPACE_3)).child(head).child(grid).into_any_element()
    }

    /// One setting as a tile.
    fn tile(&self, ids: &str, one: &Setting, glyph: &str, hue: Hsla, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let key = one.key.clone();
        if !self.stops.contains_key(&key) {
            return div().flex_1().min_w_0().into_any_element();
        }
        let edge = look.length(token::BORDER_WIDTH);
        let saving = self.saving.as_deref() == Some(key.as_str());
        let off = !self.live || self.saving.as_ref().is_some_and(|other| other != &key) || saving;
        let lit = changed(one);
        let kind = control_of(one);
        let title: SharedString = one.title.clone().into();
        let accent = look.color(token::ACCENT);

        let top = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2) + edge * 2.)
            .child(
                div()
                    .flex_none()
                    .size(look.length(token::H_BADGE) + edge * 2.)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(look.length(token::RADIUS_MD))
                    .bg(hue.opacity(0.22))
                    .child(svg().path(icon_path(glyph)).size(look.length(token::SPACE_3)).text_color(hue)),
            )
            .child(
                div()
                    .id(SharedString::from(format!("{ids}-name-{key}")))
                    .min_w_0()
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .tooltip(tip(SharedString::from(key.clone())))
                    .child(title.clone()),
            );
        let shown = first_sentence(&one.description);
        let mut said = small(look, shown.to_string(), look.color(token::FG_MUTED)).id(SharedString::from(format!("{ids}-says-{key}")));
        if shown.len() < one.description.trim_end().len() {
            said = said.tooltip(tip(SharedString::from(one.description.clone())));
        }
        let says = div().flex_1().child(said);

        let typed_text = self.typed.get(&key).map(|typed| typed.text(cx)).unwrap_or_default();
        let dirty = self.dirty(&key, cx);
        let mut notes: Vec<AnyElement> = Vec::new();
        if one.pending_restart {
            notes.push(labelled(small(look, "Restart Fleet to apply.", look.color(token::FG_DEFAULT)).id(SharedString::from(format!("restart-{key}"))), Role::Status, "Restart Fleet to apply.").into_any_element());
        }
        if let Some(env) = &one.overridden_by_env {
            let said = format!("Overridden by ${env} where Fleet runs, so the value here is not the one in force.");
            notes.push(labelled(small(look, said.clone(), look.color(token::FG_DEFAULT)).id(SharedString::from(format!("env-{key}"))), Role::Status, said).into_any_element());
        }
        if let SettingKind::Integer { min, max, .. } | SettingKind::Seconds { min, max } = one.kind {
            let in_range = typed_text.trim().parse::<i64>().is_ok_and(|n| (min..=max).contains(&n));
            if kind == Control::Field && dirty && !in_range {
                let said = format!("Between {min} and {max}.");
                notes.push(labelled(refusal(look, said.clone()).id(SharedString::from(format!("range-{key}"))), Role::Alert, said).into_any_element());
            }
        }
        if let Some(said) = self.refused.get(&key).cloned() {
            notes.push(labelled(refusal(look, said.clone()).id(SharedString::from(format!("refused-{key}"))), Role::Alert, said).into_any_element());
        }

        let beside = lit.then(|| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .child(div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(format!("Ships {}", shipped_word(one)))))
                .child(self.limits_reset(one, off, look, window, cx))
        });

        let control: AnyElement = match kind {
            Control::Stepper => self.limits_stepper(one, lit, off, look, window, cx),
            Control::Switch => self.limits_switch(one, off, look, window, cx),
            Control::Field => self.number_field(one, lit, off, saving, px(FIELD_W), false, look, window, cx),
            Control::Generic => self.render_field(one, look, window, cx),
        };
        let foot = if kind == Control::Generic {
            control
        } else {
            div().flex().flex_wrap().items_center().justify_between().gap_x(look.length(token::SPACE_3)).gap_y(look.length(token::SPACE_1)).child(control).children(beside).into_any_element()
        };

        labelled(
            div()
                .id(SharedString::from(format!("{ids}-tile-{key}")))
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2) + edge * 2.)
                .pt(look.length(token::SPACE_3) + edge * 2.)
                .px(look.length(token::SPACE_4))
                .pb(look.length(token::SPACE_4))
                .rounded(look.length(token::RADIUS_LG))
                .border(edge)
                .border_color(if lit { look.color(token::BORDER_DEFAULT).blend(accent.opacity(0.45)) } else { look.color(token::BORDER_DEFAULT) })
                .bg(look.color(token::BG_GLASS))
                .shadow(look.shadows(token::SHADOW_CARD))
                .child(top)
                .child(says)
                .child(foot)
                .children(notes),
            Role::Group,
            one.title.clone(),
        )
        .into_any_element()
    }

    /// Reset: what settings.json holds for it goes, and what ships is in force again.
    pub(crate) fn limits_reset(&self, one: &Setting, off: bool, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let key = one.key.clone();
        let Some(stops) = self.stops.get(&key) else { return div().into_any_element() };
        let said = format!("Reset: {}", one.title);
        let button = ringed(look, super::view::ghost(look, SharedString::from(format!("reset-{key}")), "Reset", off), &stops.reset, window).track_focus(&stops.reset).when(!off, |button| {
            let press = key.clone();
            button.on_click(cx.listener(move |this, _, window, cx| this.save(press.clone(), None, window, cx))).on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if press_keys(event) {
                    this.save(key.clone(), None, window, cx);
                }
            }))
        });
        labelled(button, Role::Button, said).into_any_element()
    }

    /// A count: Fewer, the figure, More. Each press saves the figure a step off, kept inside the range.
    pub(crate) fn limits_stepper(&self, one: &Setting, lit: bool, off: bool, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let key = one.key.clone();
        let Some(stops) = self.stops.get(&key) else { return div().into_any_element() };
        let SettingKind::Integer { min, max, .. } = one.kind else { return div().into_any_element() };
        let now = if let SettingValue::Integer(n) = current(one) { *n } else { min };
        let edge = look.length(token::BORDER_WIDTH);
        let (ink, frame) = frame_ink(look, lit);
        let side = |id: &str, glyph: &'static str, said: String, by: i64, handle: &FocusHandle, spent: bool| {
            let to = stepped(now, by, min, max);
            let dead = off || spent;
            let button = ringed(
                look,
                div()
                    .id(SharedString::from(format!("{id}-{key}")))
                    .track_focus(handle)
                    .flex_none()
                    .w(look.length(token::H_CONTROL))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!dead, |button| button.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))))
                    .child(svg().path(icon_path(glyph)).size(look.length(token::SPACE_4)).text_color(if dead { look.color(token::FG_SUBTLE) } else { look.color(token::FG_MUTED) })),
                handle,
                window,
            )
            .when(!dead, |button| {
                let (press, tap) = (key.clone(), key.clone());
                button.on_click(cx.listener(move |this, _, window, cx| this.save(press.clone(), Some(SettingValue::Integer(to)), window, cx))).on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if press_keys(event) {
                        this.save(tap.clone(), Some(SettingValue::Integer(to)), window, cx);
                    }
                }))
            });
            labelled(button, Role::Button, said)
        };
        let less = side("less", "minus", format!("Fewer {}", one.title), -1, &stops.control, now <= min);
        let more = side("more", "plus", format!("More {}", one.title), 1, &stops.more, now >= max);
        let value = labelled(
            div()
                .id(SharedString::from(format!("limits-value-{key}")))
                .flex_none()
                .min_w(look.length(token::SPACE_8) + look.length(token::SPACE_2))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .border_l(edge)
                .border_r(edge)
                .border_color(look.color(token::BORDER_SUBTLE))
                .text_size(look.length(token::TEXT_BASE))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(ink)
                .child(SharedString::from(now.to_string())),
            Role::Status,
            format!("{}: {now}", one.title),
        );
        div()
            .flex_none()
            .flex()
            .items_center()
            .h(look.length(token::H_CONTROL))
            .overflow_hidden()
            .rounded(look.length(token::RADIUS_MD))
            .border(edge)
            .border_color(frame)
            .bg(look.color(token::BG_SUNKEN))
            .child(less)
            .child(value)
            .child(more)
            .into_any_element()
    }

    /// A flag's switch.
    fn limits_switch(&self, one: &Setting, off: bool, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let key = one.key.clone();
        let Some(stops) = self.stops.get(&key) else { return div().into_any_element() };
        let on = *current(one) == SettingValue::Bool(true);
        let control = ringed(
            look,
            div()
                .id(SharedString::from(format!("switch-{key}")))
                .track_focus(&stops.control)
                .flex_none()
                .rounded(look.length(token::RADIUS_MD))
                .when(!off, |row| row.cursor_pointer())
                .child(switch_track(look, on, off))
                .when(!off, |row| {
                    let press = key.clone();
                    row.on_click(cx.listener(move |this, _, window, cx| this.save(press.clone(), Some(SettingValue::Bool(!on)), window, cx))).on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                        if press_keys(event) {
                            this.save(key.clone(), Some(SettingValue::Bool(!on)), window, cx);
                        }
                    }))
                }),
            &stops.control,
            window,
        );
        labelled(control, Role::Switch, one.title.clone()).into_any_element()
    }

    /// A figure typed, with its unit inside at the right and Save inside once it differs from what is in force. The
    /// unit is written in words where `words` says so, as the rows of the other pages write it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn number_field(&self, one: &Setting, lit: bool, off: bool, saving: bool, wide: gpui::Pixels, words: bool, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let key = one.key.clone();
        let Some(Typed::Line(state)) = self.typed.get(&key) else { return div().into_any_element() };
        let unit = match &one.kind {
            SettingKind::Seconds { .. } => Some(if words { "seconds" } else { "s" }),
            SettingKind::Integer { unit, .. } => unit.as_deref().map(|unit| if words { super::rows::unit_in_words(unit) } else { unit_shown(unit) }).filter(|unit| !unit.is_empty()),
            _ => None,
        };
        let focus = state.read(cx).focus_handle(cx);
        let edge = look.length(token::BORDER_WIDTH);
        let (ink, frame) = frame_ink(look, lit);
        let save = (self.dirty(&key, cx) || saving).then(|| self.save_button(one, look, window, cx));
        let suffix = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .children(unit.map(|unit| div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(unit.to_string()))))
            .children(save);
        let frame = div()
            .id(SharedString::from(format!("line-{key}")))
            .key_context(crate::keymap::TEXT_BOX)
            .flex_none()
            .w(wide)
            .h(look.length(token::H_CONTROL))
            .flex()
            .items_center()
            .rounded(look.length(token::RADIUS_MD))
            .border(edge)
            .border_color(frame)
            .bg(look.color(token::BG_SUNKEN))
            .text_size(look.length(token::TEXT_BASE))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .text_color(ink)
            .child(Input::new(state).appearance(false).bordered(false).disabled(off).text_color(ink).suffix(suffix));
        labelled(ringed(look, frame, &focus, window), Role::TextInput, one.title.clone()).into_any_element()
    }
}

/// A tile shows the registry's first sentence, as the mock did; the whole
/// description is the tooltip.
fn first_sentence(text: &str) -> &str {
    let text = text.trim_end();
    match text.find(". ") {
        Some(at) => &text[..=at],
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_pages_keep_fewer_columns() {
        assert_eq!(columns(974., 14.), 3);
        assert_eq!(columns(600., 14.), 2);
        assert_eq!(columns(300., 14.), 1);
        assert_eq!(columns(100., 14.), 1);
    }

    #[test]
    fn a_tile_shows_the_first_sentence_of_the_description() {
        assert_eq!(first_sentence("Disk to start reclaiming at. Fleet frees the oldest builds first."), "Disk to start reclaiming at.");
        assert_eq!(first_sentence("Drones at once."), "Drones at once.");
        assert_eq!(first_sentence("No full stop"), "No full stop");
    }
}
