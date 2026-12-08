//! A workflow's lanes on Settings › Workflows (`WorkspaceEditor`): the workflow as it runs at the level the picked row
//! sets, read from Fleet (`get_workflow_lanes`), under the line that says what an edit there changes. **A repository's
//! own copy is that repository's level; Armada's and Yours are the default's**, as Classic has had it since the tabs
//! went. What differs below a level and where Workspaces tie are Fleet's marks, which the canvas draws.
//!
//! The canvas, the draft laid over it and Publish are the `lanes_editor`'s: one for each row, kept here while Settings
//! is open, and this page answers its Fleet reads and saves through its own wire.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{div, prelude::*, px, AnyElement, App, Context, Entity, FocusHandle, Role, Subscription, Task, WeakEntity, Window};

use super::overlay::SettingsOverlay;
use super::view::{bone, ghost_with, ringed, small};
use super::workflow_detail::{wire_of, StepsRead};
use super::workflows::{Listed, Place};
use crate::labels::labelled;
use crate::lanes_editor::{EditorEvent, EditorWire, LanesEditor, Place as PublishedAt, Refused, Subject, Target};
use crate::look::{token, Look};

/// The default's level.
pub(super) const DEFAULT: &str = "default";

pub struct WorkflowLanes {
    /// The editor of each row, by its key: the draft stays with the row while Settings is open.
    editors: BTreeMap<String, Entity<LanesEditor>>,
    _subs: BTreeMap<String, Subscription>,
    /// The stop of "Add lifecycle", on the line that says what an edit changes.
    pub add: FocusHandle,
    /// The stop of "Add rule", beside it.
    pub add_rule: FocusHandle,
}

impl WorkflowLanes {
    pub fn new(cx: &mut App) -> Self {
        Self { editors: BTreeMap::new(), _subs: BTreeMap::new(), add: cx.focus_handle().tab_stop(true), add_rule: cx.focus_handle().tab_stop(true) }
    }

    /// Settings opened again: every row read afresh, except one that holds a draft.
    pub fn reopen(&mut self, cx: &App) {
        self.editors.retain(|_, editor| editor.read(cx).has_edits());
        let kept: Vec<String> = self.editors.keys().cloned().collect();
        self._subs.retain(|key, _| kept.contains(key));
    }
}

/// The level the picked row is read at, and the repository it is read for.
pub fn scope_of(one: &Listed) -> (String, String) {
    let scope = if one.place == Place::Repository { one.manifest.clone() } else { DEFAULT.to_string() };
    (scope, one.runs_in.clone().unwrap_or_else(|| one.manifest.clone()))
}

/// What an edit on the picked copy changes (`SAYS`). None for the default: the draft's question answers where it
/// applies.
pub fn says(scope: &str, repository: &str) -> Option<String> {
    (scope != DEFAULT).then(|| format!("Edits here change {repository} only"))
}

/// Armada's own workflow, and what runs in a repository that keeps no copy: an edit on it asks where it applies.
pub fn shipped(one: &Listed) -> bool {
    one.place == Place::Armada || one.runs_in.is_some()
}

/// The workflow a row draws, as the editor is told it, with the project it is offered: a project's own copy is
/// that project's, any other row is offered the project picked.
fn subject_of(one: &Listed, project: Option<(String, String)>) -> Subject {
    let (level, manifest) = scope_of(one);
    Subject { workflow: Some(one.id.clone()), level, repository: manifest.clone(), manifest, held_under: one.manifest.clone(), source: wire_of(one.place), shipped: shipped(one), project }
}

/// The editor's reads and saves, answered by Settings' own wire.
pub(super) struct SettingsWire(pub(super) WeakEntity<SettingsOverlay>);

/// The workflow a read is of. A subject with no workflow reads none of its definition or draft, and the editor asks for
/// none of them.
fn workflow_of<T>(at: &Subject) -> Result<String, Task<Result<T, Refused>>> {
    at.workflow.clone().ok_or_else(|| Task::ready(Err(Refused::said("No workflow"))))
}

impl SettingsWire {
    fn with<T: 'static>(&self, cx: &mut App, make: impl FnOnce(&mut SettingsOverlay, &mut Context<SettingsOverlay>) -> Task<Result<T, Refused>>) -> Task<Result<T, Refused>> {
        self.0.update(cx, make).unwrap_or_else(|_| Task::ready(Err(Refused::said("Settings closed"))))
    }
}

impl EditorWire for SettingsWire {
    fn lanes(&self, at: &Subject, cx: &mut App) -> Task<Result<ipc::JobLanesView, Refused>> {
        let at = at.clone();
        self.with(cx, move |this, cx| match &at.workflow {
            Some(workflow) => this.wire.workflow_lanes(workflow, &at.level, &at.manifest, cx),
            None => this.wire.lifecycle_lanes(&at.level, &at.manifest, cx),
        })
    }

    fn definition(&self, at: &Subject, cx: &mut App) -> Task<Result<ipc::WorkflowDefinition, Refused>> {
        let workflow = match workflow_of(at) {
            Ok(workflow) => workflow,
            Err(none) => return none,
        };
        let at = at.clone();
        self.with(cx, move |this, cx| this.wire.workflow_definition(&workflow, at.source, &at.held_under, cx))
    }

    fn armada_lanes(&self, at: &Subject, cx: &mut App) -> Task<Result<ipc::JobLanesView, Refused>> {
        let workflow = match workflow_of(at) {
            Ok(workflow) => workflow,
            Err(none) => return none,
        };
        let at = at.clone();
        self.with(cx, move |this, cx| this.wire.workflow_lanes(&workflow, DEFAULT, &at.manifest, cx))
    }

    fn armada_definition(&self, at: &Subject, cx: &mut App) -> Task<Result<ipc::WorkflowDefinition, Refused>> {
        let workflow = match workflow_of(at) {
            Ok(workflow) => workflow,
            Err(none) => return none,
        };
        let at = at.clone();
        self.with(cx, move |this, cx| this.wire.workflow_definition(&workflow, "armada", &at.held_under, cx))
    }

    fn base_definition(&self, at: &Subject, cx: &mut App) -> Task<Result<ipc::WorkflowDefinition, Refused>> {
        let workflow = match workflow_of(at) {
            Ok(workflow) => workflow,
            Err(none) => return none,
        };
        let (at, (source, project)) = (at.clone(), at.place());
        self.with(cx, move |this, cx| this.wire.workflow_base(&workflow, source, project.as_deref(), &at.held_under, cx))
    }

    fn workflow_draft(&self, at: &Subject, cx: &mut App) -> Task<Result<ipc::WorkflowDraft, Refused>> {
        let workflow = match workflow_of(at) {
            Ok(workflow) => workflow,
            Err(none) => return none,
        };
        let (at, (source, project)) = (at.clone(), at.place());
        self.with(cx, move |this, cx| this.wire.workflow_draft(&workflow, source, project.as_deref(), &at.held_under, cx))
    }

    fn put_workflow_draft(&self, manifest: &str, put: ipc::PutWorkflowDraft, cx: &mut App) -> Task<Result<ipc::WorkflowDraft, Refused>> {
        let manifest = manifest.to_string();
        self.with(cx, move |this, cx| this.wire.put_workflow_draft(&manifest, put, cx))
    }

    fn revert_workflow(&self, manifest: &str, revert: ipc::RevertWorkflow, cx: &mut App) -> Task<Result<ipc::WorkflowDraft, Refused>> {
        let manifest = manifest.to_string();
        self.with(cx, move |this, cx| this.wire.revert_workflow(&manifest, revert, cx))
    }

    fn discard_workflow_draft(&self, at: &Subject, cx: &mut App) -> Task<Result<ipc::WorkflowDraftDiscarded, Refused>> {
        let workflow = match workflow_of(at) {
            Ok(workflow) => workflow,
            Err(none) => return none,
        };
        let (at, (source, project)) = (at.clone(), at.place());
        self.with(cx, move |this, cx| this.wire.discard_workflow_draft(&workflow, source, project.as_deref(), &at.held_under, cx))
    }

    fn publish_workflow_draft(&self, manifest: &str, publish: ipc::PublishWorkflowDraft, cx: &mut App) -> Task<Result<ipc::WorkflowPublished, Refused>> {
        let manifest = manifest.to_string();
        self.with(cx, move |this, cx| this.wire.publish_workflow_draft(&manifest, publish, cx))
    }

    fn affected_jobs(&self, at: &Subject, place: &PublishedAt, cx: &mut App) -> Task<Result<ipc::AffectedJobs, Refused>> {
        let workflow = match workflow_of(at) {
            Ok(workflow) => workflow,
            Err(none) => return none,
        };
        let place = place.clone();
        self.with(cx, move |this, cx| this.wire.affected_jobs(&workflow, &place.source, place.project.as_deref(), &place.manifest, cx))
    }

    fn migrate_jobs(&self, manifest: &str, migrate: ipc::MigrateJobs, cx: &mut App) -> Task<Result<ipc::MigratedJobs, Refused>> {
        let manifest = manifest.to_string();
        self.with(cx, move |this, cx| this.wire.migrate_jobs(&manifest, migrate, cx))
    }

    fn lifecycles(&self, manifest: &str, cx: &mut App) -> Task<Result<ipc::RepositoryLifecycles, Refused>> {
        let manifest = manifest.to_string();
        self.with(cx, move |this, cx| this.wire.lifecycles(&manifest, cx))
    }

    fn lifecycle_rules(&self, manifest: &str, cx: &mut App) -> Task<Result<ipc::RepositoryLifecycleRules, Refused>> {
        let manifest = manifest.to_string();
        self.with(cx, move |this, cx| this.wire.lifecycle_rules(&manifest, cx))
    }

    fn autonomy_defaults(&self, manifest: &str, cx: &mut App) -> Task<Result<ipc::RepositoryAutonomy, Refused>> {
        let manifest = manifest.to_string();
        self.with(cx, move |this, cx| this.wire.autonomy_defaults(&manifest, cx))
    }

    fn watch_recipes(&self, cx: &mut App) -> Task<Result<ipc::WatchRecipeList, Refused>> {
        self.with(cx, move |this, cx| this.wire.watch_recipes(cx))
    }

    fn review_tools(&self, manifest: &str, cx: &mut App) -> Task<Result<ipc::ReviewTools, Refused>> {
        let manifest = manifest.to_string();
        self.with(cx, move |this, cx| this.wire.review_tools_resolved(&manifest, cx))
    }

    fn judge_types(&self, manifest: &str, cx: &mut App) -> Task<Result<Vec<ipc::JudgeType>, Refused>> {
        let manifest = manifest.to_string();
        self.with(cx, move |this, cx| {
            let project = this.scope.project.as_ref().map(|(id, _)| id.clone());
            this.wire.judge_types(&manifest, project.as_deref(), cx)
        })
    }

    fn files(&self, manifest: &str, query: &str, cx: &mut App) -> Task<Result<ipc::FilesFound, Refused>> {
        let (manifest, query) = (manifest.to_string(), query.to_string());
        self.with(cx, move |this, cx| this.wire.files_found(&manifest, &query, cx))
    }

    fn workflow_names(&self, cx: &mut App) -> Vec<(String, String)> {
        self.0.update(cx, |this, cx| this.wire.workflows(cx).unwrap_or_default().into_iter().map(|one| (one.id.as_str().to_string(), one.name)).collect()).unwrap_or_default()
    }

    fn piece_draft(&self, kind: ipc::LifecyclePieceKind, id: &str, scope: &ipc::PieceScope, cx: &mut App) -> Task<Result<ipc::PieceDraft, Refused>> {
        let (id, scope) = (id.to_string(), scope.clone());
        self.with(cx, move |this, cx| this.wire.piece_draft(kind, &id, &scope, cx))
    }

    fn put_piece_draft(&self, put: ipc::PutPieceDraft, cx: &mut App) -> Task<Result<ipc::PieceDraft, Refused>> {
        self.with(cx, move |this, cx| this.wire.put_piece_draft(put, cx))
    }

    fn discard_piece_draft(&self, kind: ipc::LifecyclePieceKind, id: &str, scope: &ipc::PieceScope, cx: &mut App) -> Task<Result<ipc::PieceDraftDiscarded, Refused>> {
        let (id, scope) = (id.to_string(), scope.clone());
        self.with(cx, move |this, cx| this.wire.discard_piece_draft(kind, &id, &scope, cx))
    }

    fn publish_piece_draft(&self, publish: ipc::PublishPieceDraft, cx: &mut App) -> Task<Result<ipc::PiecePublished, Refused>> {
        self.with(cx, move |this, cx| this.wire.publish_piece_draft(publish, cx))
    }

    fn delete_piece(&self, delete: ipc::DeleteLifecyclePiece, cx: &mut App) -> Task<Result<ipc::LifecyclePieceDeleted, Refused>> {
        self.with(cx, move |this, cx| this.wire.delete_lifecycle_piece(delete, cx))
    }
}

impl SettingsOverlay {
    /// The picked row's editor, made once for each row.
    pub(super) fn read_lanes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(one) = self.shown_workflows(cx).1 else { return };
        let key = one.key();
        let project = self.offered_project(&one);
        let changed = self.armada_changed(&one, cx);
        if let Some(editor) = self.lanes.editors.get(&key) {
            editor.update(cx, |editor, cx| {
                editor.offer_project(project, cx);
                editor.offer_armada_changed(changed, cx);
            });
            return;
        }
        let wire: Rc<dyn EditorWire> = Rc::new(SettingsWire(cx.entity().downgrade()));
        let subject = subject_of(&one, project);
        let editor = cx.new(|cx| LanesEditor::new(subject, wire, window, cx));
        editor.update(cx, |editor, cx| {
            editor.scrolls_in(self.workflows.detail.scroll.clone());
            editor.offer_armada_changed(changed, cx);
        });
        let row = one.clone();
        let sub = cx.subscribe_in(&editor, window, move |this, _, event: &EditorEvent, window, cx| this.editor_said(&row, event, window, cx));
        self.lanes.editors.insert(key.clone(), editor);
        self.lanes._subs.insert(key.clone(), sub);
        self.offer_step_warnings(&key, cx);
    }

    /// What Fleet warns of each step of the row's workflow, to its editor, once the steps are read.
    pub(super) fn offer_step_warnings(&self, key: &str, cx: &mut Context<Self>) {
        let (Some(editor), Some(StepsRead::Read(steps))) = (self.lanes.editors.get(key), self.workflows.detail.reads.get(key)) else { return };
        let warnings = steps.iter().filter_map(|step| step.warning.clone().map(|warning| (step.id.clone(), warning))).collect();
        editor.update(cx, |editor, cx| editor.offer_warnings(warnings, cx));
    }

    /// Whether Fleet says Armada changed this copy's workflow since it was copied, as its list row carries.
    fn armada_changed(&self, one: &Listed, cx: &Context<Self>) -> bool {
        if one.place == Place::Armada || one.runs_in.is_some() {
            return false;
        }
        let project = one.project.as_deref().filter(|_| one.place == Place::Project);
        self.workflows.detail.listed(self.wire.workflows(cx)).is_some_and(|rows| {
            rows.iter().any(|row| row.armada_changed && row.id.as_str() == one.id && row.manifest_id.as_str() == one.manifest && row.source == wire_of(one.place) && row.project.as_deref() == project)
        })
    }

    /// The project a row's editor is offered: the row's own where it is a project's copy, else the one picked.
    fn offered_project(&self, one: &Listed) -> Option<(String, String)> {
        match (one.place, &one.project) {
            (Place::Project, Some(id)) => Some((id.clone(), self.project_name(id))),
            _ => self.scope.project.clone(),
        }
    }

    /// What an editor told the page: shut Settings on an Esc it did not take, and after a Publish read what was
    /// written again, picking the copy it made.
    fn editor_said(&mut self, one: &Listed, event: &EditorEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            EditorEvent::Escaped => self.close(window, cx),
            // The agent's change is in the draft, or Fleet says it no longer waits: it is put aside either way.
            EditorEvent::AgentPut { change } => {
                let dismissed = self.wire.dismiss_change(*change, cx);
                cx.spawn(async move |_, _| {
                    let _ = dismissed.await;
                })
                .detach();
            }
            EditorEvent::Published { target } => {
                let copy = shipped(one).then(|| match target {
                    Target::Repository(manifest) => Listed { id: one.id.clone(), place: Place::Repository, manifest: manifest.clone(), runs_in: None, for_requests: one.for_requests.clone(), project: None },
                    Target::Project(id) => Listed { id: one.id.clone(), place: Place::Project, manifest: one.manifest.clone(), runs_in: None, for_requests: one.for_requests.clone(), project: Some(id.clone()) },
                    Target::EveryProject => Listed { id: one.id.clone(), place: Place::Yours, manifest: one.manifest.clone(), runs_in: None, for_requests: one.for_requests.clone(), project: None },
                });
                // The rows that read the same workflow read it again, and the page its steps and its list.
                let key = one.key();
                self.workflows.detail.versions_changed(&key);
                if let Some(copy) = &copy {
                    self.workflows.detail.versions_changed(&copy.key());
                }
                for (_, editor) in self.lanes.editors.iter().filter(|(row, _)| **row != key) {
                    editor.update(cx, |editor, cx| editor.reload(cx));
                }
                self.lifecycles.reload(None, cx);
                // The bar the keys were on is gone: they go to the canvas where the row stays, else to the pages.
                match (&copy, self.lanes.editors.get(&key)) {
                    (None, Some(editor)) => editor.update(cx, |editor, cx| editor.focus_canvas(window, cx)),
                    _ => window.focus(&self.side, cx),
                }
                self.read_steps(one.clone(), window, cx);
                self.read_list(copy.map(|copy| copy.key()), None, window, cx);
            }
        }
    }

    /// Every row's editor: what a Publish elsewhere changes in the rules they draw is read again.
    pub(super) fn lanes_editors(&self) -> Vec<Entity<LanesEditor>> {
        self.lanes.editors.values().cloned().collect()
    }

    /// The picked row's editor, which an agent's change lands in.
    pub(super) fn editor_of(&self, one: &Listed) -> Option<Entity<LanesEditor>> {
        self.lanes.editors.get(&one.key()).cloned()
    }

    /// The editor's stops: its bar and history where the draft has changes, then the canvas.
    pub(super) fn lanes_stops(&self, one: &Listed, cx: &App) -> Vec<FocusHandle> {
        self.lanes.editors.get(&one.key()).map(|editor| editor.read(cx).stops()).unwrap_or_default()
    }

    /// Whether the canvas of the picked row holds the keys.
    pub(super) fn canvas_keyed(&self, window: &Window, cx: &App) -> bool {
        self.lanes.editors.values().any(|editor| editor.read(cx).canvas_focused(window))
    }

    /// The keys the editor takes ahead of the page's: ⌘Z, Enter and Space on its bar, Esc on its history; Tab, Enter
    /// and Esc in the fields it opened on the canvas. Never from another text field.
    pub(super) fn lanes_key(&mut self, key: &gpui::Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (_, Some(one)) = self.shown_workflows(cx) else { return false };
        let Some(editor) = self.editor_of(&one) else { return false };
        if editor.read(cx).typing(window, cx) {
            return editor.update(cx, |editor, cx| editor.field_key(key, window, cx));
        }
        if self.in_text(window) {
            return false;
        }
        editor.update(cx, |editor, cx| editor.key(key, window, cx))
    }

    /// Settings › Workflows with a workflow picked and the rule `id` open as a sentence in its editor: the workflow the page has
    /// picked, else its first.
    pub(super) fn open_rule_in_editor(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = super::entries::ENTRIES.iter().find(|one| matches!(one.body, super::entries::Body::Workflows)) else { return };
        self.picked = entry.id;
        let (rows, picked) = self.shown_workflows(cx);
        if let Some(key) = picked.map(|one| one.key()).or_else(|| rows.first().map(|(one, _)| one.key())) {
            self.pick_workflow(&key, window, cx);
        }
        self.read_lanes(window, cx);
        if let (_, Some(one)) = self.shown_workflows(cx) {
            if let Some(editor) = self.editor_of(&one) {
                editor.update(cx, |editor, cx| editor.open_rule_when_read(id, cx));
            }
        }
        window.focus(&self.side, cx);
        cx.notify();
    }

    /// "Add rule" opens an empty sentence on the picked row's canvas, which stays out of the draft until it has a moment and an act.
    pub(super) fn add_rule(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (_, Some(one)) = self.shown_workflows(cx) else { return };
        if let Some(editor) = self.editor_of(&one) {
            editor.update(cx, |editor, cx| editor.add_rule(window, cx));
        }
    }

    /// "Add lifecycle" opens the kind menu on the picked row's canvas; the keys go back to the button on Esc.
    pub(super) fn add_lifecycle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (_, Some(one)) = self.shown_workflows(cx) else { return };
        let opener = self.lanes.add.clone();
        if let Some(editor) = self.editor_of(&one) {
            editor.update(cx, |editor, cx| editor.add_lifecycle(opener, window, cx));
        }
    }

    /// The line saying what an edit changes and the buttons that add a rule and a lifecycle, then what stands over the canvas
    /// (the box that asks an agent), then the editor: its draft bar over the canvas, placeholder shapes while the
    /// lanes are read, and what Fleet said where it refused the level.
    pub(super) fn render_lanes(&self, one: &Listed, above: Option<AnyElement>, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let (scope, manifest) = scope_of(one);
        let repository = self.wire.repositories(cx).unwrap_or_default().into_iter().find(|(id, _, _)| *id == scope).map_or(manifest, |(_, name, _)| name);
        let said = match (one.place, &one.project) {
            (Place::Project, Some(id)) => Some(format!("Edits here change {} only", self.project_name(id))),
            _ => says(&scope, &repository),
        };
        let add = ringed(look, ghost_with(look, "workflow-add-lifecycle", Some("plus"), "Add lifecycle", false), &self.lanes.add, window)
            .track_focus(&self.lanes.add)
            .on_click(cx.listener(|this, _, window, cx| this.add_lifecycle(window, cx)));
        let rule = ringed(look, ghost_with(look, "workflow-add-rule", Some("plus"), "Add rule", false), &self.lanes.add_rule, window)
            .track_focus(&self.lanes.add_rule)
            .on_click(cx.listener(|this, _, window, cx| this.add_rule(window, cx)));
        let line = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(look.length(token::SPACE_3))
            .gap_y(look.length(token::SPACE_1))
            .min_w_0()
            .child(match said {
                Some(said) => labelled(small(look, said.clone(), look.color(token::FG_MUTED)).id("workflow-lanes-says").flex_auto().min_w_0().px(look.length(token::SPACE_3)), Role::Label, said).into_any_element(),
                None => div().flex_auto().into_any_element(),
            })
            .child(labelled(rule, Role::Button, "Add rule"))
            .child(labelled(add, Role::Button, "Add lifecycle"));
        let body = match self.lanes.editors.get(&one.key()) {
            None => bone(look, px(0.), look.length(token::SPACE_12) * 11.).w_full().into_any_element(),
            Some(editor) => editor.clone().into_any_element(),
        };
        labelled(div().id("workflow-lanes").flex().flex_col().gap(look.length(token::SPACE_3)).min_w_0().child(line).children(above).child(body), Role::Region, "Workflow").into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(place: Place, manifest: &str, runs_in: Option<&str>) -> Listed {
        Listed { id: "feature".into(), place, manifest: manifest.into(), runs_in: runs_in.map(String::from), for_requests: None, project: None }
    }

    #[test]
    fn a_repository_own_copy_is_read_at_its_level_and_every_other_row_at_the_default() {
        assert_eq!(scope_of(&row(Place::Repository, "api", None)), ("api".to_string(), "api".to_string()));
        assert_eq!(scope_of(&row(Place::Armada, "armada", Some("api"))), ("default".to_string(), "api".to_string()));
        assert_eq!(scope_of(&row(Place::Yours, "armada", None)), ("default".to_string(), "armada".to_string()));
        assert_eq!(says("api", "api").as_deref(), Some("Edits here change api only"));
        assert_eq!(says("default", "api"), None);
    }

    #[test]
    fn an_edit_asks_where_it_applies_on_armadas_own_and_on_what_runs_in_a_repository_that_keeps_no_copy() {
        assert!(shipped(&row(Place::Armada, "armada", None)));
        assert!(shipped(&row(Place::Yours, "armada", Some("api"))));
        assert!(!shipped(&row(Place::Yours, "armada", None)));
        assert!(!shipped(&row(Place::Repository, "api", None)));
        let own = subject_of(&row(Place::Repository, "api", None), None);
        assert_eq!(own.own_target(), Some(Target::Repository("api".into())));
        assert_eq!(subject_of(&row(Place::Yours, "armada", None), None).own_target(), Some(Target::EveryProject));
        let project = Some(("armada".to_string(), "Armada".to_string()));
        assert_eq!(subject_of(&Listed { project: Some("armada".into()), ..row(Place::Project, "armada", None) }, project).own_target(), Some(Target::Project("armada".into())));
        let kept = subject_of(&row(Place::Armada, "armada", Some("api")), None);
        assert_eq!((kept.own_target(), kept.repository.as_str()), (None, "api"));
    }
}
