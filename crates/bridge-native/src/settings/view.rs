//! Settings drawn: the overlay's frame, the sidebar, and each entry's page. A schema setting is drawn by its
//! kind, as Classic's `SettingField` draws it (`classic-final:packages/components/src/compositions/SettingField/`).

use std::collections::BTreeMap;

use gpui::{
    anchored, canvas, deferred, div, prelude::*, px, svg, AnyElement, App, Bounds, Context, FocusHandle, FontWeight, Hsla, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Role, SharedString, Stateful, Div, Toggled, Window,
};
use gpui_component::input::{Input, Textarea};
use ipc::{Setting, SettingKind, SettingValue};

use super::entries::{self, Body, Entry, Side};
use super::overlay::{held_text, Picking, SettingsOverlay, Typed};
use super::rows::{self, changed_chip, default_words, reset_press, restart_chip, says, segment, segment_track, split_row, rows_card, Pick, Row, Spread, FIELD_W, SEGMENTS_MAX, SELECT_W};
use crate::assets::icon_path;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look};

/// Whether each repository's Jobs start without the connectors on his account, by Manifest id, `true` for off.
pub const CONNECTORS_OFF: &str = "tokens.connectorsOff";
/// The folders every Job may reach, and may not, past its slots (`REACH_FOLDERS_KEY`).
pub const REACH_FOLDERS: &str = "features.reachFolders";
/// A range this narrow is a meter, dragged or typed; a wider one, such as a port, is only typed.
const DRAGGED_SPAN: i64 = 1000;
/// Why nothing can be sent.
pub(super) const NOT_LIVE: &str = "Fleet is not connected, so nothing can be changed.";

/// How wide a page's cards stand at most: the content column of the approved sketch ("Native Settings: a calmer page",
/// a 1000 wide overlay less its nav), so a wide window leaves room at the right instead of spreading each row.
const PAGE_MAX: f32 = 720.;

/// The narrowest a column of cards is when a page of two or more cards goes two columns wide. The page needs two of
/// them and the gap between; under that it is one column, capped at `PAGE_MAX`.
const COLUMN_MIN: f32 = 420.;

/// How wide a meter and a choice are drawn, so the figure typed, or the word picked, stays by its title.
const CONTROL_W: f32 = 320.;

/// Whether a setting is drawn as a meter. Limits and Tuning draw their own figures, so they are left out.
pub fn slides(one: &Setting) -> bool {
    if super::limits::holds(one) || super::placed::tuning_holds(one) {
        return false;
    }
    match one.kind {
        SettingKind::Integer { min, max, .. } | SettingKind::Seconds { min, max } => max - min <= DRAGGED_SPAN,
        _ => false,
    }
}

/// `15 minutes`, `1 hour`, `90 seconds`: whole units only, anything else in seconds (`inWords`).
pub fn in_words(seconds: i64) -> String {
    let plural = |n: i64, unit: &str| format!("{n} {unit}{}", if n == 1 { "" } else { "s" });
    if seconds >= 3600 && seconds % 3600 == 0 {
        plural(seconds / 3600, "hour")
    } else if seconds >= 60 && seconds % 60 == 0 {
        plural(seconds / 60, "minute")
    } else {
        plural(seconds, "second")
    }
}

/// The folders a Job always reaches and never reaches, as settings.json holds them (`reachFoldersOf`).
pub fn reach_folders(value: Option<&SettingValue>) -> (Vec<String>, Vec<String>) {
    let list = |name: &str| match value {
        Some(SettingValue::Map(map)) => match map.get(name) {
            Some(SettingValue::List(items)) => items.iter().filter_map(|item| if let SettingValue::Text(text) = item { Some(text.clone()) } else { None }).collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    (list("allow"), list("block"))
}

/// Each repository's connectors switch as set, by Manifest id. A value that is not a map of true and false reads
/// as nothing set, so each repository follows its armada.yml.
pub fn connectors_set(value: Option<&SettingValue>) -> BTreeMap<String, bool> {
    match value {
        Some(SettingValue::Map(map)) => map.iter().filter_map(|(id, off)| if let SettingValue::Bool(off) = off { Some((id.clone(), *off)) } else { None }).collect(),
        _ => BTreeMap::new(),
    }
}

/// The stops a pane's own controls add after the schema's.
pub fn pane_stops(this: &SettingsOverlay, shown: &Entry, _cx: &App) -> Vec<FocusHandle> {
    let prefix = match shown.body {
        Body::Features => "reach:",
        Body::Repository => "connectors:",
        _ => return Vec::new(),
    };
    this.panes.iter().filter(|(key, _)| key.starts_with(prefix)).map(|(_, handle)| handle.clone()).collect()
}

/// A registry word as a sentence starts: `carry on automatically` is `Carry on automatically`.
fn sentence(word: &str) -> String {
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

pub fn tip(said: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView {
    let said: SharedString = said.into();
    move |window, cx| gpui_component::tooltip::Tooltip::new(said.clone()).build(window, cx)
}

pub fn mono(look: &Look) -> SharedString {
    look.font_stack(token::FONT_MONO).into_iter().next().unwrap_or_default()
}

/// The focus colour, from the theme's focus edge, as every native ring takes it.
pub fn ring_colour(look: &Look) -> Hsla {
    look.edge(token::FOCUS_RING).map_or(look.color(token::ACCENT), |(_, colour)| colour)
}

/// The ring a focused control draws, in the focus colour.
pub fn ringed(look: &Look, element: Stateful<Div>, focus: &FocusHandle, window: &Window) -> Stateful<Div> {
    if focus.is_focused(window) {
        element.border(look.length(token::FOCUS_RING_WIDTH)).border_color(ring_colour(look))
    } else {
        element
    }
}

/// A quiet button: its words, and a hover fill (`Button variant="ghost" size="sm"`).
pub fn ghost(look: &Look, id: impl Into<gpui::ElementId>, said: &str, off: bool) -> Stateful<Div> {
    ghost_with(look, id, None, said, off)
}

/// A quiet button with a registry glyph before its words (`<Plus size={16} />` in a ghost `Button`).
pub fn ghost_with(look: &Look, id: impl Into<gpui::ElementId>, glyph: Option<&str>, said: &str, off: bool) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex_none()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .h(look.length(token::H_CONTROL_SM))
        .px(look.length(token::SPACE_2))
        .rounded(look.length(token::RADIUS_MD))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(gpui::transparent_black())
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
        .text_color(if off { look.color(token::FG_SUBTLE) } else { look.color(token::FG_DEFAULT) })
        .when(!off, |button| button.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER))))
        .children(glyph.map(|glyph| svg().flex_none().path(icon_path(glyph)).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_DEFAULT))))
        .child(SharedString::from(said.to_string()))
}

/// A switch as Electron's `Switch` at `data-size="sm"`: a recessed track one badge tall with the knob, and ON or OFF
/// in the half it leaves. Smaller than Classic's Settings switch, which is the default size: the owner's word
/// (12 Nov), so each row has air above and below its switch.
pub fn switch_track(look: &Look, on: bool, off: bool) -> Div {
    switch_said(look, on, off, ("ON", "OFF"))
}

/// A switch whose half says its own words (`Switch`'s `words`), such as 24H and 12H.
pub fn switch_said(look: &Look, on: bool, off: bool, (on_word, off_word): (&'static str, &'static str)) -> Div {
    let edge = look.length(token::BORDER_WIDTH);
    let tall = look.length(token::H_BADGE);
    let pad = edge * 2.;
    let knob = tall - pad * 2.;
    let air = look.length(token::SPACE_1);
    let lit = on && !off;
    let word = div()
        .flex_none()
        .w(look.length(token::SPACE_4) + look.length(token::SPACE_2))
        .flex()
        .justify_center()
        .text_size(look.length(token::TEXT_2XS))
        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
        .text_color(if lit { look.color(token::FG_INVERSE) } else { look.color(token::FG_MUTED) })
        .child(if on { on_word } else { off_word });
    let disc = div()
        .flex_none()
        .size(knob)
        .rounded_full()
        .border(edge * 2.)
        .border_color(if lit { look.color(token::ACCENT).opacity(0.6) } else { look.color(token::BORDER_STRONG) })
        .bg(if on { look.color(token::FG_DEFAULT) } else { look.color(token::FG_MUTED) });
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(air)
        .h(tall)
        .pl(pad - edge)
        .pr(pad - edge)
        .border(edge)
        .border_color(if off { look.color(token::BORDER_SUBTLE) } else if lit { look.color(token::ACCENT) } else { look.color(token::BORDER_STRONG) })
        .rounded(tall / 2.)
        .bg(if lit { look.color(token::ACCENT) } else { look.color(token::BG_SUNKEN) })
        .map(|track| if on { track.pl(air).child(word).child(disc) } else { track.pr(air).child(disc).child(word) })
}

/// A card, as Classic's `Card` with a header: the title, what sits at the header's right, then the body.
pub fn card(look: &Look, id: impl Into<gpui::ElementId>, title: &str, right: Option<AnyElement>, body: Vec<AnyElement>) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex_none()
        .flex()
        .flex_col()
        .rounded(look.length(token::RADIUS_LG))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE))
        .bg(look.color(token::SURFACE_CARD))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(look.length(token::SPACE_3))
                .px(look.length(token::PAD_CARD))
                .pt(look.length(token::PAD_CARD))
                .pb(look.length(token::SPACE_4))
                .child(
                    div()
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_XS))
                        .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                        .text_color(look.color(token::FG_DEFAULT))
                        .child(SharedString::from(title.to_string())),
                )
                .children(right),
        )
        .child(div().flex().flex_col().gap(look.length(token::SPACE_6)).px(look.length(token::PAD_CARD)).pb(look.length(token::PAD_CARD)).children(body))
}

/// A grey bar where words will be, while Fleet has not answered.
pub fn bone(look: &Look, wide: Pixels, tall: Pixels) -> Div {
    div().flex_none().w(wide).h(tall).rounded(look.length(token::RADIUS_SM)).bg(look.color(token::BG_HOVER))
}

pub fn small(look: &Look, said: impl Into<SharedString>, ink: Hsla) -> Div {
    div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).text_color(ink).child(said.into())
}

/// What Fleet refused with, in its own words, red. A span it puts in backticks (a preference's name, a word it would
/// not take) is drawn as inline code, as the thread draws it. Each word is its own piece, so the line wraps between
/// words.
pub fn refusal(look: &Look, said: impl Into<SharedString>) -> Div {
    let said: SharedString = said.into();
    let ink = look.color(token::STATUS_COMPLETED_FAILED);
    let words = said.split('`').enumerate().flat_map(|(n, part)| part.split_whitespace().map(move |word| (n % 2 == 1, word.to_string()))).map(|(code, word)| {
        let piece = div().child(word);
        if code {
            piece.px(look.length(token::SPACE_1)).rounded(look.length(token::RADIUS_SM)).bg(look.color(token::BG_SUNKEN)).font_family(mono(look))
        } else {
            piece
        }
    });
    div()
        .flex()
        .flex_wrap()
        .items_baseline()
        .gap_x(look.length(token::SPACE_1))
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .text_color(ink)
        .children(words)
}

/// A part of the sidebar: the pages the project picked sets, This Mac's own, and This Mac's Mods and Bridge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Project,
    Mac,
    Under(&'static str),
}

/// The sidebar's parts in order, each with its entries; a part a search emptied is left out.
pub fn side_parts<'a>(visible: &[&'a Entry]) -> Vec<(Part, Vec<&'a Entry>)> {
    let mut parts = vec![(Part::Project, visible.iter().copied().filter(|one| entries::side(one) == Side::Project).collect::<Vec<_>>())];
    for (under, groups) in entries::MAC_PARTS {
        let part = under.map_or(Part::Mac, Part::Under);
        parts.push((part, visible.iter().copied().filter(|one| entries::side(one) == Side::Mac && groups.contains(&one.group)).collect()));
    }
    parts.into_iter().filter(|(_, rows)| !rows.is_empty()).collect()
}

/// Where a labelled element was drawn last frame, for a list opened under it.
pub fn bounds_of(window: &Window, cx: &App, role: Role, name: &str) -> Option<Bounds<Pixels>> {
    cx.try_global::<crate::labels::LabelBook>().and_then(|book| book.find(window.window_handle().window_id(), role, name)).map(|drawn| drawn.bounds)
}

impl SettingsOverlay {
    // ---- the sidebar --------------------------------------------------------------------------

    fn render_side(&self, visible: &[&'static Entry], shown: Option<&'static Entry>, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let side_keys = self.side.is_focused(window);
        let mut groups: Vec<AnyElement> = Vec::new();
        for (part, rows) in side_parts(visible) {
            let label = match (part, &self.scope.project) {
                (Part::Project, Some((_, name))) => format!("For {name}"),
                (Part::Project, None) => "For every project".to_string(),
                (Part::Mac, _) => "This Mac".to_string(),
                (Part::Under(under), _) => under.to_string(),
            };
            // The new look's band (`depth.css`, `.armada-system-side__head`), which Classic always runs: the foreground at
            // 8% under its words. The words are muted, so only the entries read as pickable. Mods and Bridge are
            // parts of This Mac, named in quiet words under it.
            let caption = match part {
                Part::Under(_) => div()
                    .flex()
                    .items_center()
                    .min_h(look.length(token::H_CONTROL_SM))
                    .pl(look.length(token::SPACE_3))
                    .text_size(look.length(token::TEXT_2XS))
                    .line_height(look.length(token::LEADING_2XS))
                    .text_color(look.color(token::FG_SUBTLE))
                    .child(SharedString::from(label.clone())),
                _ => div()
                    .flex()
                    .items_center()
                    .min_h(look.length(token::H_CONTROL_SM))
                    .pl(look.length(token::SPACE_3))
                    .pr(look.length(token::SPACE_1))
                    .rounded(look.length(token::RADIUS_MD))
                    .bg(look.color(token::FG_DEFAULT).opacity(0.08))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(look.color(token::FG_MUTED))
                    .child(SharedString::from(label.clone())),
            };
            let mut list = div().flex().flex_col().gap(look.length(token::SPACE_1)).child(caption);
            for one in rows {
                let on = shown.is_some_and(|shown| shown.id == one.id);
                let id = one.id;
                let hue = look.color(one.hue);
                // A tile in the entry's hue at 22% behind its glyph, as the sketch's `.c1`–`.c6`.
                let tile = div()
                    .flex_none()
                    .size(look.length(token::H_CONTROL_SM))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(look.length(token::RADIUS_MD))
                    .bg(hue.opacity(0.22))
                    .child(svg().path(icon_path(one.icon)).size(look.length(token::SPACE_3) + look.length(token::BORDER_WIDTH)).text_color(hue));
                let row = div()
                    .id(SharedString::from(format!("settings-entry-{id}")))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2) + look.length(token::BORDER_WIDTH) * 2.)
                    .min_h(look.length(token::H_CONTROL_LG))
                    .px(look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_MD))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .cursor_pointer()
                    .map(|row| {
                        if on {
                            row.bg(look.color(token::SURFACE_ROW_SELECTED)).text_color(look.color(token::FG_DEFAULT)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                        } else {
                            row.text_color(look.color(token::FG_MUTED)).hover(|style| style.bg(look.color(token::SURFACE_ROW_HOVER)))
                        }
                    })
                    .when(on && side_keys, |row| row.border(look.length(token::FOCUS_RING_WIDTH)).border_color(ring_colour(look)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.pick(id, cx);
                        window.focus(&this.side, cx);
                    }))
                    .child(tile)
                    .child(one.label);
                list = list.child(labelled(row, Role::Button, one.label));
            }
            groups.push(labelled(list.id(SharedString::from(format!("settings-group-{label}"))), Role::Group, label).into_any_element());
        }
        let search = labelled(
            div()
                .id("settings-search")
                .flex_none()
                .mx(look.length(token::SPACE_2))
                .key_context(crate::keymap::TEXT_BOX)
                .text_size(look.length(token::TEXT_SM))
                .child(Input::new(&self.query)),
            Role::SearchInput,
            "Search Settings",
        );
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::PAD_CARD))
            .pt(look.length(token::PAD_CARD))
            .child(labelled(
                div()
                    .id("settings-title")
                    .text_size(look.length(token::TEXT_XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(look.color(token::FG_DEFAULT))
                    .child("Settings"),
                Role::Heading,
                "Settings",
            ));
        labelled(
            div()
                .id("settings-side")
                .track_focus(&self.side)
                .flex_none()
                .w(look.length(token::W_SETTINGS_INDEX))
                .h_full()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::SURFACE_CARD))
                .child(head)
                .child(super::project::picker(self, look, window, cx))
                .child(search)
                .child(
                    div()
                        .id("settings-side-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(&self.side_scroll)
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_3))
                        .px(look.length(token::SPACE_1))
                        .pb(look.length(token::SPACE_3))
                        .children(groups),
                ),
            Role::Navigation,
            "Settings",
        )
        .into_any_element()
    }

    // ---- a schema setting ---------------------------------------------------------------------

    /// One setting as a split row. Where a card of its own is wanted, `render_field` stands it in one.
    pub(super) fn render_field(&self, one: &Setting, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let spread = self.spread(look, window, cx);
        self.field_row(one, spread, true, look, window, cx)
    }

    /// A choice of up to three options as segments, one stop for the keys: ← and → move the pick and save it, and
    /// Enter, Space and ↓ open the list as they do on a dropdown.
    fn render_segments(&self, one: &Setting, options: &[String], off: bool, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let Some(stops) = self.stops.get(&one.key) else { return div().into_any_element() };
        let key = one.key.clone();
        let now = held_text(super::limits::current(one));
        let mut track = segment_track(look, SharedString::from(format!("choice-{key}"))).track_focus(&stops.control);
        for (n, word) in options.iter().enumerate() {
            let on = *word == now;
            let (press_key, press_word) = (key.clone(), word.clone());
            let said = sentence(word);
            let segment = segment(look, SharedString::from(format!("choice-{key}-{n}")), said.clone().into(), if on { Pick::Set } else { Pick::No }, off)
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .when(!off, |segment| {
                    segment.on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(stops) = this.stops.get(&press_key) {
                            window.focus(&stops.control, cx);
                        }
                        this.save(press_key.clone(), Some(SettingValue::Text(press_word.clone())), window, cx);
                    }))
                });
            track = track.child(labelled(segment, Role::RadioButton, said));
        }
        let track = ringed(look, track, &stops.control, window).when(!off, |track| {
            let (name, options, now, key) = (one.title.clone(), options.to_vec(), now.clone(), key.clone());
            track.on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space" | "down") {
                    let at = bounds_of(window, cx, Role::RadioGroup, &name).map(|bounds| bounds.bottom_left()).unwrap_or_default();
                    let options = options.iter().map(|word| (SharedString::from(word.clone()), *word == now)).collect();
                    this.open_choice(Picking::Setting(key.clone()), name.clone().into(), options, at, true, window, cx);
                    cx.stop_propagation();
                }
            }))
        });
        labelled(track, Role::RadioGroup, one.title.clone()).into_any_element()
    }

    pub(super) fn field_row(&self, one: &Setting, spread: Spread, first: bool, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let key = one.key.clone();
        let Some(stops) = self.stops.get(&key) else { return div().into_any_element() };
        let saving = self.saving.as_deref() == Some(key.as_str());
        let off = !self.live || self.saving.as_ref().is_some_and(|other| other != &key) || saving;
        let changed = super::limits::changed(one);
        let refused = self.refused.get(&key).cloned();
        let title: SharedString = one.title.clone().into();
        let reset_said = format!("Reset to {}", default_words(one));
        let reset = changed.then(|| {
            let reset_key = key.clone();
            let press = ringed(look, reset_press(look, SharedString::from(format!("reset-{key}")), &reset_said, off), &stops.reset, window)
                .track_focus(&stops.reset)
                .when(!off, |button| {
                    button
                        .on_click(cx.listener(move |this, _, window, cx| this.save(reset_key.clone(), None, window, cx)))
                        .on_key_down(cx.listener({
                            let key = key.clone();
                            move |this, event: &KeyDownEvent, window, cx| {
                                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                    this.save(key.clone(), None, window, cx);
                                }
                            }
                        }))
                });
            labelled(press, Role::Button, format!("{reset_said}: {}", one.title)).into_any_element()
        });
        let mut chips: Vec<AnyElement> = Vec::new();
        if changed {
            chips.push(changed_chip(look, &key));
        }
        if one.pending_restart {
            chips.push(restart_chip(look, &key));
        }
        let mut words: Vec<AnyElement> = Vec::new();
        if !one.description.is_empty() {
            words.push(says(look, one.description.clone()).into_any_element());
        }
        if let Some(env) = &one.overridden_by_env {
            let said = format!("Overridden by ${env} where Fleet runs, so the value here is not the one in force.");
            words.push(labelled(small(look, said.clone(), look.color(token::FG_DEFAULT)).id(SharedString::from(format!("env-{key}"))), Role::Status, said).into_any_element());
        }
        let refused_line = refused.map(|said| labelled(refusal(look, said.clone()).id(SharedString::from(format!("refused-{}", one.key))), Role::Alert, said).into_any_element());
        let line = |look: &Look| div().flex().flex_wrap().items_center().gap_x(look.length(token::SPACE_3)).gap_y(look.length(token::SPACE_2));
        let tip_said: SharedString = one.key.clone().into();

        if let SettingKind::Boolean = one.kind {
            let on = *super::limits::current(one) == SettingValue::Bool(true);
            let flip_key = key.clone();
            let control = ringed(
                look,
                div()
                    .id(SharedString::from(format!("switch-{key}")))
                    .flex_none()
                    .rounded(look.length(token::RADIUS_MD))
                    .track_focus(&stops.control)
                    .when(!off, |row| row.cursor_pointer())
                    .child(switch_track(look, on, off))
                    .when(!off, |row| {
                        row.on_click(cx.listener(move |this, _, window, cx| this.save(flip_key.clone(), Some(SettingValue::Bool(!on)), window, cx))).on_key_down(cx.listener({
                            let key = key.clone();
                            move |this, event: &KeyDownEvent, window, cx| {
                                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                    this.save(key.clone(), Some(SettingValue::Bool(!on)), window, cx);
                                }
                            }
                        }))
                    }),
                &stops.control,
                window,
            );
            let control = div().flex().flex_col().gap(look.length(token::SPACE_2)).child(line(look).child(labelled(control, Role::Switch, one.title.clone())).children(reset)).children(refused_line);
            return split_row(look, spread, Row { id: SharedString::from(format!("row-{key}")), title, tip: Some(tip_said), chips, says: words, changed, glyph: None, control: control.into_any_element() }, first).into_any_element();
        }

        let typed_field: AnyElement = match (&one.kind, self.typed.get(&key)) {
            (SettingKind::Choice { options }, _) if options.len() <= SEGMENTS_MAX => self.render_segments(one, options, off, look, window, cx),
            (SettingKind::Choice { options }, _) => {
                let key = key.clone();
                let now = held_text(super::limits::current(one));
                let name = one.title.clone();
                let options = options.clone();
                let trigger = ringed(
                    look,
                    div()
                        .id(SharedString::from(format!("choice-{key}")))
                        .track_focus(&stops.control)
                        .flex_none()
                        .w(px(SELECT_W))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(look.length(token::SPACE_2))
                        .h(look.length(token::H_CONTROL))
                        .px(look.length(token::SPACE_3))
                        .rounded(look.length(token::RADIUS_MD))
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(token::BORDER_DEFAULT))
                        .bg(look.color(token::BG_SUNKEN))
                        .text_size(look.length(token::TEXT_SM))
                        .text_color(if off { look.color(token::FG_SUBTLE) } else { look.color(token::FG_DEFAULT) })
                        .when(!off, |trigger| trigger.cursor_pointer())
                        .child(SharedString::from(now.clone()))
                        .child(svg().path(icon_path("chevron-down")).flex_none().size(look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED))),
                    &stops.control,
                    window,
                )
                .when(!off, |trigger| {
                    let (press_key, press_name, press_options, press_now) = (key.clone(), name.clone(), options.clone(), now.clone());
                    trigger
                        .on_click(cx.listener(move |this, _, window, cx| {
                            let at = bounds_of(window, cx, Role::ComboBox, &press_name).map(|bounds| bounds.bottom_left()).unwrap_or_default();
                            let options = press_options.iter().map(|word| (SharedString::from(word.clone()), *word == press_now)).collect();
                            this.open_choice(Picking::Setting(press_key.clone()), press_name.clone().into(), options, at, false, window, cx);
                        }))
                        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                            if matches!(event.keystroke.key.as_str(), "enter" | "space" | "down") {
                                let at = bounds_of(window, cx, Role::ComboBox, &name).map(|bounds| bounds.bottom_left()).unwrap_or_default();
                                let options = options.iter().map(|word| (SharedString::from(word.clone()), *word == now)).collect();
                                this.open_choice(Picking::Setting(key.clone()), name.clone().into(), options, at, true, window, cx);
                                cx.stop_propagation();
                            }
                        }))
                });
                labelled(trigger, Role::ComboBox, one.title.clone()).into_any_element()
            }
            (_, Some(typed @ Typed::Lines(state))) => {
                let focus = typed.focus(cx);
                let frame = div()
                    .id(SharedString::from(format!("lines-{key}")))
                    .key_context(crate::keymap::TEXT_BOX)
                    .w_full()
                    .px(look.length(token::SPACE_2))
                    .py(look.length(token::SPACE_1))
                    .rounded(look.length(token::RADIUS_LG))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_DEFAULT))
                    .bg(look.color(token::BG_SUNKEN))
                    .text_size(look.length(token::TEXT_SM))
                    .child(Textarea::new(state).appearance(false).bordered(false).disabled(off));
                labelled(ringed(look, frame, &focus, window), Role::TextInput, one.title.clone()).into_any_element()
            }
            // A figure that slides is one meter, drawn with what is typed below.
            (_, Some(Typed::Line(_))) if slides(one) => div().into_any_element(),
            (_, Some(Typed::Line(state))) if matches!(one.kind, SettingKind::Integer { .. } | SettingKind::Seconds { .. }) => {
                let _ = state;
                self.number_field(one, changed, off, saving, px(FIELD_W), true, look, window, cx)
            }
            (_, Some(typed @ Typed::Line(state))) => {
                let focus = typed.focus(cx);
                let field = div()
                    .id(SharedString::from(format!("line-{key}")))
                    .key_context(crate::keymap::TEXT_BOX)
                    .w_full()
                    .flex()
                    .items_center()
                    .h(look.length(token::H_CONTROL))
                    .px(look.length(token::SPACE_1))
                    .rounded(look.length(token::RADIUS_MD))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_DEFAULT))
                    .bg(look.color(token::BG_SUNKEN))
                    .text_size(look.length(token::TEXT_SM))
                    .child(Input::new(state).appearance(false).bordered(false).disabled(off).when(self.dirty(&key, cx) || saving, |input| input.suffix(self.save_button(one, look, window, cx))));
                labelled(ringed(look, field, &focus, window), Role::TextInput, one.title.clone()).into_any_element()
            }
            _ => div().into_any_element(),
        };
        let typed_text = self.typed.get(&key).map(|typed| typed.text(cx)).unwrap_or_default();
        let in_range = match one.kind {
            SettingKind::Integer { min, max, .. } | SettingKind::Seconds { min, max } => typed_text.trim().parse::<i64>().is_ok_and(|n| (min..=max).contains(&n)),
            _ => true,
        };
        let dirty = self.dirty(&key, cx);
        let range_said = match one.kind {
            SettingKind::Integer { min, max, .. } | SettingKind::Seconds { min, max } if dirty && !in_range => Some(format!("Between {min} and {max}.")),
            _ => None,
        };
        let seconds_said = match one.kind {
            SettingKind::Seconds { .. } if in_range => typed_text.trim().parse::<i64>().ok().map(in_words).filter(|said| !said.ends_with(" seconds") && !said.ends_with(" second")),
            _ => None,
        };
        let figure = matches!(one.kind, SettingKind::Integer { .. } | SettingKind::Seconds { .. });
        let control: AnyElement = if figure {
            let save = (dirty || saving).then(|| self.save_button(one, look, window, cx));
            if slides(one) {
                let range_open = dirty && !in_range;
                line(look)
                    .child(self.render_meter(one, &typed_text, in_range, range_open, changed, off, look, window, cx))
                    .children(save)
                    .children(seconds_said.map(|said| small(look, said, look.color(token::FG_MUTED))))
                    .children(reset)
                    .into_any_element()
            } else {
                line(look).child(typed_field).children(seconds_said.map(|said| small(look, said, look.color(token::FG_MUTED)))).children(reset).into_any_element()
            }
        } else if matches!(one.kind, SettingKind::Prompt | SettingKind::TextList) {
            let below = dirty || saving || reset.is_some();
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .child(typed_field)
                .when(below, |col| col.child(div().flex().items_center().justify_between().gap(look.length(token::SPACE_3)).child(div().children(reset)).child(div().when(dirty || saving, |save| save.child(self.save_button(one, look, window, cx))))))
                .into_any_element()
        } else if matches!(one.kind, SettingKind::Text) {
            div().flex().flex_col().gap(look.length(token::SPACE_2)).child(typed_field).children(reset.map(|reset| div().child(reset))).into_any_element()
        } else {
            line(look).child(typed_field).children(reset).into_any_element()
        };
        let control = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .child(control)
            .children(range_said.map(|said| labelled(refusal(look, said.clone()).id(SharedString::from(format!("range-{key}"))), Role::Alert, said)))
            .children(refused_line);
        split_row(look, spread, Row { id: SharedString::from(format!("row-{key}")), title, tip: Some(tip_said), chips, says: words, changed, glyph: None, control: control.into_any_element() }, first).into_any_element()
    }

    pub(super) fn save_button(&self, one: &Setting, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let key = one.key.clone();
        let Some(stops) = self.stops.get(&key) else { return div().into_any_element() };
        let saving = self.saving.as_deref() == Some(key.as_str());
        let text = self.typed.get(&key).map(|typed| typed.text(cx)).unwrap_or_default();
        let takes = super::overlay::typed_value(&one.kind, &text).is_some();
        let off = !self.live || self.saving.is_some() || !takes;
        let said = if saving { "Saving…" } else { "Save" };
        let button = ringed(look, ghost(look, SharedString::from(format!("save-{key}")), said, off), &stops.save, window).track_focus(&stops.save).when(!off, |button| {
            let press = key.clone();
            button.on_click(cx.listener(move |this, _, window, cx| this.save_typed(&press, window, cx))).on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    this.save_typed(&key, window, cx);
                }
            }))
        });
        labelled(button, Role::Button, format!("Save {}", one.title)).into_any_element()
    }

    /// A figure that slides, as one meter: a fill from the left to the value's share, the figure in it with its
    /// unit, and "of" the most at the right. Dragging across sets the value by its share; a click, or Tab, types it,
    /// and ← and → step it. It moves what is typed; Save sends it.
    fn render_meter(&self, one: &Setting, typed: &str, in_range: bool, range_open: bool, lit: bool, off: bool, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let (SettingKind::Integer { min, max, .. } | SettingKind::Seconds { min, max }) = one.kind else { return div().into_any_element() };
        let Some(stops) = self.stops.get(&one.key) else { return div().into_any_element() };
        let Some(field @ Typed::Line(state)) = self.typed.get(&one.key) else { return div().into_any_element() };
        let key = one.key.clone();
        let entry = field.focus(cx);
        let typing = !off && entry.is_focused(window);
        let focused = stops.slider.is_focused(window) || entry.is_focused(window);
        let held = if let SettingValue::Integer(n) = *super::limits::current(one) { n } else { min };
        let at = if in_range { typed.trim().parse::<i64>().unwrap_or(held) } else { held };
        let share = if max > min { ((at - min) as f32 / (max - min) as f32).clamp(0., 1.) } else { 0. };
        let unit = match &one.kind {
            SettingKind::Seconds { .. } => Some("s"),
            SettingKind::Integer { unit, .. } => unit.as_deref().map(super::limits::unit_shown).filter(|unit| !unit.is_empty()),
            _ => None,
        };
        let (ink, _) = super::limits::frame_ink(look, lit);
        let (wash, edge) = if off { (look.color(token::FG_SUBTLE).opacity(0.25), look.color(token::FG_SUBTLE)) } else { (look.color(token::ACCENT_FAINT), look.color(token::ACCENT)) };
        let group = SharedString::from(format!("meter-group-{key}"));
        let tracks = self.tracks.clone();
        let slide_to = move |bounds: Option<Bounds<Pixels>>, x: Pixels| -> Option<i64> {
            let bounds = bounds?;
            let share = ((x - bounds.origin.x) / bounds.size.width).clamp(0., 1.);
            Some(min + ((max - min) as f32 * share).round() as i64)
        };
        let figure = if typing {
            let width = look.length(token::SPACE_3) * typed.trim().len().max(1) as f32 + look.length(token::SPACE_4);
            labelled(
                div()
                    .id(SharedString::from(format!("line-{key}")))
                    .key_context(crate::keymap::TEXT_BOX)
                    .flex_none()
                    .w(width)
                    .text_size(look.length(token::TEXT_BASE))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .text_color(ink)
                    .child(Input::new(state).appearance(false).bordered(false).text_color(ink)),
                Role::TextInput,
                one.title.clone(),
            )
            .into_any_element()
        } else {
            div()
                .flex_none()
                .text_size(look.length(token::TEXT_BASE))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(if off { look.color(token::FG_SUBTLE) } else { ink })
                .child(SharedString::from(typed.trim().to_string()))
                .into_any_element()
        };
        let bar = div()
            .id(SharedString::from(format!("slider-{key}")))
            .track_focus(&stops.slider)
            .relative()
            .overflow_hidden()
            .w_full()
            .h(look.length(token::H_CONTROL))
            .px(look.length(token::SPACE_3))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_SUNKEN))
            .when(!off && !typing, |bar| bar.cursor_ew_resize())
            .child(canvas({
                let tracks = tracks.clone();
                let key = key.clone();
                move |bounds, _, _| {
                    tracks.borrow_mut().insert(key.clone(), bounds);
                }
            }, |_, _, _, _| {}).absolute().left_0().top_0().size_full())
            .child(div().absolute().left_0().top_0().bottom_0().w(gpui::relative(share)).bg(wash).child(div().absolute().right_0().top_0().bottom_0().w(look.length(token::BORDER_WIDTH) * 2.).bg(edge)))
            .child(div().relative().flex().items_center().gap(look.length(token::SPACE_1)).child(figure).children(unit.map(|unit| {
                div().flex_none().text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(unit.to_string()))
            })))
            .child(div().relative().ml_auto().flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(format!("of {max}"))));
        let bar = ringed(look, ringed(look, bar, &stops.slider, window), &entry, window).when(!off && !typing, |bar| {
            let (down_key, move_key, up_key, out_key) = (key.clone(), key.clone(), key.clone(), key.clone());
            let move_tracks = tracks.clone();
            bar.on_mouse_down(MouseButton::Left, cx.listener(move |this, event: &MouseDownEvent, window, cx| this.meter_down(&down_key, event.position.x, window, cx)))
                .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                    if event.pressed_button != Some(MouseButton::Left) {
                        return;
                    }
                    let to = slide_to(move_tracks.borrow().get(&move_key).copied(), event.position.x);
                    this.meter_moved(&move_key, event.position.x, to, window, cx);
                }))
                .on_mouse_up(MouseButton::Left, cx.listener(move |this, _: &MouseUpEvent, window, cx| this.meter_up(&up_key, window, cx)))
                .on_mouse_up_out(MouseButton::Left, cx.listener(move |this, _: &MouseUpEvent, _, _| {
                    if this.meter.as_ref().is_some_and(|press| press.key == out_key) {
                        this.meter = None;
                    }
                }))
        });
        let bar = labelled(bar, Role::Slider, format!("{} slider", one.title));
        let hint = small(look, "Drag across, or type a number", look.color(token::FG_SUBTLE))
            .when(!(focused || range_open || off), |hint| hint.invisible().group_hover(group.clone(), |style| style.visible()))
            .when(range_open || off, |hint| hint.invisible());
        div()
            .id(SharedString::from(format!("meter-{key}")))
            .group(group)
            .flex_none()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .w(px(CONTROL_W))
            .max_w_full()
            .child(bar)
            .child(hint)
            .into_any_element()
    }

    // ---- a page -------------------------------------------------------------------------------

    /// What sits at the top of the first card: Fleet's refusal of the file, or why it did not open.
    pub(super) fn file_note(&self, look: &Look) -> Vec<AnyElement> {
        let mut notes = Vec::new();
        if let Some(refused) = self.list.as_ref().and_then(|list| list.refused.as_ref()) {
            let said = format!("{} The last settings that read cleanly stay in force until the file is fixed.", refused.reason);
            notes.push(
                labelled(
                    div()
                        .id("settings-file-refused")
                        .flex()
                        .flex_col()
                        .gap(look.length(token::SPACE_1))
                        .p(look.length(token::SPACE_3))
                        .rounded(look.length(token::RADIUS_MD))
                        .bg(look.color(token::NOTICE_CAUTION_BG))
                        .child(div().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::NOTICE_CAUTION)).child("Fleet refused settings.json"))
                        .children(refused.key.clone().map(|key| small(look, key, look.color(token::FG_DEFAULT))))
                        .child(small(look, said, look.color(token::FG_DEFAULT))),
                    Role::Alert,
                    "Fleet refused settings.json",
                )
                .into_any_element(),
            );
        }
        if let Some(said) = &self.file_said {
            notes.push(labelled(small(look, said.clone(), look.color(token::FG_MUTED)).id("settings-file-said"), Role::Status, said.clone()).into_any_element());
        }
        notes
    }

    /// A schema page: its band, then its section as a card of rows, or bones while Fleet has not answered. Features
    /// goes on to the folders a Job reaches.
    fn schema_page(&self, entry: &'static Entry, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let spread = self.spread(look, window, cx);
        let mut notes = self.file_note(look);
        if self.list.is_some() && !self.live {
            notes.push(labelled(small(look, NOT_LIVE, look.color(token::FG_MUTED)).id("settings-not-live"), Role::Status, NOT_LIVE).into_any_element());
        }
        let ids: Vec<&str> = match entry.body {
            Body::Schema(ids) => ids.to_vec(),
            _ => vec!["features"],
        };
        let mut cards: Vec<AnyElement> = Vec::new();
        for id in ids {
            match &self.list {
                None => cards.push(self.row_bones(look, spread)),
                Some(list) => {
                    let rows = entries::settings_in(list, id).into_iter().enumerate().map(|(n, one)| self.field_row(one, spread, n == 0, look, window, cx)).collect();
                    cards.push(rows_card(look, SharedString::from(format!("settings-card-{id}")), rows).into_any_element());
                }
            }
        }
        if entry.body == Body::Features {
            cards.extend(self.reach_card(spread, look, window, cx));
        }
        self.rows_page(entry, rows::purpose_of(entry).into(), true, notes, cards, look, window, cx)
    }

    /// The folders a Job's card always allows or blocks, each with Remove (`ReachFoldersSettings`).
    fn reach_card(&self, spread: Spread, look: &Look, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let one = self.setting(REACH_FOLDERS)?;
        let (allow, block) = reach_folders(Some(&one.value));
        let off = !self.live || self.saving.is_some();
        let mut body: Vec<AnyElement> = Vec::new();
        let rows: Vec<(String, bool)> = block.into_iter().map(|folder| (folder, false)).chain(allow.into_iter().map(|folder| (folder, true))).collect();
        if rows.is_empty() {
            let said = "No folders. Always allow or Always block on a job's card adds one.";
            body.push(small(look, said, look.color(token::FG_MUTED)).into_any_element());
        }
        let mut list = div().flex().flex_col().gap(look.length(token::SPACE_2));
        for (folder, allowed) in rows {
            let said = if allowed { "Always allowed" } else { "Always blocked" };
            let glyph = if allowed { "folder" } else { "ban" };
            let handle = self.panes.get(&format!("reach:{folder}")).cloned();
            let press_folder = folder.clone();
            let remove = ghost(look, SharedString::from(format!("remove-{folder}")), "Remove", off)
                .border_color(look.color(token::BORDER_DEFAULT))
                .when_some(handle.clone(), |button, handle| ringed(look, button.track_focus(&handle), &handle, window))
                .when(!off, |button| {
                    let key_folder = folder.clone();
                    button.on_click(cx.listener(move |this, _, window, cx| this.remove_folder(&press_folder, window, cx))).on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            this.remove_folder(&key_folder, window, cx);
                        }
                    }))
                });
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_3))
                    .child(labelled(div().id(SharedString::from(format!("mark-{folder}"))).tooltip(tip(said)).child(svg().path(icon_path(glyph)).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED))), Role::Image, said))
                    .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(folder.clone())))
                    .child(labelled(remove, Role::Button, format!("Remove {folder}"))),
            );
        }
        body.push(labelled(list.id("reach-folders"), Role::List, "Folders jobs reach").into_any_element());
        if let Some(said) = self.refused.get(REACH_FOLDERS) {
            body.push(labelled(refusal(look, said.clone()).id("reach-refused"), Role::Alert, said.clone()).into_any_element());
        }
        let words = (!one.description.is_empty()).then(|| says(look, one.description.clone()).into_any_element()).into_iter().collect();
        let control = div().flex().flex_col().gap(look.length(token::SPACE_2)).children(body);
        let row = split_row(look, spread, Row { id: "row-reach".into(), title: "Folders jobs reach".into(), tip: Some(REACH_FOLDERS.into()), chips: Vec::new(), says: words, changed: false, glyph: None, control: control.into_any_element() }, true);
        Some(labelled(rows_card(look, "settings-card-reach", vec![row.into_any_element()]), Role::Region, "Folders jobs reach").into_any_element())
    }

    /// One switch per repository for the connectors on his account (`RepositorySwitches`).
    fn connectors_card(&self, look: &Look, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let one = self.setting(CONNECTORS_OFF)?;
        let set = connectors_set(Some(&one.value));
        let repositories = self.wire.repositories(cx).unwrap_or_default();
        let off = !self.live || self.saving.is_some();
        let help = "Off, Jobs in that repository start without the connectors on your account, such as Notion, Drive and Slack. Servers in the repository's own .mcp.json are kept, and sessions started outside Armada are unaffected. A switch you have not set follows the repository's armada.yml.";
        let mut body: Vec<AnyElement> = vec![small(look, help, look.color(token::FG_MUTED)).into_any_element()];
        for (id, name, yml_off) in repositories {
            let on = !set.get(&id).copied().unwrap_or(yml_off);
            let handle = self.panes.get(&format!("connectors:{id}")).cloned();
            let said = format!("Connectors in {name}");
            let (press_id, key_id) = (id.clone(), id.clone());
            let row = div()
                .id(SharedString::from(format!("connectors-{id}")))
                .flex()
                .items_center()
                .justify_between()
                .gap(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .child(div().text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(name.clone())))
                .child(switch_track(look, on, off))
                .when_some(handle, |row, handle| ringed(look, row.track_focus(&handle), &handle, window))
                .when(!off, |row| {
                    row.cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| this.switch_connectors(&press_id, yml_off, !on, window, cx)))
                        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                this.switch_connectors(&key_id, yml_off, !on, window, cx);
                            }
                        }))
                });
            body.push(labelled(row, Role::Switch, said).into_any_element());
        }
        if let Some(said) = self.refused.get(CONNECTORS_OFF) {
            body.push(labelled(refusal(look, said.clone()).id("connectors-refused"), Role::Alert, said.clone()).into_any_element());
        }
        Some(labelled(card(look, "settings-card-connectors", "Connectors", None, body), Role::Region, "Connectors").into_any_element())
    }

    fn render_page(&self, shown: Option<&'static Entry>, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        // Models is two columns side by side, each scrolling itself, as Classic's Kit pages are.
        if shown.is_some_and(|one| one.body == Body::Models) {
            return self.render_models(look, window, cx);
        }
        if shown.is_some_and(|one| one.body == Body::Lifecycles) {
            return self.render_lifecycles(look, window, cx);
        }
        if shown.is_some_and(|one| one.body == Body::Workflows) {
            return self.render_workflows(look, window, cx);
        }
        if let Some(entry) = shown.filter(|one| matches!(one.body, Body::Schema(["limits"]))) {
            return self.render_limits(entry, look, window, cx);
        }
        if let Some(entry) = shown.filter(|one| one.body == Body::Tuning) {
            return self.render_tuning(entry, look, window, cx);
        }
        if let Some(entry) = shown.filter(|one| matches!(one.body, Body::Schema(_) | Body::Features)) {
            return self.schema_page(entry, look, window, cx);
        }
        if let Some(entry) = shown.filter(|one| one.body == Body::Time) {
            return self.render_time(entry, look, window, cx);
        }
        if let Some(entry) = shown.filter(|one| one.body == Body::Motion) {
            return self.render_motion(entry, look, window, cx);
        }
        if shown.is_some_and(|one| one.body == Body::Judges) {
            return self.render_judges(look, window, cx);
        }
        if let Some((entry, Body::Values(page))) = shown.map(|one| (one, one.body)) {
            return super::project::page(self, entry, page, look, window, cx);
        }
        if let Some(entry) = shown.filter(|one| one.body == Body::Store) {
            return self.render_store(entry, look, window, cx);
        }
        if let Some(entry) = shown.filter(|one| one.body == Body::FirstMate) {
            return self.render_mate(entry, look, window, cx);
        }
        if let Some(entry) = shown.filter(|one| one.body == Body::Account) {
            return self.render_account(entry, look, window, cx);
        }
        if let Some(entry) = shown.filter(|one| one.body == Body::Shared) {
            // The share switch is the project's. A copy's place is the keeping Mac's, shown above it.
            let mut cards: Vec<AnyElement> = self.kept_card(look, window, cx).into_iter().collect();
            let purpose = match &self.scope.project {
                Some((_, name)) => {
                    cards.push(super::project::grid(self, "Shared with your other Macs", super::project::keys_of(Body::Shared), look, window, cx));
                    format!("Whether {name}'s Jobs reach your other Macs.")
                }
                None => "Each project is shared on its own.".to_string(),
            };
            return self.rows_page(entry, purpose.into(), false, Vec::new(), cards, look, window, cx);
        }
        let mut cards: Vec<AnyElement> = Vec::new();
        match shown.map(|one| one.body) {
            Some(Body::Repository) => cards.extend(self.connectors_card(look, window, cx)),
            Some(Body::Keyboard) => cards.push(self.render_keyboard(look, window, cx)),
            Some(Body::Theme) => {
                cards.push(self.render_theme(look, window, cx));
                cards.extend(self.render_mods(super::mods::Page::Theme, look, window, cx));
            }
            Some(Body::Layout) => cards.extend(self.render_layout(look, window, cx)),
            Some(Body::Ways) => cards.extend(self.render_ways(look, window, cx)),
            Some(Body::Hidden) => cards.extend(self.render_hidden(look, window, cx)),
            Some(Body::Models | Body::Lifecycles | Body::Workflows | Body::Tuning | Body::Schema(_) | Body::Features | Body::Values(_) | Body::Store | Body::FirstMate | Body::Time | Body::Motion | Body::Shared | Body::Account | Body::Judges) => {}
            Some(body @ Body::Mods(kind)) => {
                cards.extend(super::mods::page_of(body).and_then(|page| self.render_mods(page, look, window, cx)));
                if kind == Some(ipc::ModKind::Tracker) {
                    cards.extend(self.render_trackers(look, window, cx));
                }
            }
            None => {}
        }
        let gap = look.length(token::GAP_PANEL);
        let wide = cards.len() >= 2 && self.page_width(look, window, cx) >= px(COLUMN_MIN) * 2. + gap;
        let stack = if wide {
            // Two equal columns, the cards in reading order, each row's cards top-aligned and none stretched.
            let mut rows: Vec<AnyElement> = Vec::new();
            let mut cards = cards.into_iter();
            while let Some(left) = cards.next() {
                let right = cards.next();
                rows.push(
                    div()
                        .flex()
                        .items_start()
                        .gap(gap)
                        .w_full()
                        .child(div().flex_1().min_w_0().child(left))
                        .child(div().flex_1().min_w_0().children(right))
                        .into_any_element(),
                );
            }
            div().flex().flex_col().gap(gap).w_full().children(rows)
        } else {
            div().flex().flex_col().gap(gap).w_full().max_w(px(PAGE_MAX)).children(cards)
        };
        div().id("settings-page").flex_1().min_w_0().h_full().overflow_y_scroll().flex().flex_col().child(stack).into_any_element()
    }

    pub fn render_overlay(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if !self.open {
            return div().into_any_element();
        }
        // A mod Fleet lists after Settings opened gets its keys before it is drawn, and a Fleet mod's file is read.
        self.mod_keys(cx);
        self.read_mods(cx);
        if self.shown(cx).is_some_and(|one| one.body == Body::Models) {
            self.read_models(cx);
            self.model_keys(cx);
        }
        if self.shown(cx).is_some_and(|one| one.body == Body::Lifecycles) {
            self.read_lifecycles(window, cx);
        }
        if self.shown(cx).is_some_and(|one| one.body == Body::Workflows) {
            self.workflow_keys(cx);
            self.detail_keys(window, cx);
            self.read_lanes(window, cx);
        }
        if self.shown(cx).is_some_and(|one| one.body == Body::Store) {
            self.read_store(window, cx);
            self.store_keys(cx);
        } else {
            self.store.reopen();
        }
        if self.shown(cx).is_some_and(|one| one.body == Body::FirstMate) {
            self.read_mate(window, cx);
            self.mate_keys(cx);
        } else {
            self.mate.reopen();
        }
        if self.shown(cx).is_some_and(|one| one.body == Body::Account) {
            self.read_account(window, cx);
            self.account_keys(cx);
            self.read_macs(window, cx);
            self.macs_keys(cx);
            self.macs_settle(window, cx);
        } else {
            self.account.reopen();
        }
        if self.shown(cx).is_some_and(|one| one.body == Body::Judges) {
            self.read_judges(window, cx);
            self.judges_keys(cx);
            self.judges_fill(window, cx);
        } else {
            self.judges.forget();
        }
        if self.shown(cx).is_some_and(|one| matches!(one.body, Body::Layout | Body::Time | Body::Motion | Body::Ways)) {
            self.read_prefs(cx);
            self.prefs_keys(cx);
        }
        if self.shown(cx).is_some_and(|one| one.body == Body::Ways) {
            self.read_ways(cx);
        }
        if self.shown(cx).is_some_and(|one| one.body == Body::Hidden) {
            self.hidden_keys(cx);
        }
        let look = cx.look();
        let room = crate::room::of(window, cx);
        let visible = self.visible(cx);
        let shown = self.shown(cx);
        let side = self.render_side(&visible, shown, look, window, cx);
        let page = self.render_page(shown, look, window, cx);
        let popup = self.popup.as_ref().map(|(menu, _)| menu.clone());
        let deleting = self.render_delete(look, window, cx);
        let merging = self.render_merge(look, window, cx);
        let boxed = labelled(
            div()
                .id("settings-box")
                .occlude()
                .w(room.size.width * 0.9)
                .h(room.size.height * 0.9)
                .flex()
                .gap(look.length(token::GAP_PANEL))
                .p(look.length(token::GAP_PANEL))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_HIGHLIGHT))
                .bg(look.color(token::BG_BASE))
                .shadow(look.shadows(token::SHADOW_OVERLAY))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(side)
                .child(page)
                .children(self.mods.panel.as_ref().map(|opened| {
                    div()
                        .flex_none()
                        .w(room.size.width * 0.9 * 0.36)
                        .h_full()
                        .rounded(look.length(token::RADIUS_LG))
                        .border(look.length(token::BORDER_WIDTH))
                        .border_color(look.color(token::BORDER_SUBTLE))
                        .overflow_hidden()
                        .child(opened.view.clone())
                })),
            Role::Dialog,
            "Settings",
        );
        deferred(
            // The scrim covers the screen for a note too: one pressed on it is not written on what is under it.
            anchored().position(room.origin).anchor(gpui::Anchor::TopLeft).child(crate::labels::cover(
                div()
                    .id("settings-layer")
                    .track_focus(&self.focus)
                    .key_context("settings")
                    .w(room.size.width)
                    .h(room.size.height)
                    .flex()
                    .justify_center()
                    .items_center()
                    .bg(look.color(token::SCRIM))
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.close(window, cx)))
                    .child(boxed)
                    .children(popup)
                    .children(deleting)
                    .children(merging),
            )),
        )
        .with_priority(2)
        .into_any_element()
    }
}
