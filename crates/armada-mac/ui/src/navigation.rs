//! One history per app window. The entry is the destination and the caller's context for it.

use gpui::{actions, div, prelude::*, App, Div, KeyBinding};

actions!(armada_mac_navigation, [Back, Forward, OpenAppSettings, TogglePageControls, OpenCommandPalette]);

pub const FIND_KEY: &str = "cmd-k";

pub const SETTINGS_KEY: &str = "cmd-,";
pub const PAGE_CONTROLS_KEY: &str = "cmd-shift-p";

pub const CONTEXT: &str = "ArmadaNavigation";

pub fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-[", Back, Some(CONTEXT)),
        KeyBinding::new("cmd-]", Forward, Some(CONTEXT)),
        KeyBinding::new(FIND_KEY, OpenCommandPalette, Some(CONTEXT)),
        KeyBinding::new(SETTINGS_KEY, OpenAppSettings, Some(CONTEXT)),
        KeyBinding::new(PAGE_CONTROLS_KEY, TogglePageControls, Some(CONTEXT)),
    ]);
}

/// Keep the hint's footprint when Command is released so labels do not shift.
pub fn key_hint(look: &crate::tokens::Tokens, label: &'static str, visible: bool) -> Div {
    let edge = look.length("hairline");
    div().px(look.length("caption-gap")).rounded(look.length("caption-gap"))
        .bg(look.color("surface-container-low")).border(edge).border_b(edge * 2.)
        .border_color(look.color("outline-variant")).text_color(look.color("on-surface-variant"))
        .font_family("Fragment Mono").text_size(look.length("label-text"))
        .opacity(if visible { 1. } else { 0. }).child(label)
}

pub fn tab(event: &gpui::KeyDownEvent, window: &mut gpui::Window, cx: &mut App) {
    if event.keystroke.key != "tab" || event.keystroke.modifiers.platform
        || event.keystroke.modifiers.alt || event.keystroke.modifiers.control
    {
        return;
    }
    if event.keystroke.modifiers.shift {
        window.focus_prev(cx);
    } else {
        window.focus_next(cx);
    }
    cx.stop_propagation();
}

pub struct History<Route> {
    entries: Vec<Route>,
    cursor: usize,
}

impl<Route: PartialEq> History<Route> {
    pub fn new(initial: Route) -> Self {
        Self { entries: vec![initial], cursor: 0 }
    }

    pub fn current(&self) -> &Route {
        &self.entries[self.cursor]
    }

    pub fn open(&mut self, route: Route) -> bool {
        if self.current() == &route {
            return false;
        }
        self.entries.truncate(self.cursor + 1);
        self.entries.push(route);
        self.cursor += 1;
        true
    }

    pub fn can_back(&self) -> bool {
        self.cursor > 0
    }

    pub fn can_forward(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    pub fn back(&mut self) -> bool {
        let Some(previous) = self.cursor.checked_sub(1) else { return false };
        self.cursor = previous;
        true
    }

    pub fn forward(&mut self) -> bool {
        if !self.can_forward() {
            return false;
        }
        self.cursor += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::History;

    #[test]
    fn navigation_restores_context_and_discards_forward_entries_after_a_new_route() {
        let home = ("home", "project-one", "next-sitting");
        let sitting = ("sitting", "project-one", "files");
        let next = ("voyage", "project-two", "start");
        let mut history = History::new(home);
        assert!(!history.back());
        assert!(history.open(sitting));
        assert!(!history.open(sitting));
        assert!(history.back());
        assert_eq!(*history.current(), home);
        assert!(history.forward());
        assert_eq!(*history.current(), sitting);
        assert!(!history.forward());
        assert!(history.back());
        assert!(history.open(next));
        assert!(!history.forward());
        assert_eq!(*history.current(), next);
        assert!(history.back());
        assert_eq!(*history.current(), home);
        assert!(!history.back());
    }
}
