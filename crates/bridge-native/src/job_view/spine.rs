//! What is left of the Spine since the Plan tab took it in (30 Nov 2026): ⌥1 to ⌥4, which bring a zone's tab forward
//! (Done and Open are the Plan tab's now); Now and Deferred drawn in a tab of their own, with Up, Down, Home and End
//! between their rows; and the menu a row of the Plan tab's track opens, Skip step or Undo skip where the row offers it,
//! then Teach, as the Spine's bands had. The Brief is the Plan tab's too (`plan_brief.rs`).

use std::cell::RefCell;
use std::collections::HashMap;

use gpui::{div, prelude::*, AnyElement, App, Context, FocusHandle, KeyDownEvent, MouseButton, Pixels, Role, SharedString, Stateful, Window};

use super::head::drawn;
use super::menus::Teach;
use super::side::Zone;
use super::JobView;
use crate::dropdown::Entry;

/// A zone of the column, in the order of their keys, ⌥1 to ⌥4 (`ZONE_KEYS`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Area {
    Done,
    Now,
    Open,
    Deferred,
}

impl Area {
    const ALL: [Area; 4] = [Area::Done, Area::Now, Area::Open, Area::Deferred];

    /// Classic's name for the zone (`data-area`).
    pub(super) fn id(self) -> &'static str {
        match self {
            Area::Done => "done",
            Area::Now => "now",
            Area::Open => "next",
            Area::Deferred => "deferred",
        }
    }

    /// The tab that draws the zone. Done and Open are the Plan tab's since it took them in.
    fn tab(self) -> &'static str {
        match self {
            Area::Done | Area::Open => "plan",
            Area::Now => "now",
            Area::Deferred => "deferred",
        }
    }

    pub(super) fn of_digit(key: &str) -> Option<Area> {
        Some(match key {
            "1" => Area::Done,
            "2" => Area::Now,
            "3" => Area::Open,
            "4" => Area::Deferred,
            _ => return None,
        })
    }

    pub(super) fn at(self) -> usize {
        Area::ALL.iter().position(|one| *one == self).unwrap_or_default()
    }
}

/// What a row's menu offers before Teach (`skipMenu`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Offer {
    None,
    Skip { step: usize, skipped: bool },
}

/// The keys the Plan tab's head and rows hold, and those of each zone drawn in a tab of its own.
pub(super) struct Spine {
    /// The workflow picker at the head of the Plan tab, which a menu gives the keys back to.
    pub(super) head_plan: FocusHandle,
    /// Each track row's keys, by the row's id, so its menu gives them back to it.
    rows: RefCell<HashMap<String, FocusHandle>>,
    /// Each zone's keys in its own tab.
    alone: [FocusHandle; 4],
}

impl Spine {
    pub(super) fn new(cx: &mut App) -> Self {
        Spine { head_plan: cx.focus_handle().tab_stop(true), rows: RefCell::new(HashMap::new()), alone: std::array::from_fn(|_| cx.focus_handle()) }
    }

    pub(super) fn row(&self, key: &str, cx: &App) -> FocusHandle {
        self.rows.borrow_mut().entry(key.to_string()).or_insert_with(|| cx.focus_handle().tab_stop(true)).clone()
    }

    /// The zone drawn in its own tab that the keys are in.
    pub(super) fn zone_focused(&self, window: &Window, cx: &App) -> Option<FocusHandle> {
        self.alone.iter().find(|zone| zone.contains_focused(window, cx)).cloned()
    }
}

/// Up and Down step between the rows of one zone, and Home and End go to its first and last, as
/// Classic's `arrowsIn` does; the keys never leave the zone.
fn arrows(body: &FocusHandle, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
    let keys = &event.keystroke;
    if keys.modifiers.modified() {
        return false;
    }
    let (forward, whole) = match keys.key.as_str() {
        "down" => (true, false),
        "up" => (false, false),
        "end" => (true, true),
        "home" => (false, true),
        _ => return false,
    };
    for _ in 0..if whole { 400 } else { 1 } {
        let before = window.focused(cx);
        if forward {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
        if !body.contains_focused(window, cx) || window.focused(cx) == before {
            if let Some(before) = before {
                window.focus(&before, cx);
            }
            break;
        }
        if !whole {
            crate::ui_sounds::moved();
        }
    }
    true
}

impl JobView {
    /// A zone drawn in its own tab, with the arrows between its rows.
    pub(super) fn zone_alone(&self, area: Area, body: AnyElement, cx: &Context<Self>) -> AnyElement {
        let at = area.at();
        let keys = self.spine.alone[at].clone();
        div()
            .id(SharedString::from(format!("alone:{}", area.id())))
            .track_focus(&self.spine.alone[at])
            .on_key_down(cx.listener(move |_, event: &KeyDownEvent, window, cx| {
                if arrows(&keys, event, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .child(body)
            .into_any_element()
    }

    /// A track row with its menu: a right press, the ContextMenu key or Shift+F10 opens it, as the Spine's bands did.
    /// `named` is how the row is labelled, which the menu stands under when the keys open it; `teach` is the zone Teach names.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn row_menu(&self, row: Stateful<gpui::Div>, key: &str, role: Role, named: SharedString, label: SharedString, teach: &'static str, offer: Offer, cx: &Context<Self>) -> Stateful<gpui::Div> {
        let (press_key, press_label) = (key.to_string(), label.clone());
        let (keys_key, keys_label) = (key.to_string(), label);
        row.track_focus(&self.spine.row(key, cx))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    this.teach_menu(&press_key, press_label.clone(), teach, offer, event.position, false, window, cx);
                    cx.stop_propagation();
                }),
            )
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let keys = &event.keystroke;
                if !this.spine.row(&keys_key, cx).is_focused(window) {
                    return;
                }
                if keys.key == "menu" || (keys.key == "f10" && keys.modifiers.shift) {
                    let at = drawn(window, cx, role, &named).map_or_else(|| window.mouse_position(), |bounds| gpui::point(bounds.center().x, bounds.bottom()));
                    this.teach_menu(&keys_key, keys_label.clone(), teach, offer, at, true, window, cx);
                    cx.stop_propagation();
                }
            }))
    }

    /// A row's menu (`BandMenu`): Skip step or Undo skip on a step that offers it, then Teach. Shut, the keys go back to
    /// the row.
    #[allow(clippy::too_many_arguments)]
    fn teach_menu(&mut self, key: &str, label: SharedString, teach: &'static str, offer: Offer, at: gpui::Point<Pixels>, from_keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        let mut entries = match offer {
            Offer::Skip { skipped: true, .. } => vec![Entry::Act { id: "skip", label: "Undo skip".into(), icon: Some("undo-2"), danger: false }],
            Offer::Skip { skipped: false, .. } => vec![Entry::Act { id: "skip", label: "Skip step".into(), icon: Some("skip-forward"), danger: false }],
            Offer::None => Vec::new(),
        };
        entries.push(Entry::Act { id: "teach", label: "Teach".into(), icon: Some("graduation-cap"), danger: false });
        let back = Some(self.spine.row(key, cx));
        self.open_pop(
            label.clone(),
            entries,
            at,
            from_keys,
            back,
            move |this, picked, window, cx| match (picked, offer) {
                ("skip", Offer::Skip { step, skipped }) => this.skip_step(step, !skipped, window, cx),
                ("teach", _) => this.teach_open(Teach { kind: "panel", text: label.to_string(), at: None, ids: vec![teach.to_string()] }, window, cx),
                _ => {}
            },
            window,
            cx,
        );
    }

    /// ⌥1 to ⌥4 (`bandKeyFor`): bring the zone's tab forward, Plan for Done and Open, or open it.
    pub(super) fn spine_key(&mut self, area: Area, window: &mut Window, cx: &mut Context<Self>) {
        if !self.tab_closed(area.tab()) {
            if let Some(zone) = Zone::ALL.into_iter().find(|zone| zone.id() == area.tab()) {
                self.show_zone(zone, cx);
            }
            cx.notify();
            return;
        }
        self.add_tab(area.tab(), window, cx);
    }
}
