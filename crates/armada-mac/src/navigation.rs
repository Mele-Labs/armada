//! One history per app window. The entry is the destination and the caller's context for it.

use gpui::{actions, App, KeyBinding};

actions!(armada_mac_navigation, [Back, Forward]);

pub(crate) const CONTEXT: &str = "ArmadaNavigation";

pub(crate) fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-[", Back, Some(CONTEXT)),
        KeyBinding::new("cmd-]", Forward, Some(CONTEXT)),
    ]);
}

pub(crate) struct History<Route> {
    entries: Vec<Route>,
    cursor: usize,
}

impl<Route: PartialEq> History<Route> {
    pub(crate) fn new(initial: Route) -> Self {
        Self { entries: vec![initial], cursor: 0 }
    }

    pub(crate) fn current(&self) -> &Route {
        &self.entries[self.cursor]
    }

    pub(crate) fn open(&mut self, route: Route) -> bool {
        if self.current() == &route {
            return false;
        }
        self.entries.truncate(self.cursor + 1);
        self.entries.push(route);
        self.cursor += 1;
        true
    }

    pub(crate) fn can_back(&self) -> bool {
        self.cursor > 0
    }

    pub(crate) fn can_forward(&self) -> bool {
        self.cursor + 1 < self.entries.len()
    }

    pub(crate) fn back(&mut self) -> bool {
        let Some(previous) = self.cursor.checked_sub(1) else { return false };
        self.cursor = previous;
        true
    }

    pub(crate) fn forward(&mut self) -> bool {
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
