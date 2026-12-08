//! Each pane's + (Add tab), and the small ghost button a strip's × and + are made of, as Electron's
//! `PaneView` draws them.
//!
//! **+ offers one list in every pane**, Electron's order of kinds, the ones built here: the thread
//! where none is open, Now and Deferred, Plan and the rest the right column's top pane has held, then
//! the kinds other parts of the app put there (`view_tabs.rs`), the Terminal first. Spine, Done and
//! Open are not offered: the Plan tab took them in (30 Nov 2026). The tab
//! opens in the pane whose + was pressed, as a new one even where a tab of the kind is open, as
//! Classic's `addTab`. The thread is the one kind there is one of. The first mate's + offers its own two,
//! Record and Does on its own, first; a Job's never does.

use gpui::{div, prelude::*, Anchor, Context, DismissEvent, Entity, Focusable, Pixels, Point, Role, SharedString, Stateful, Subscription, Window};

use super::head::{below_left, drawn, tip};
use super::pane_tree::{self as tree, Extras};
use super::JobView;
use crate::assets::icon_path;
use crate::dropdown::{Dropdown, Entry, Picked};
use crate::labels::labelled;
use crate::look::{token, Look};

pub(super) struct AddMenu {
    pub menu: Entity<Dropdown>,
    pub _subs: Vec<Subscription>,
}

/// The kinds + offers: id, word and glyph, in Electron's order of kinds (`JOB_TAB_KINDS`).
pub(super) const KINDS: &[(&str, &str, &str)] = &[
    ("thread", "Thread", "message-square"),
    ("browser", "Browser", "globe"),
    ("for_you", "For you", "user-check"),
    ("qa", "Q&A", "messages-square"),
    ("now", "Now", "activity"),
    ("deferred", "Deferred", "circle-dashed"),
    ("plan", "Plan", "list-checks"),
    ("story", "Story", "book-open"),
    ("changes", "Changes", "diff"),
    ("pulls", "Pull Requests", "git-pull-request"),
    ("issues", "Issues", "ticket"),
    ("jobs", "Jobs", "link"),
    ("children", "Child Jobs", "git-branch"),
    ("ledger", "Ledger", "files"),
    ("files", "Files", "folder-tree"),
    (crate::job_view::api_client::KIND, crate::job_view::api_client::NAME, "arrow-right-left"),
    ("subagents", "Subagents", "zap"),
    ("checks", "Checks", "shield-check"),
    ("workflow", "Workflow", "workflow"),
    ("system", "System", "cpu"),
    ("bays", "Bays", "layout-grid"),
    ("judge", "Judge", "scale"),
    ("artifacts", "Artifacts", "shapes"),
    ("walks", "Walks", "footprints"),
    ("loadout", "Loadout", "layers"),
    ("tokens", "Tokens", "chart-column"),
    ("graphs", "Graphs", "chart-line"),
    ("prototype", "Prototype", "app-window"),
];

/// The first mate's own kinds, which only its + offers, first, while it has none of them open (`pane_tree::MATE_KINDS`).
pub(super) const MATE_KINDS: &[(&str, &str, &str)] = &[("record", "Record", "scroll-text"), ("on_its_own", "Does on its own", "bot")];

/// A tab hidden in Settings › Layout or by its own Hide, or one whose part of Armada is switched off: neither drawn nor
/// offered by +.
pub(super) fn laid_off(tab: &str) -> bool {
    if (tab == "story" && !crate::switches::job_story()) || (tab == super::feature_tab::KIND && !crate::switches::feature_catalog()) {
        return true;
    }
    match layout_row(tab) {
        Some((region, id)) => crate::settings::layout::hidden(region, &id),
        None => false,
    }
}

/// Where a kind of tab is hidden: its region in the layout and its id there. The thread and Now are never hidden.
pub(super) fn layout_row(tab: &str) -> Option<(&'static str, String)> {
    match tab {
        "thread" | "now" => None,
        other => {
            let id = other.replace('_', "-");
            crate::settings::layout::row_of("job.tabs", &id).map(|_| ("job.tabs", id))
        }
    }
}

impl JobView {
    /// A kind of tab a Job has, opened by an act of the Job's own (Plan from Now, Judge from the plan): in front where it
    /// is open already, else in the pane that keeps such tabs.
    pub(super) fn add_tab(&mut self, tab: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_kind(tab, cx);
        if tab == "thread" {
            self.front_thread();
            window.focus(&self.focus, cx);
        }
        self.want_pane_reads(window, cx);
        cx.notify();
    }

    /// + in a pane picked a built kind: a new tab of it at the end of that pane, in front, with the keys, as Classic's
    /// `addTab`. Only the thread is one of a kind, and + offers it only while no pane holds it.
    fn add_to_pane(&mut self, pane: &str, kind: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if kind == "thread" {
            let target = pane.to_string();
            self.rearrange(None, true, move |arrangement| match tree::holder_of(arrangement, "thread") {
                Some(_) => std::borrow::Cow::Borrowed(arrangement),
                None => tree::add_tab(arrangement, &target, "thread", Extras::default()),
            }, cx);
            self.front_thread();
            window.focus(&self.focus, cx);
        } else {
            let target = pane.to_string();
            if self.rearrange(None, false, move |arrangement| tree::add_tab(arrangement, &target, kind, Extras::default()), cx) {
                self.focus_in_pane(pane, window, cx);
                // The API Client takes the keys in its address, where the others leave them on their tab.
                if kind == crate::job_view::api_client::KIND {
                    self.focus_api_client(window, cx);
                }
            }
        }
        self.want_pane_reads(window, cx);
    }

    /// The menu + opens in a pane, at `at`.
    pub(super) fn open_add_menu(&mut self, pane: &str, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        // Every pane's + offers the kinds other parts of the app put there after its own.
        let offers = cx.try_global::<super::view_tabs::TabOffers>().map(|offers| offers.0.clone()).unwrap_or_default();
        let arrangement = self.arrangement().into_owned();
        let into = super::panes_place::view_pane_of(&arrangement, pane);
        // Prototype is offered where the Job has a scene: it is the way back to a tab he closed.
        let prototype = self.shown.as_ref().is_some_and(|job| self.has_prototype(job));
        let mate = self.shown.as_ref().is_some_and(|job| self.is_mate(job, cx));
        let own: &[(&str, &str, &str)] = if mate { MATE_KINDS } else { &[] };
        let entries: Vec<Entry> = own
            .iter()
            .filter(|&&(id, _, _)| !tree::has_kind(&arrangement, id))
            .chain(KINDS.iter())
            .filter(|&&(id, _, _)| !laid_off(id) && !(id == "thread" && tree::has_kind(&arrangement, id)) && (id != "prototype" || prototype))
            .map(|&(id, word, glyph)| Entry::Item { id, label: word.into(), icon: Some(glyph), danger: false, key: None, off: None })
            .chain(offers.iter().map(|offer| Entry::Item { id: offer.id, label: offer.label.clone(), icon: Some(offer.glyph), danger: false, key: None, off: None }))
            .collect();
        let entries = self.with_bands(pane, entries);
        let back = window.focused(cx);
        let menu = cx.new(|cx| Dropdown::new("Add tab", entries, at, Anchor::TopLeft, false, cx).at_point(window, cx));
        let target = pane.to_string();
        let picked = cx.subscribe_in(&menu, window, move |this, _, picked: &Picked, window, cx| {
            let Picked::Entry { id, .. } = picked;
            this.tabs_menu = None;
            if this.band_picked(id, cx) {
                return;
            }
            if let Some(offer) = offers.iter().find(|offer| offer.id == *id) {
                let (open, job) = (offer.open.clone(), this.shown.as_ref().map(|job| job.to_string()));
                if let Some(job) = job {
                    // The tab the source opens, whenever it does, goes to this pane.
                    this.aim_at(&job, &target);
                    window.defer(cx, move |window, cx| open(job, into, window, cx));
                }
                return;
            }
            if *id == "prototype" {
                this.open_prototype_tab(window, cx);
                return;
            }
            if let Some(kind) = MATE_KINDS.iter().chain(KINDS).map(|one| one.0).find(|kind| kind == id) {
                this.add_to_pane(&target, kind, window, cx);
            }
        });
        let dismissed = cx.subscribe_in(&menu, window, move |this, _, _: &DismissEvent, window, cx| {
            this.tabs_menu = None;
            if let Some(back) = back.as_ref() {
                window.focus(back, cx);
            }
            cx.notify();
        });
        let keys = menu.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        self.tabs_menu = Some(AddMenu { menu, _subs: vec![picked, dismissed] });
        cx.notify();
    }

    /// A pane's +, at its strip's end. It reads as it always has where the default arrangement gave the pane a name.
    pub(super) fn add_button(&mut self, pane: &str, look: &Look, cx: &mut Context<Self>) -> impl IntoElement {
        let name = match super::panes_place::slot_of(pane) {
            super::panes_place::Slot::Thread => "Add tab: Thread",
            super::panes_place::Slot::Top => "Add tab: Job column",
            super::panes_place::Slot::Now => "Add tab: Now",
            super::panes_place::Slot::Other => "Add tab",
        };
        let target = pane.to_string();
        let handle = self.shown.clone().map(|job| self.add_handle(&job, pane, cx));
        labelled(
            frame(look, SharedString::from(format!("tabs-add:{pane}")), "plus")
                .ml(look.length(token::SPACE_1))
                .when_some(handle, |button, handle| button.track_focus(&handle).tab_stop(true))
                .tooltip(tip("Add tab".into()))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    let at = drawn(window, cx, Role::Button, name).map_or_else(|| window.mouse_position(), below_left);
                    this.open_add_menu(&target, at, window, cx);
                })),
            Role::Button,
            name,
        )
    }

    /// A tab's ×. `group` is the tab's own hover group.
    pub(super) fn close_button(&self, tab: &str, label: &str, group: SharedString, front: bool, look: &Look, cx: &Context<Self>) -> impl IntoElement {
        let tab_id = tab.to_string();
        labelled(
            frame(look, SharedString::from(format!("tab-close:{tab}")), "x")
                .mr(look.length(token::SPACE_1))
                .when(!front, |close| close.opacity(0.).group_hover(group, |style| style.opacity(1.)))
                .tooltip(tip("Close".into()))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.close_tab_id(&tab_id, window, cx);
                })),
            Role::Button,
            format!("Close {label}"),
        )
    }
}

/// A small ghost icon button, `--h-control-sm` square, as Electron's `size="sm" iconOnly`.
pub(super) fn frame(look: &Look, id: impl Into<gpui::ElementId>, icon: &'static str) -> Stateful<gpui::Div> {
    let ink = look.color(token::FG_SUBTLE);
    let (ground, hover) = (look.color(token::BG_HOVER), look.color(token::FG_DEFAULT));
    div()
        .id(id)
        .flex_none()
        .self_center()
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::H_CONTROL_SM))
        .rounded(look.length(token::RADIUS_MD))
        .text_color(ink)
        .cursor_pointer()
        .hover(move |style| style.bg(ground).text_color(hover))
        .child(gpui::svg().path(icon_path(icon)).size(look.length(token::SPACE_4)).text_color(ink))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plus_offers_plan_and_workflow_and_not_spine_done_or_open() {
        let offered: Vec<&str> = KINDS.iter().map(|(id, _, _)| *id).collect();
        for gone in ["spine", "done", "open"] {
            assert!(!offered.contains(&gone), "{gone} is not offered: the Plan tab took it in");
        }
        for kept in ["plan", "workflow", "now", "deferred"] {
            assert!(offered.contains(&kept), "{kept} is still offered");
        }
    }
}
