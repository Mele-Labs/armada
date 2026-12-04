//! Settings › Lifecycles: the lifecycle lanes and the rules that run on every Job, with a workflow or without. One
//! `LanesEditor` on a subject with no workflow, so no workflow lane is drawn and only the pieces' drafts are kept: Add rule
//! and Add lifecycle make piece drafts, and Publish writes those.
//!
//! **Where an edit saves follows the Editing picker**, as Workflows' does: with a project picked, edits change that
//! project's repositories (its level is the Workspace's); with All, they go to the default level, for every repository.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{div, prelude::*, px, AnyElement, App, Context, Entity, FocusHandle, FontWeight, Keystroke, Role, ScrollHandle, Subscription, Window};

use super::lanes::{says, SettingsWire, DEFAULT};
use super::overlay::SettingsOverlay;
use super::view::{bone, ghost_with, ringed, small};
use crate::labels::labelled;
use crate::lanes_editor::{EditorEvent, EditorWire, LanesEditor, Subject};
use crate::look::{token, Look};

/// What an edit changes where no project is picked.
const EVERY_REPOSITORY: &str = "Edits here change every repository";

/// The editor of each level, kept while Settings is open, so a draft stays with the level it was made at.
pub struct LifecyclesPage {
    editors: BTreeMap<String, (Entity<LanesEditor>, Subscription)>,
    /// The stop of "Add lifecycle", on the line that says what an edit changes.
    pub add: FocusHandle,
    /// The stop of "Add rule", beside it.
    pub add_rule: FocusHandle,
    /// The page's scroll, which the editor brings an opened rule or lane into view in.
    pub scroll: ScrollHandle,
}

impl LifecyclesPage {
    pub fn new(cx: &mut App) -> Self {
        Self { editors: BTreeMap::new(), add: cx.focus_handle().tab_stop(true), add_rule: cx.focus_handle().tab_stop(true), scroll: ScrollHandle::new() }
    }

    /// Settings opened again: every level read afresh, except one that holds a draft.
    pub fn reopen(&mut self, cx: &App) {
        self.editors.retain(|_, (editor, _)| editor.read(cx).has_edits());
    }

    /// Every editor but the one at `except` reads again: a Publish elsewhere changed what they draw.
    pub fn reload(&self, except: Option<&str>, cx: &mut App) {
        for (level, (editor, _)) in &self.editors {
            if Some(level.as_str()) != except {
                editor.update(cx, |editor, cx| editor.reload(cx));
            }
        }
    }
}

impl SettingsOverlay {
    /// The level the Editing picker means: the default's for All, the project's Workspace for a project.
    fn lifecycles_level(&self) -> String {
        match &self.scope.project {
            Some((id, _)) => format!("workspace:{id}"),
            None => DEFAULT.to_string(),
        }
    }

    /// The subject the editor is on: no workflow, saved at the project the picker has or, with All, for every project.
    /// It is read under the repository Fleet serves first.
    fn lifecycles_subject(&self, cx: &App) -> Subject {
        let manifest = self.wire.repositories(cx).and_then(|all| all.into_iter().next()).map(|(id, _, _)| id).unwrap_or_default();
        let (source, project) = match &self.scope.project {
            Some((id, name)) => ("project", Some((id.clone(), name.clone()))),
            None => ("kit", None),
        };
        Subject { workflow: None, level: self.lifecycles_level(), repository: manifest.clone(), held_under: manifest.clone(), manifest, source, shipped: false, project }
    }

    /// The editor at the level the picker has.
    fn lifecycles_editor(&self, _cx: &App) -> Option<Entity<LanesEditor>> {
        self.lifecycles.editors.get(&self.lifecycles_level()).map(|(editor, _)| editor.clone())
    }

    /// The editor for the level the picker has, made once for each level.
    pub(super) fn read_lifecycles(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let subject = self.lifecycles_subject(cx);
        let key = subject.level.clone();
        if self.lifecycles.editors.contains_key(&key) {
            return;
        }
        let wire: Rc<dyn EditorWire> = Rc::new(SettingsWire(cx.entity().downgrade()));
        let editor = cx.new(|cx| LanesEditor::new(subject, wire, window, cx));
        let scroll = self.lifecycles.scroll.clone();
        editor.update(cx, |editor, _| editor.scrolls_in(scroll));
        let level = key.clone();
        let sub = cx.subscribe_in(&editor, window, move |this, _, event: &EditorEvent, window, cx| this.lifecycles_said(&level, event, window, cx));
        self.lifecycles.editors.insert(key, (editor, sub));
    }

    /// What an editor told the page: shut Settings on an Esc it did not take, and after a Publish read what was written
    /// again, here and on the Workflows page, whose lanes draw the same rules.
    fn lifecycles_said(&mut self, level: &str, event: &EditorEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            EditorEvent::Escaped => self.close(window, cx),
            EditorEvent::AgentPut { change } => {
                let dismissed = self.wire.dismiss_change(*change, cx);
                cx.spawn(async move |_, _| {
                    let _ = dismissed.await;
                })
                .detach();
            }
            EditorEvent::Published { .. } => {
                self.lifecycles.reload(Some(level), cx);
                for editor in self.lanes_editors() {
                    editor.update(cx, |editor, cx| editor.reload(cx));
                }
                if let Some((editor, _)) = self.lifecycles.editors.get(level) {
                    editor.update(cx, |editor, cx| editor.focus_canvas(window, cx));
                }
            }
        }
    }

    /// Settings › Lifecycles with the rule `id` open as a sentence under its chip, at the level the Editing picker has. A rule that
    /// applies to every Job of a project is drawn here, on no workflow.
    pub(super) fn open_rule_in_lifecycles(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.picked = "kit:lifecycles";
        self.read_lifecycles(window, cx);
        if let Some(editor) = self.lifecycles_editor(cx) {
            editor.update(cx, |editor, cx| editor.open_rule_when_read(id, cx));
        }
        window.focus(&self.side, cx);
        cx.notify();
    }

    /// The editor's stops: Add rule and Add lifecycle, then its bar and history where the draft has changes, then the canvas.
    pub(super) fn lifecycles_stops(&self, cx: &App) -> Vec<FocusHandle> {
        let mut stops = vec![self.lifecycles.add_rule.clone(), self.lifecycles.add.clone()];
        if let Some(editor) = self.lifecycles_editor(cx) {
            stops.extend(editor.read(cx).stops());
        }
        stops
    }

    /// Whether the canvas of an editor holds the keys.
    pub(super) fn lifecycles_canvas_keyed(&self, window: &Window, cx: &App) -> bool {
        self.lifecycles.editors.values().any(|(editor, _)| editor.read(cx).canvas_focused(window))
    }

    /// The keys the editor takes ahead of the page's, as Workflows' do: ⌘Z, Enter and Space on its bar, Esc on its history;
    /// Tab, Enter and Esc in the fields it opened. Enter and Space on Add rule and Add lifecycle press them.
    pub(super) fn lifecycles_key(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(editor) = self.lifecycles_editor(cx) else { return false };
        if editor.read(cx).typing(window, cx) {
            return editor.update(cx, |editor, cx| editor.field_key(key, window, cx));
        }
        if self.in_text(window) {
            return false;
        }
        if editor.update(cx, |editor, cx| editor.key(key, window, cx)) {
            return true;
        }
        let mods = &key.modifiers;
        if mods.platform || mods.control || mods.alt || !matches!(key.key.as_str(), "enter" | "space") {
            return false;
        }
        if self.lifecycles.add_rule.is_focused(window) {
            self.lifecycles_add_rule(window, cx);
            return true;
        }
        if self.lifecycles.add.is_focused(window) {
            self.lifecycles_add_lifecycle(window, cx);
            return true;
        }
        false
    }

    /// "Add rule" opens an empty sentence on the canvas, which stays out of the draft until it has a moment and an act.
    fn lifecycles_add_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editor) = self.lifecycles_editor(cx) {
            editor.update(cx, |editor, cx| editor.add_rule(window, cx));
        }
    }

    /// "Add lifecycle" opens the kind menu on the canvas; the keys go back to the button on Esc.
    fn lifecycles_add_lifecycle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let opener = self.lifecycles.add.clone();
        if let Some(editor) = self.lifecycles_editor(cx) {
            editor.update(cx, |editor, cx| editor.add_lifecycle(opener, window, cx));
        }
    }

    /// The page: its title, the line that says what an edit changes with the buttons that add a rule and a lifecycle, then the
    /// editor, its draft bar over the canvas, with placeholder shapes while the lanes are read.
    pub(super) fn render_lifecycles(&self, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let subject = self.lifecycles_subject(cx);
        let name = subject.project.as_ref().map(|(_, name)| name.as_str()).unwrap_or_default();
        let said = says(&subject.level, name).unwrap_or_else(|| EVERY_REPOSITORY.to_string());
        let rule = ringed(look, ghost_with(look, "lifecycles-add-rule", Some("plus"), "Add rule", false), &self.lifecycles.add_rule, window)
            .track_focus(&self.lifecycles.add_rule)
            .on_click(cx.listener(|this, _, window, cx| this.lifecycles_add_rule(window, cx)));
        let add = ringed(look, ghost_with(look, "lifecycles-add-lifecycle", Some("plus"), "Add lifecycle", false), &self.lifecycles.add, window)
            .track_focus(&self.lifecycles.add)
            .on_click(cx.listener(|this, _, window, cx| this.lifecycles_add_lifecycle(window, cx)));
        let title = labelled(div().id("lifecycles-title").text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_DEFAULT)).child("Lifecycles"), Role::Heading, "Lifecycles");
        let line = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(look.length(token::SPACE_3))
            .gap_y(look.length(token::SPACE_1))
            .min_w_0()
            .child(labelled(small(look, said.clone(), look.color(token::FG_MUTED)).id("lifecycles-says").flex_auto().min_w_0(), Role::Label, said))
            .child(labelled(rule, Role::Button, "Add rule"))
            .child(labelled(add, Role::Button, "Add lifecycle"));
        let body = match self.lifecycles_editor(cx) {
            None => bone(look, px(0.), look.length(token::SPACE_12) * 11.).w_full().into_any_element(),
            Some(editor) => editor.into_any_element(),
        };
        let lanes = labelled(div().id("lifecycles-lanes").flex().flex_col().gap(look.length(token::SPACE_3)).min_w_0().child(line).child(body), Role::Region, "Lifecycle lanes");
        let page = super::models::panel(look, "lifecycles").track_scroll(&self.lifecycles.scroll).flex_1().child(
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::GAP_SECTION))
                .pb(look.length(token::SPACE_4))
                .child(div().px(look.length(token::SPACE_4)).pt(look.length(token::SPACE_4)).child(title))
                .child(div().flex_none().px(look.length(token::SPACE_4)).child(lanes)),
        );
        div().id("settings-page").relative().flex_1().min_w_0().h_full().flex().child(labelled(page, Role::Region, "Lifecycles")).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Role, TestAppContext, VisualTestContext};

    use super::super::mock::MockFleet;
    use super::super::wire::Wire;
    use super::*;

    /// Settings open on Lifecycles over the mock Fleet, drawn, with every project picked.
    fn opened(cx: &mut TestAppContext) -> (Entity<SettingsOverlay>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        });
        let (overlay, cx) = cx.add_window_view(|window, cx| SettingsOverlay::new(Wire::Mock(Box::new(MockFleet::new())), window, cx));
        cx.update(|window, cx| {
            overlay.update(cx, |this, cx| {
                this.picked = "kit:lifecycles";
                this.show(None, false, window, cx);
            })
        });
        draw(cx);
        (overlay, cx)
    }

    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    /// The level and workflow each editor the page holds reads its lanes at, by the level it is kept under.
    fn read_at(overlay: &Entity<SettingsOverlay>, cx: &mut VisualTestContext) -> Vec<(String, String, Option<String>)> {
        overlay.read_with(cx, |this, cx| {
            this.lifecycles.editors.iter().map(|(key, (editor, _))| (key.clone(), editor.read(cx).subject().level.clone(), editor.read(cx).subject().workflow.clone())).collect()
        })
    }

    #[gpui::test]
    fn opening_the_page_with_all_picked_reads_the_lifecycle_lanes_at_the_default_level(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx);
        assert_eq!(read_at(&overlay, cx), [("default".to_string(), "default".to_string(), None)], "one editor, at the default level, on no workflow");
        assert!(cx.update(|window, cx| super::super::view::bounds_of(window, cx, Role::Region, "Lifecycle lanes").is_some()), "the lanes are drawn");
    }

    #[gpui::test]
    fn opening_the_page_with_a_project_picked_reads_the_lifecycle_lanes_at_the_projects_level(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx);
        cx.update(|_, cx| {
            overlay.update(cx, |this, cx| {
                this.scope.project = Some(("storefront".into(), "Storefront".into()));
                cx.notify();
            })
        });
        draw(cx);
        let read = read_at(&overlay, cx);
        assert!(read.contains(&("workspace:storefront".to_string(), "workspace:storefront".to_string(), None)), "the project's level is read: {read:?}");
        assert_eq!(read.len(), 2, "the default's editor is kept beside it, so a draft stays with its level");
    }
}
