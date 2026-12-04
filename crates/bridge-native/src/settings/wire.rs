//! Settings' routes, each a request off the main thread on the port the Fleet connection read, or answered at
//! once by the walk's and the tests' mock. `crates/ipc/operations/get_settings.toml`, `save_settings.toml`,
//! `get_values.toml` and `edit_project.toml`.

use std::collections::BTreeMap;

use gpui::{App, AppContext, Entity, Task, Window};
use ipc::{EditProject, Projects, ResolvedValues, SaveSettings, SettingValue, SettingsList, ValuesSet};
use serde::de::DeserializeOwned;

use super::mock::MockFleet;
use crate::refusal::Refusal;
use crate::fleet::FleetConnection;

/// Why a save did not take: Fleet's own sentence, and the key it named where it named one
/// (`fleet.unacceptable_settings` carries it in `fields.key`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub key: Option<String>,
    pub said: String,
    /// Fleet's code for it, where Fleet answered with one, such as `fleet.workflow_exists`.
    pub code: Option<String>,
    /// The call Fleet answered outside 2xx, for the failure toast; none where it never reached Fleet or came from a mock.
    pub refusal: Option<Refusal>,
}

impl Refused {
    pub fn said(said: impl Into<String>) -> Refused {
        Refused { key: None, said: said.into(), code: None, refusal: None }
    }

    pub fn is(&self, code: &str) -> bool {
        self.code.as_deref() == Some(code)
    }

    /// Raise it: the failure toast under `what` where Fleet refused the call, else Fleet's or the mock's sentence alone.
    pub fn tell(&self, what: impl Into<String>, cx: &mut App) {
        match &self.refusal {
            Some(refusal) => crate::toasts::tell_refused(what, refusal.clone(), cx),
            None => crate::toasts::tell(self.said.clone(), cx),
        }
    }
}

/// What a preference is saved as: a word or the text a page wrote, or a switch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Put {
    Text(String),
    Switch(bool),
}

pub enum Wire {
    Live(Entity<FleetConnection>),
    Mock(Box<MockFleet>),
}

pub(crate) enum Ask {
    Get(String),
    Post(String, String),
    /// A POST to a route that answers only once its work is done, waiting this long for it.
    PostWaiting(String, String, std::time::Duration),
    Put(String, String),
    Delete(String),
}

pub(crate) fn request<T: DeserializeOwned + Send + 'static>(port: u16, ask: Ask, what: &'static str, cx: &App) -> Task<Result<T, Refused>> {
    cx.background_spawn(async move {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| Refused::said(why.to_string()))?;
        let (method, route, sent) = match &ask {
            Ask::Get(path) => ("GET", path.clone(), None),
            Ask::Post(path, body) | Ask::PostWaiting(path, body, _) => ("POST", path.clone(), Some(body.len())),
            Ask::Put(path, body) => ("PUT", path.clone(), Some(body.len())),
            Ask::Delete(path) => ("DELETE", path.clone(), None),
        };
        let (status, bytes) = match ask {
            Ask::Get(path) => runtime.block_on(crate::transport::get(port, &path)),
            Ask::Post(path, body) => runtime.block_on(crate::transport::post(port, &path, body)),
            Ask::PostWaiting(path, body, patience) => runtime.block_on(crate::transport::post_waiting(port, &path, body, patience)),
            Ask::Put(path, body) => runtime.block_on(crate::transport::put(port, &path, body)),
            Ask::Delete(path) => runtime.block_on(crate::transport::delete(port, &path)),
        }
        .map_err(Refused::said)?;
        if !(200..300).contains(&status) {
            let key = match ipc::decode::<ipc::WireError>("WireError", &bytes) {
                Ok(error) => match error.fields.get("key") {
                    Some(ipc::WireValue::Str(key)) => Some(key.clone()),
                    _ => None,
                },
                Err(_) => None,
            };
            let refusal = Refusal::read(method, route, status, &bytes);
            let refusal = match sent {
                Some(size) => refusal.sent(size),
                None => refusal,
            };
            let said = refusal.said.clone().unwrap_or_else(|| format!("Fleet answered {status}"));
            return Err(Refused { key, said, code: refusal.code.clone(), refusal: Some(refusal) });
        }
        ipc::decode::<T>(what, &bytes).map_err(|why| Refused::said(why.to_string()))
    })
}

pub(crate) fn body(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// A route under the Manifest it acts in (`?manifest_id=`, as Classic's `manifestNamed` adds it).
pub(crate) fn scoped(route: &str, manifest: &str) -> String {
    let join = if route.contains('?') { '&' } else { '?' };
    format!("{route}{join}manifest_id={}", crate::link::percent_encoded(manifest))
}

/// A workflow draft's query: its id and place, and the project where the place is one.
fn draft_query(id: &str, source: &str, project: Option<&str>) -> String {
    let project = project.map(|project| format!("&project={}", crate::link::percent_encoded(project))).unwrap_or_default();
    format!("workflow_id={}&source={}{project}", crate::link::percent_encoded(id), crate::link::percent_encoded(source))
}

/// A piece draft's query: its kind and id, and the scope's id as `within` where it is one workflow's, none for everywhere.
fn piece_query(kind: ipc::LifecyclePieceKind, id: &str, scope: &ipc::PieceScope) -> String {
    let within = match scope {
        ipc::PieceScope::Within { id } => format!("&within={}", crate::link::percent_encoded(id)),
        ipc::PieceScope::Everywhere => String::new(),
    };
    format!("kind={}&id={}{within}", kind.as_wire(), crate::link::percent_encoded(id))
}

pub(crate) fn unreachable<T: Send + 'static>() -> Task<Result<T, Refused>> {
    Task::ready(Err(Refused::said("Fleet is not connected")))
}

impl Wire {
    fn port(&self, cx: &App) -> Option<u16> {
        match self {
            Wire::Live(fleet) => fleet.read(cx).held().port(),
            Wire::Mock(_) => None,
        }
    }

    /// Whether a change can be sent: a live Fleet that answers, or the mock, which always does.
    pub fn live(&self, cx: &App) -> bool {
        match self {
            Wire::Live(fleet) => fleet.read(cx).held().port().is_some(),
            Wire::Mock(mock) => mock.connected,
        }
    }

    /// `GET /settings`.
    pub fn settings(&mut self, cx: &App) -> Task<Result<SettingsList, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.settings());
        }
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get("/settings".into()), "SettingsList", cx))
    }

    /// `POST /settings/save`: each change set, or removed where it is `None`. Fleet answers with the whole list.
    pub fn save(&mut self, changes: BTreeMap<String, Option<SettingValue>>, cx: &App) -> Task<Result<SettingsList, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.save(&changes));
        }
        let said = body(&SaveSettings { changes });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/settings/save".into(), said), "SettingsList", cx))
    }

    /// What Fleet runs, every repository's, as the connection last read `GET /workflows`; `None` before it has.
    pub fn workflows(&self, cx: &App) -> Option<Vec<ipc::WorkflowSummary>> {
        match self {
            Wire::Live(fleet) => fleet.read(cx).held().workflows.clone(),
            Wire::Mock(mock) => Some(mock.workflows.clone()),
        }
    }

    /// `GET /workflows`, read again after an act changed what Fleet holds.
    pub fn list_workflows(&mut self, cx: &App) -> Task<Result<Vec<ipc::WorkflowSummary>, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(if mock.connected { Ok(mock.workflows.clone()) } else { Err(Refused::said("Fleet is not connected")) });
        }
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get("/workflows".into()), "workflows", cx))
    }

    /// `GET /workflows/steps`: one definition step by step, from the place named (`armada`, `kit`, `repository`).
    pub fn workflow_steps(&mut self, id: &str, source: &str, manifest: &str, cx: &App) -> Task<Result<ipc::WorkflowSteps, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.workflow_steps(id, source, manifest));
        }
        let path = scoped(&format!("/workflows/steps?workflow_id={}&source={}", crate::link::percent_encoded(id), crate::link::percent_encoded(source)), manifest);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "WorkflowSteps", cx))
    }

    /// `GET /workflows/lanes`: one workflow's lanes at a level, as its editor draws them (`get_workflow_lanes`).
    pub fn workflow_lanes(&mut self, workflow: &str, scope: &str, manifest: &str, cx: &App) -> Task<Result<ipc::JobLanesView, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.workflow_lanes(workflow, scope));
        }
        let path = scoped(&format!("/workflows/lanes?workflow={}&scope={}", crate::link::percent_encoded(workflow), crate::link::percent_encoded(scope)), manifest);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "JobLanesView", cx))
    }

    /// `GET /lifecycles/lanes`: the lanes at a level with no workflow lane, holding only the rules that run on every Job, with a
    /// workflow or without. A Manifest id left empty is the repository Fleet serves first.
    pub fn lifecycle_lanes(&mut self, scope: &str, manifest: &str, cx: &App) -> Task<Result<ipc::JobLanesView, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.lifecycle_lanes(scope));
        }
        let route = format!("/lifecycles/lanes?scope={}", crate::link::percent_encoded(scope));
        let path = if manifest.is_empty() { route } else { scoped(&route, manifest) };
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "JobLanesView", cx))
    }

    /// `GET /workflows/definition`: the file's text, as `save_workflow` takes it back.
    pub fn workflow_definition(&mut self, id: &str, source: &str, manifest: &str, cx: &App) -> Task<Result<ipc::WorkflowDefinition, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.workflow_definition(id, source, manifest));
        }
        let path = scoped(&format!("/workflows/definition?workflow_id={}&source={}", crate::link::percent_encoded(id), crate::link::percent_encoded(source)), manifest);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "WorkflowDefinition", cx))
    }

    /// `GET /workflows/versions`: the versions a workflow has had in one place, newest first; none where nothing was published.
    pub fn workflow_versions(&mut self, id: &str, source: &str, project: Option<&str>, manifest: &str, cx: &App) -> Task<Result<ipc::WorkflowVersions, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.workflow_versions(id, source, project, manifest));
        }
        let path = scoped(&format!("/workflows/versions?{}", draft_query(id, source, project)), manifest);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "WorkflowVersions", cx))
    }

    /// `POST /workflows/revert`: a version's text put in the draft as a change of his. Nothing is published.
    pub fn revert_workflow(&mut self, manifest: &str, revert: ipc::RevertWorkflow, cx: &App) -> Task<Result<ipc::WorkflowDraft, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.revert_workflow(manifest, revert));
        }
        let (path, said) = (scoped("/workflows/revert", manifest), body(&revert));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "WorkflowDraft", cx))
    }

    /// `GET /workflows/definition` with `source=base`: the text the copy at `of` (`kit`, `repository` or `project`) began from;
    /// `fleet.workflow_base_none` where it has no base.
    pub fn workflow_base(&mut self, id: &str, of: &str, project: Option<&str>, manifest: &str, cx: &App) -> Task<Result<ipc::WorkflowDefinition, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.workflow_base(id, of, project, manifest));
        }
        let query = format!("{}&of={}", draft_query(id, "base", project), crate::link::percent_encoded(of));
        let path = scoped(&format!("/workflows/definition?{query}"), manifest);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "WorkflowDefinition", cx))
    }

    /// `POST /workflows/save` under a Manifest.
    pub fn save_workflow(&mut self, manifest: &str, save: ipc::SaveWorkflow, cx: &App) -> Task<Result<ipc::WorkflowSaved, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.save_workflow(manifest, save));
        }
        let (path, said) = (scoped("/workflows/save", manifest), body(&save));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "WorkflowSaved", cx))
    }

    /// `POST /workflows/reset`: a copy rewritten with Armada's definition of the same id.
    pub fn reset_workflow(&mut self, manifest: &str, copy: ipc::WorkflowCopy, cx: &App) -> Task<Result<ipc::WorkflowSaved, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.reset_workflow(manifest, copy));
        }
        let (path, said) = (scoped("/workflows/reset", manifest), body(&copy));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "WorkflowSaved", cx))
    }

    /// `POST /workflows/delete`: a repository's or Yours copy removed.
    pub fn delete_workflow(&mut self, manifest: &str, copy: ipc::WorkflowCopy, cx: &App) -> Task<Result<ipc::WorkflowCopyDeleted, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.delete_workflow(manifest, copy));
        }
        let (path, said) = (scoped("/workflows/delete", manifest), body(&copy));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "WorkflowCopyDeleted", cx))
    }

    /// `POST /workflows/propose`: a Job on Armada's own repository that lands a definition.
    pub fn propose_workflow(&mut self, proposing: ipc::ProposeToArmada, cx: &App) -> Task<Result<ipc::ArmadaProposed, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.propose_workflow(proposing));
        }
        let said = body(&proposing);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/workflows/propose".into(), said), "ArmadaProposed", cx))
    }

    /// `GET /workflows/changes`: the open changes to one workflow in one place, drafting, ready, failed or cannot.
    pub fn workflow_changes(&mut self, id: &str, source: &str, manifest: &str, cx: &App) -> Task<Result<ipc::WorkflowChanges, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.workflow_changes(id, source, manifest));
        }
        let path = scoped(&format!("/workflows/changes?workflow_id={}&source={}", crate::link::percent_encoded(id), crate::link::percent_encoded(source)), manifest);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "WorkflowChanges", cx))
    }

    /// `POST /workflows/changes/ask`: an agent drafts a change in his words; nothing is saved.
    pub fn ask_change(&mut self, manifest: &str, asking: ipc::AskWorkflowChange, cx: &App) -> Task<Result<ipc::WorkflowChange, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.ask_change(manifest, asking));
        }
        let (path, said) = (scoped("/workflows/changes/ask", manifest), body(&asking));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "WorkflowChange", cx))
    }

    /// `POST /workflows/changes/approve`: a ready change written to its file.
    pub fn approve_change(&mut self, change: i64, cx: &App) -> Task<Result<ipc::WorkflowChangeApproved, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.approve_change(change));
        }
        let said = body(&ipc::WorkflowChangeRef { change });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/workflows/changes/approve".into(), said), "WorkflowChangeApproved", cx))
    }

    /// `POST /workflows/changes/dismiss`.
    pub fn dismiss_change(&mut self, change: i64, cx: &App) -> Task<Result<ipc::WorkflowChange, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.dismiss_change(change));
        }
        let said = body(&ipc::WorkflowChangeRef { change });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/workflows/changes/dismiss".into(), said), "WorkflowChange", cx))
    }

    /// `POST /workflows/changes/send_back`: drafted again with his notes.
    pub fn send_back_change(&mut self, back: ipc::SendBackWorkflowChange, cx: &App) -> Task<Result<ipc::WorkflowChange, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.send_back_change(back));
        }
        let said = body(&back);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/workflows/changes/send_back".into(), said), "WorkflowChange", cx))
    }

    /// `POST /workflows/changes/build`: a Job on Armada's repository that builds what a `cannot` change lacks.
    pub fn build_support(&mut self, change: i64, cx: &App) -> Task<Result<ipc::WorkflowSupportBuilding, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.build_support(change));
        }
        let said = body(&ipc::WorkflowChangeRef { change });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/workflows/changes/build".into(), said), "WorkflowSupportBuilding", cx))
    }

    /// `GET /lifecycles`: the lifecycles that apply to one repository, and where each was kept.
    pub fn lifecycles(&mut self, manifest: &str, cx: &App) -> Task<Result<ipc::RepositoryLifecycles, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.lifecycles(manifest));
        }
        let path = scoped("/lifecycles", manifest);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "RepositoryLifecycles", cx))
    }

    /// `GET /lifecycles/rules`: the rules that apply to one repository, and where each was kept.
    pub fn lifecycle_rules(&mut self, manifest: &str, cx: &App) -> Task<Result<ipc::RepositoryLifecycleRules, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.lifecycle_rules(manifest));
        }
        let path = scoped("/lifecycles/rules", manifest);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "RepositoryLifecycleRules", cx))
    }

    /// `GET /autonomy`: Armada's default autonomy for each kind of act, and each layer that sets some for one repository.
    pub fn autonomy_defaults(&mut self, manifest: &str, cx: &App) -> Task<Result<ipc::RepositoryAutonomy, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.autonomy_defaults(manifest));
        }
        let path = scoped("/autonomy", manifest);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "RepositoryAutonomy", cx))
    }

    /// `GET /watches/recipes`: the recipes a watch may start from.
    pub fn watch_recipes(&mut self, cx: &App) -> Task<Result<ipc::WatchRecipeList, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.watch_recipes());
        }
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get("/watches/recipes".into()), "WatchRecipeList", cx))
    }

    /// `POST /lifecycles/pieces/delete`.
    pub fn delete_lifecycle_piece(&mut self, delete: ipc::DeleteLifecyclePiece, cx: &App) -> Task<Result<ipc::LifecyclePieceDeleted, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.delete_lifecycle_piece(delete));
        }
        let said = body(&delete);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/lifecycles/pieces/delete".into(), said), "LifecyclePieceDeleted", cx))
    }

    /// `GET /workflows/draft`: the draft kept for a workflow in a place; `fleet.workflow_draft_none` where none is.
    pub fn workflow_draft(&mut self, id: &str, source: &str, project: Option<&str>, manifest: &str, cx: &App) -> Task<Result<ipc::WorkflowDraft, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.workflow_draft(id, source, project, manifest));
        }
        let path = scoped(&format!("/workflows/draft?{}", draft_query(id, source, project)), manifest);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "WorkflowDraft", cx))
    }

    /// `PUT /workflows/draft`: the draft text as it is now.
    pub fn put_workflow_draft(&mut self, manifest: &str, put: ipc::PutWorkflowDraft, cx: &App) -> Task<Result<ipc::WorkflowDraft, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.put_workflow_draft(manifest, put));
        }
        let (path, said) = (scoped("/workflows/draft", manifest), body(&put));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Put(path, said), "WorkflowDraft", cx))
    }

    /// `DELETE /workflows/draft`.
    pub fn discard_workflow_draft(&mut self, id: &str, source: &str, project: Option<&str>, manifest: &str, cx: &App) -> Task<Result<ipc::WorkflowDraftDiscarded, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.discard_workflow_draft(id, source, project, manifest));
        }
        let path = scoped(&format!("/workflows/draft?{}", draft_query(id, source, project)), manifest);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Delete(path), "WorkflowDraftDiscarded", cx))
    }

    /// `POST /workflows/draft/publish`: the draft written where it applies.
    pub fn publish_workflow_draft(&mut self, manifest: &str, publish: ipc::PublishWorkflowDraft, cx: &App) -> Task<Result<ipc::WorkflowPublished, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.publish_workflow_draft(manifest, publish));
        }
        let (path, said) = (scoped("/workflows/draft/publish", manifest), body(&publish));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "WorkflowPublished", cx))
    }

    /// `GET /workflows/affected`: the live Jobs a publish at this place would pin. `manifest_id` goes only for the repository's own.
    pub fn affected_jobs(&mut self, id: &str, source: &str, project: Option<&str>, manifest: &str, cx: &App) -> Task<Result<ipc::AffectedJobs, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.affected_jobs(id, source, project, manifest));
        }
        let route = format!("/workflows/affected?{}", draft_query(id, source, project));
        let path = if source == "repository" { scoped(&route, manifest) } else { route };
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "AffectedJobs", cx))
    }

    /// `POST /workflows/migrate`: the Jobs he picked, moved to the published version. Always answered, with a result for each.
    pub fn migrate_jobs(&mut self, manifest: &str, migrate: ipc::MigrateJobs, cx: &App) -> Task<Result<ipc::MigratedJobs, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.migrate_jobs(migrate));
        }
        let (path, said) = (scoped("/workflows/migrate", manifest), body(&migrate));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "MigratedJobs", cx))
    }

    /// `GET /lifecycles/pieces/draft`: the draft kept for a piece at a scope; `fleet.piece_draft_none` where none is.
    pub fn piece_draft(&mut self, kind: ipc::LifecyclePieceKind, id: &str, scope: &ipc::PieceScope, cx: &App) -> Task<Result<ipc::PieceDraft, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.piece_draft(kind, id, scope));
        }
        let path = format!("/lifecycles/pieces/draft?{}", piece_query(kind, id, scope));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "PieceDraft", cx))
    }

    /// `PUT /lifecycles/pieces/draft`.
    pub fn put_piece_draft(&mut self, put: ipc::PutPieceDraft, cx: &App) -> Task<Result<ipc::PieceDraft, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.put_piece_draft(put));
        }
        let said = body(&put);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Put("/lifecycles/pieces/draft".into(), said), "PieceDraft", cx))
    }

    /// `DELETE /lifecycles/pieces/draft`.
    pub fn discard_piece_draft(&mut self, kind: ipc::LifecyclePieceKind, id: &str, scope: &ipc::PieceScope, cx: &App) -> Task<Result<ipc::PieceDraftDiscarded, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.discard_piece_draft(kind, id, scope));
        }
        let path = format!("/lifecycles/pieces/draft?{}", piece_query(kind, id, scope));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Delete(path), "PieceDraftDiscarded", cx))
    }

    /// `POST /lifecycles/pieces/draft/publish`.
    pub fn publish_piece_draft(&mut self, publish: ipc::PublishPieceDraft, cx: &App) -> Task<Result<ipc::PiecePublished, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.publish_piece_draft(publish));
        }
        let said = body(&publish);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/lifecycles/pieces/draft/publish".into(), said), "PiecePublished", cx))
    }

    /// `GET /models`: the models the harness offers, and the model a run that names none is given.
    pub fn models(&mut self, cx: &App) -> Task<Result<ipc::ModelChoices, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(if mock.connected { Ok(mock.models.clone()) } else { Err(Refused::said("Fleet is not connected")) });
        }
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get("/models".into()), "ModelChoices", cx))
    }

    /// `POST /phone {on: true}` on Fleet's socket: the Gateway starts now and at every start after.
    pub fn phone_on(&mut self, cx: &App) -> Task<Result<ipc::PhoneGateway, Refused>> {
        if let Wire::Mock(mock) = self {
            mock.gateway.running = true;
            return Task::ready(Ok(ipc::PhoneGateway { on: true, port: 8443, listening: true, why: None }));
        }
        let said = body(&ipc::SetPhoneGateway { on: true });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/phone".into(), said), "PhoneGateway", cx))
    }

    /// `GET /admin/setup` on the Phone Gateway, which runs whether or not Fleet answers.
    pub fn gateway_setup(&mut self, cx: &App) -> Task<Result<ipc::GatewaySetup, String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.read_setup()),
            Wire::Live(_) => super::gateway::setup(cx),
        }
    }

    pub fn gateway_macs(&mut self, cx: &App) -> Task<Result<Vec<ipc::Mac>, String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.read_macs()),
            Wire::Live(_) => super::gateway::macs(cx),
        }
    }

    pub fn gateway_found(&mut self, cx: &App) -> Task<Result<ipc::VouchedMacs, String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.read_found()),
            Wire::Live(_) => super::gateway::found(cx),
        }
    }

    pub fn pair_ask(&mut self, tunnel: String, cx: &App) -> Task<Result<ipc::Mac, String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.pair_ask(&tunnel)),
            Wire::Live(_) => super::gateway::pair_ask(tunnel, cx),
        }
    }

    pub fn pair_vouched(&mut self, store: String, device: String, cx: &App) -> Task<Result<ipc::Mac, String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.pair_vouched(&ipc::PairVouchedMac { store, device })),
            Wire::Live(_) => super::gateway::pair_vouched(store, device, cx),
        }
    }

    pub fn pair_start(&mut self, cx: &App) -> Task<Result<ipc::MacPairLink, String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.pair_start()),
            Wire::Live(_) => super::gateway::pair_start(cx),
        }
    }

    pub fn pair_claim(&mut self, link: String, cx: &App) -> Task<Result<ipc::Mac, String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.pair_claim(&link)),
            Wire::Live(_) => super::gateway::pair_claim(link, cx),
        }
    }

    pub fn pair_confirm(&mut self, mac: String, cx: &App) -> Task<Result<ipc::Mac, String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.pair_confirm(&mac)),
            Wire::Live(_) => super::gateway::pair_confirm(mac, cx),
        }
    }

    pub fn phone_start(&mut self, cx: &App) -> Task<Result<super::gateway::PhoneCode, String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.phone_start()),
            Wire::Live(_) => super::gateway::phone_start(cx),
        }
    }

    pub fn phone_pending(&mut self, cx: &App) -> Task<Result<Vec<super::gateway::PhoneClaim>, String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.phone_pending()),
            Wire::Live(_) => super::gateway::phone_pending(cx),
        }
    }

    pub fn phone_confirm(&mut self, code: String, cx: &App) -> Task<Result<ipc::PairedPhone, String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.phone_confirm(&code)),
            Wire::Live(_) => super::gateway::phone_confirm(code, cx),
        }
    }

    pub fn phone_decline(&mut self, code: String, cx: &App) -> Task<Result<(), String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.phone_decline(&code)),
            Wire::Live(_) => super::gateway::phone_decline(code, cx),
        }
    }

    pub fn forget_mac(&mut self, mac: String, cx: &App) -> Task<Result<(), String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.forget(&mac)),
            Wire::Live(_) => super::gateway::forget(mac, cx),
        }
    }

    /// `POST /macs/update` on Fleet's socket, which the Gateway does not carry: 202 says the restart has begun.
    pub fn update_mac(&mut self, asked: ipc::UpdateMac, cx: &App) -> Task<Result<ipc::FleetBuildChanging, String>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.gateway.update(&asked));
        }
        let said = body(&asked);
        let sent = self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/macs/update".into(), said), "FleetBuildChanging", cx));
        cx.background_spawn(async move { sent.await.map_err(|refused| refused.said) })
    }

    pub fn gateway_phones(&mut self, cx: &App) -> Task<Result<Vec<ipc::PairedPhone>, String>> {
        match self {
            Wire::Mock(mock) => Task::ready(if mock.gateway.running { Ok(mock.gateway.phones.clone()) } else { Err(super::gateway::NOT_RUNNING.into()) }),
            Wire::Live(_) => super::gateway::devices(cx),
        }
    }

    pub fn start_tunnel(&mut self, cx: &App) -> Task<Result<super::gateway::Tunnel, String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.start()),
            Wire::Live(_) => super::gateway::start(cx),
        }
    }

    pub fn gateway_unpair(&mut self, id: String, cx: &App) -> Task<Result<(), String>> {
        match self {
            Wire::Mock(mock) => Task::ready(mock.gateway.unpair(&id)),
            Wire::Live(_) => super::gateway::unpair(id, cx),
        }
    }

    /// Opens a page in his browser; the mock keeps it instead.
    pub fn open_link(&mut self, address: &str, cx: &mut App) {
        match self {
            Wire::Mock(mock) => mock.handed.push(address.to_string()),
            Wire::Live(_) => cx.open_url(address),
        }
    }

    /// Puts words on his clipboard; the mock keeps them instead.
    pub fn copy(&mut self, words: &str, cx: &mut App) {
        match self {
            Wire::Mock(mock) => mock.handed.push(words.to_string()),
            Wire::Live(_) => cx.write_to_clipboard(gpui::ClipboardItem::new_string(words.to_string())),
        }
    }

    /// The project a Job was started for, by id and name, as Fleet holds its record. None for a Job started for
    /// none, or one Fleet does not list.
    pub fn project_of_job(&self, job: &str, cx: &App) -> Option<(String, String)> {
        match self {
            Wire::Live(fleet) => {
                let held = fleet.read(cx).held();
                let id = held.jobs.iter().find(|one| one.id.as_str() == job)?.hosted.as_ref()?.project.clone()?;
                let name = held.projects.as_ref().and_then(|all| all.projects.iter().find(|one| one.id == id)).map_or_else(|| id.clone(), |one| one.name.clone());
                Some((id, name))
            }
            Wire::Mock(mock) => {
                let id = mock.job_projects.iter().find(|(one, _)| *one == job)?.1;
                let name = mock.projects.projects.iter().find(|one| one.id == id).map_or_else(|| id.to_string(), |one| one.name.clone());
                Some((id.to_string(), name))
            }
        }
    }

    /// The repositories Fleet serves, by Manifest id, name and whether its armada.yml turns connectors off.
    pub fn repositories(&self, cx: &App) -> Option<Vec<(String, String, bool)>> {
        let held = match self {
            Wire::Live(fleet) => fleet.read(cx).held().repositories.clone()?,
            Wire::Mock(mock) => mock.repositories.clone(),
        };
        Some(held.into_iter().filter_map(|one| one.manifest.map(|manifest| (manifest.id.as_str().to_string(), manifest.repository, manifest.connectors_off))).collect())
    }

    /// `GET /projects/values?project=<id>`: what the project's values come to.
    pub fn values(&mut self, project: &str, cx: &App) -> Task<Result<ResolvedValues, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.values(project));
        }
        let path = format!("/projects/values?project={}", crate::link::percent_encoded(project));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "ResolvedValues", cx))
    }

    /// `GET /projects/values` for no project: what every project uses, Kit's over the defaults.
    pub fn every_values(&mut self, cx: &App) -> Task<Result<ResolvedValues, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.every_values());
        }
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get("/projects/values".into()), "ResolvedValues", cx))
    }

    /// `POST /kit/values`: Kit's values, whole. A key left out is taken away.
    pub fn save_kit_values(&mut self, values: ValuesSet, cx: &App) -> Task<Result<ipc::KitValuesSaved, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.save_kit_values(values));
        }
        let said = body(&ipc::SaveKitValues { values });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/kit/values".into(), said), "KitValuesSaved", cx))
    }

    /// `GET /review_tools/:repository`: the review tools a repository defines, read as the pull request page reads them.
    pub fn review_tools(&mut self, manifest: &str, cx: &App) -> Task<Result<Vec<crate::reviews::model::ReviewTool>, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.review_tools());
        }
        let manifest = manifest.to_string();
        self.port(cx).map_or_else(unreachable, |port| cx.background_spawn(async move { crate::reviews::read_tools(port, &manifest).map_err(Refused::said) }))
    }

    /// `GET /review_tools/:repository`: the definitions as Fleet resolves them, with each one's kind and where it was read from.
    pub fn review_tools_resolved(&mut self, manifest: &str, cx: &App) -> Task<Result<ipc::ReviewTools, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.review_tools_resolved());
        }
        let path = format!("/review_tools/{}", crate::link::percent_encoded(manifest));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "ReviewTools", cx))
    }

    /// `POST /review_tools/:repository`: one review tool written in Kit's folder or the repository's own, answered with the
    /// tools read again.
    pub fn save_review_tool(&mut self, manifest: &str, save: ipc::SaveReviewTool, cx: &App) -> Task<Result<ipc::ReviewTools, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.save_review_tool(save));
        }
        let path = format!("/review_tools/{}", crate::link::percent_encoded(manifest));
        let said = body(&save);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "ReviewTools", cx))
    }

    /// `POST /lifecycles/pieces/save`: one piece written in Kit's folder.
    pub fn save_lifecycle_piece(&mut self, save: ipc::SaveLifecyclePiece, cx: &App) -> Task<Result<ipc::LifecyclePieceSaved, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.save_lifecycle_piece(save));
        }
        let said = body(&save);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/lifecycles/pieces/save".into(), said), "LifecyclePieceSaved", cx))
    }

    /// The root of the repository a Manifest names, which `commit_to_repository` is asked in.
    pub fn repository_root(&self, manifest: &str, cx: &App) -> Option<String> {
        let held = match self {
            Wire::Live(fleet) => fleet.read(cx).held().repositories.clone()?,
            Wire::Mock(mock) => mock.repositories.clone(),
        };
        held.into_iter().find(|one| one.manifest.as_ref().is_some_and(|found| found.id.as_str() == manifest)).map(|one| one.root)
    }

    /// `POST /repositories/commit` for a judge type of Kit's: a Job of its own adds the file to the repository.
    pub fn commit_judge_type(&mut self, root: &str, id: &str, project: Option<&str>, cx: &App) -> Task<Result<ipc::CommittedToRepository, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(if mock.connected {
                Ok(ipc::CommittedToRepository { repository: root.to_string(), session_id: ipc::SessionId::carried("mock-commit"), branch: format!("armada/commit-{id}"), paths: vec![format!(".armada/judges/{id}.md")] })
            } else {
                Err(Refused::said("Fleet is not connected"))
            });
        }
        let said = body(&ipc::CommitToRepository { repository: root.to_string(), piece: ipc::PieceToCommit::JudgeType { id: id.to_string(), project: project.map(str::to_string) }, overwrite: false, remove: false });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/repositories/commit".into(), said), "CommittedToRepository", cx))
    }

    /// `GET /judge_types/:repository?project=`: the judge types a project sees in one repository.
    pub fn judge_types(&mut self, manifest: &str, project: Option<&str>, cx: &App) -> Task<Result<Vec<ipc::JudgeType>, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.judge_types(project));
        }
        self.port(cx).map_or_else(unreachable, |port| crate::judge_types::list(port, manifest, project, cx))
    }

    /// `GET /manifest/files`: the files, and with `folders=true` the folders, of a repository whose paths fuzzy-match `query`,
    /// the two answers laid in one.
    pub fn files_found(&mut self, manifest: &str, query: &str, cx: &App) -> Task<Result<ipc::FilesFound, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.files_found(query));
        }
        let base = format!("/manifest/files?q={}&manifest_id={}", crate::link::percent_encoded(query), crate::link::percent_encoded(manifest));
        let files = self.port(cx).map(|port| request::<ipc::FilesFound>(port, Ask::Get(base.clone()), "FilesFound", cx));
        let folders = self.port(cx).map(|port| request::<ipc::FilesFound>(port, Ask::Get(format!("{base}&folders=true")), "FilesFound", cx));
        let (Some(files), Some(folders)) = (files, folders) else { return unreachable() };
        cx.background_spawn(async move {
            let mut found = files.await?;
            found.folders = folders.await.map(|read| read.folders).unwrap_or_default();
            Ok(found)
        })
    }

    /// `POST /judge_types/:repository`: Kit's copy of a type, or the repository's.
    pub fn save_judge_type(&mut self, manifest: &str, save: ipc::SaveJudgeType, cx: &App) -> Task<Result<(), Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.save_judge_type(save));
        }
        self.port(cx).map_or_else(unreachable, |port| crate::judge_types::save(port, manifest, save, cx))
    }

    /// `POST /judge_types/:repository/delete`: Kit's copy of a type, or the repository's.
    pub fn delete_judge_type(&mut self, manifest: &str, delete: ipc::DeleteJudgeType, cx: &App) -> Task<Result<(), Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.delete_judge_type(delete));
        }
        self.port(cx).map_or_else(unreachable, |port| crate::judge_types::delete(port, manifest, delete, cx))
    }

    /// `GET /projects`, read fresh before a project's values are written whole.
    pub fn projects_now(&mut self, cx: &App) -> Task<Result<Projects, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(Ok(mock.projects.clone()));
        }
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get("/projects".into()), "Projects", cx))
    }

    /// `POST /projects/project/:id/edit` with the project's whole block of values.
    pub fn set_values(&mut self, project: &str, values: ValuesSet, cx: &App) -> Task<Result<Projects, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.set_values(project, values));
        }
        let path = format!("/projects/project/{}/edit", crate::link::percent_encoded(project));
        let said = body(&EditProject { values: Some(values), ..EditProject::default() });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "Projects", cx))
    }

    /// `POST /projects/project/:id/edit` with `shared_with_macs` alone.
    pub fn share_with_macs(&mut self, project: &str, on: bool, cx: &App) -> Task<Result<Projects, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.share_with_macs(project, on));
        }
        let path = format!("/projects/project/{}/edit", crate::link::percent_encoded(project));
        let said = body(&EditProject { shared_with_macs: Some(on), ..EditProject::default() });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "Projects", cx))
    }

    /// `POST /projects/project/:id/workflow`: one workflow switched on or off for the project.
    pub fn set_project_workflow(&mut self, project: &str, workflow: &str, on: bool, cx: &App) -> Task<Result<Projects, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.set_project_workflow(project, workflow, on));
        }
        let path = format!("/projects/project/{}/workflow", crate::link::percent_encoded(project));
        let said = body(&ipc::SetProjectWorkflow { workflow: workflow.to_string(), on });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "Projects", cx))
    }

    /// `POST /projects/merge`: two projects of one name made one, `kept` staying. Fleet answers every project that is left.
    pub fn merge_projects(&mut self, merge: ipc::MergeProjects, cx: &App) -> Task<Result<Projects, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.merge_projects(merge));
        }
        let said = body(&merge);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/projects/merge".into(), said), "Projects", cx))
    }

    /// How many Jobs Bridge holds that were started for `project`, by Fleet's id: a project of another Mac's counts
    /// the Jobs that Mac runs for it.
    pub fn project_jobs(&self, project: &str, cx: &App) -> usize {
        match self {
            Wire::Live(fleet) => fleet.read(cx).held().jobs.iter().filter(|job| job.hosted.as_ref().and_then(|hosted| hosted.project.as_deref()) == Some(project)).count(),
            Wire::Mock(mock) => mock.job_projects.iter().filter(|(_, held)| *held == project).count(),
        }
    }

    /// `POST /projects/project/:id/delete`, no body: the project and its rows. Fleet answers every project that is left.
    pub fn delete_project(&mut self, project: &str, cx: &App) -> Task<Result<Projects, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.delete_project(project));
        }
        let path = format!("/projects/project/{}/delete", crate::link::percent_encoded(project));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, String::new()), "Projects", cx))
    }

    /// `GET /projects/project/:project/first_mate`: its contract, or the default where it saved none.
    pub fn first_mate(&mut self, project: &str, cx: &App) -> Task<Result<ipc::FirstMateContract, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.first_mate(project));
        }
        let path = format!("/projects/project/{}/first_mate", crate::link::percent_encoded(project));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "FirstMateContract", cx))
    }

    /// `POST /projects/project/:project/first_mate`: the contract saved whole, answered as kept.
    pub fn save_first_mate(&mut self, project: &str, contract: ipc::FirstMateContract, cx: &App) -> Task<Result<ipc::FirstMateContract, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.save_first_mate(project, contract));
        }
        let path = format!("/projects/project/{}/first_mate", crate::link::percent_encoded(project));
        let said = body(&contract);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "FirstMateContract", cx))
    }

    /// `GET /projects/project/:project/first_mate/brings_examples`: the first mate's two examples under each line it brings.
    pub fn brings_examples(&mut self, project: &str, cx: &App) -> Task<Result<ipc::BringsExamples, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(Ok(mock.brings_examples(project)));
        }
        let path = format!("/projects/project/{}/first_mate/brings_examples", crate::link::percent_encoded(project));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "BringsExamples", cx))
    }

    /// `POST /projects/project/:project/first_mate/brings_examples`: his correction of one line's examples, kept.
    pub fn write_brings_example(&mut self, project: &str, write: ipc::WriteBringsExample, cx: &App) -> Task<Result<ipc::BringsExample, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.write_brings_example(project, write));
        }
        let path = format!("/projects/project/{}/first_mate/brings_examples", crate::link::percent_encoded(project));
        let said = body(&write);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "BringsExample", cx))
    }

    /// `GET /projects/project/:project/store`: the store the project names, the Macs signed in to it, and whether a
    /// deploy or a join can run now.
    pub fn project_store(&mut self, project: &str, cx: &App) -> Task<Result<ipc::ProjectStoreState, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.project_store(project));
        }
        let path = format!("/projects/project/{}/store", crate::link::percent_encoded(project));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "ProjectStoreState", cx))
    }

    /// `POST /projects/project/:project/store`: join the store at an address, or none where `store` is absent.
    pub fn set_project_store(&mut self, project: &str, store: Option<ipc::JoinStore>, cx: &App) -> Task<Result<ipc::ProjectStoreState, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.set_project_store(project, store));
        }
        let path = format!("/projects/project/{}/store", crate::link::percent_encoded(project));
        let said = body(&ipc::SetProjectStore { store });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "ProjectStoreState", cx))
    }

    /// `POST /projects/project/:project/store/deploy`: the Worker put up on his Cloudflare account, with the token he
    /// pasted where he did. The token is in the body and nowhere else: it is not logged here.
    pub fn deploy_project_store(&mut self, project: &str, deploy: ipc::DeployProjectStore, cx: &App) -> Task<Result<ipc::StoreDeployed, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.deploy_project_store(project, deploy));
        }
        let path = format!("/projects/project/{}/store/deploy", crate::link::percent_encoded(project));
        let said = body(&deploy);
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, said), "StoreDeployed", cx))
    }

    /// `POST /accounts/sign_in_app`, no body: the page that carries the app's manifest to GitHub, which Bridge opens.
    pub fn register_sign_in_app(&mut self, cx: &App) -> Task<Result<ipc::SignInAppRegistration, Refused>> {
        if let Wire::Mock(mock) = self {
            let (answer, wait) = mock.sign_in_app.register();
            return match wait {
                None => Task::ready(answer),
                Some(wait) => {
                    let timer = cx.background_executor().timer(wait);
                    cx.background_spawn(async move {
                        timer.await;
                        answer
                    })
                }
            };
        }
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/accounts/sign_in_app".into(), String::new()), "SignInAppRegistration", cx))
    }

    /// `GET /accounts`: the logins this Mac has joined, the repositories chosen for each, and the sign-in in flight.
    pub fn accounts(&mut self, cx: &App) -> Task<Result<ipc::Accounts, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(Ok(mock.accounts.accounts.clone()));
        }
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get("/accounts".into()), "Accounts", cx))
    }

    /// `GET /kit/link`: where his Kit stands against his linked Macs, for the Account page's Kit row.
    pub fn kit_link(&mut self, cx: &App) -> Task<Result<ipc::KitLink, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(Ok(mock.accounts.kit.clone()));
        }
        self.port(cx).map_or_else(unreachable, |port| crate::kit::wire::link(port, cx))
    }

    /// `POST /accounts/start_sign_in`, no body: Fleet answers with the code to type, and polls the forge itself.
    pub fn start_sign_in(&mut self, cx: &App) -> Task<Result<ipc::Accounts, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.accounts.start_sign_in());
        }
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/accounts/start_sign_in".into(), String::new()), "Accounts", cx))
    }

    /// `POST /accounts/sign_out`: one login off this Mac, and out of the store.
    pub fn sign_out(&mut self, account_id: u64, cx: &App) -> Task<Result<ipc::SignedOut, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.accounts.sign_out(account_id));
        }
        let said = body(&ipc::SignOut { account_id });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/accounts/sign_out".into(), said), "SignedOut", cx))
    }

    /// `POST /accounts/set_repository_profile`: the login a repository claims as over its project's, or none.
    pub fn set_repository_profile(&mut self, root: &str, account_id: Option<u64>, cx: &App) -> Task<Result<ipc::Accounts, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.accounts.set_repository(root, account_id));
        }
        let said = body(&ipc::SetRepositoryProfile { root: root.to_string(), account_id });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/accounts/set_repository_profile".into(), said), "Accounts", cx))
    }

    /// Each repository Fleet serves by the id a project's member names it by, with its root and its folder's name.
    pub fn repository_roots(&self, cx: &App) -> Vec<(String, String, String)> {
        let held = match self {
            Wire::Live(fleet) => fleet.read(cx).held().repositories.clone().unwrap_or_default(),
            Wire::Mock(mock) => mock.repositories.clone(),
        };
        held.into_iter()
            .filter_map(|one| {
                let id = one.manifest.as_ref().map(|manifest| manifest.id.as_str().to_string()).or_else(|| one.implicit_id.as_ref().map(|id| id.as_str().to_string()))?;
                let name = one.root.rsplit('/').next().unwrap_or(&one.root).to_string();
                Some((id, one.root, name))
            })
            .collect()
    }

    /// The person's key bindings as Fleet last said them, or the mock's.
    pub fn key_bindings(&self, cx: &App) -> String {
        match self {
            Wire::Live(fleet) => fleet.read(cx).held().key_bindings.clone().unwrap_or_default(),
            Wire::Mock(mock) => mock.preferences.key_bindings.clone(),
        }
    }

    /// Whether the first-run screen is owed: Fleet has been read and he has not answered. Over a mock Fleet it is
    /// the mock's own preference.
    pub fn first_run_owed(&self, cx: &App) -> bool {
        match self {
            Wire::Live(fleet) => fleet.read(cx).held().first_run_answered == Some(false),
            Wire::Mock(mock) => !mock.preferences.first_run_answered,
        }
    }

    /// `GET /preferences`: every preference in force.
    pub fn preferences(&self, cx: &App) -> Task<Result<ipc::Preferences, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(if mock.connected { Ok(mock.preferences.clone()) } else { Err(Refused::said("Fleet is not connected")) });
        }
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get("/preferences".into()), "Preferences", cx))
    }

    /// `POST /preferences/save` with a preference that is text. Fleet answers with every preference in force.
    pub fn save_preference(&mut self, name: &str, text: String, cx: &App) -> Task<Result<ipc::Preferences, Refused>> {
        self.save_put(name, Put::Text(text), cx)
    }

    /// One preference saved, as the word or the text it is, or a switch, which rides in `value`.
    pub fn save_put(&mut self, name: &str, put: Put, cx: &App) -> Task<Result<ipc::Preferences, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.save_put(name, put));
        }
        let said = body(&match put {
            Put::Text(text) => ipc::SavePreference { name: name.to_string(), value: false, text: Some(text) },
            Put::Switch(on) => ipc::SavePreference { name: name.to_string(), value: on, text: None },
        });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/preferences/save".into(), said), "Preferences", cx))
    }

    /// Every preference as Fleet answered a save: folded into what the connection holds, so the look and the keys
    /// follow it as they do a read. The mock's walk has no controller to follow it, so it is put in force here.
    pub fn preferences_saved(&mut self, answer: ipc::Preferences, window: &mut Window, cx: &mut App) {
        match self {
            Wire::Live(fleet) => fleet.update(cx, |fleet, cx| fleet.preferences_saved(answer, cx)),
            Wire::Mock(mock) => {
                super::time::hold(&answer.time_format);
                super::motion::hold(&answer.motion);
                super::layout::hold(&answer.layout_choices);
                cx.refresh_windows();
                crate::keymap::install(&crate::keymap::Rebinding::read(&answer.key_bindings), cx);
                crate::look::install(super::theme::look_of(&answer.theme, &mock.sheets, window), cx);
            }
        }
    }

    /// A theme picked, drawn before Fleet answers. Only the mock draws it here: over a live Fleet the look
    /// follows the answer, which is the one place the theme in force is decided.
    pub fn show_theme(&self, word: &str, window: &mut Window, cx: &mut App) {
        if let Wire::Mock(mock) = self {
            crate::look::install(super::theme::look_of(word, &mock.sheets, window), cx);
        }
    }

    /// The theme word in force, as Fleet last said it.
    pub fn theme(&self, cx: &App) -> String {
        match self {
            Wire::Live(fleet) => fleet.read(cx).held().theme.clone().unwrap_or_else(|| ipc::DEFAULT_THEME.to_string()),
            Wire::Mock(mock) => mock.preferences.theme.clone(),
        }
    }

    /// Fleet's mod list as it stands.
    pub fn mods(&self, cx: &App) -> Vec<ipc::ModSummary> {
        match self {
            Wire::Live(fleet) => fleet.read(cx).held().mods.clone().unwrap_or_default(),
            Wire::Mock(mock) => mock.mods.clone(),
        }
    }

    /// The checked stylesheets of the theme mods that are on and valid, by name.
    pub fn theme_sheets(&self, cx: &App) -> BTreeMap<String, String> {
        match self {
            Wire::Live(fleet) => fleet.read(cx).held().theme_sheets(),
            Wire::Mock(mock) => mock.sheets.clone(),
        }
    }

    /// `POST /mods/enable`. Fleet answers with the mod's row, and publishes the list again.
    pub fn set_mod_enabled(&mut self, name: &str, enabled: bool, cx: &App) -> Task<Result<ipc::ModSummary, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.set_mod_enabled(name, enabled));
        }
        let said = body(&ipc::SetModEnabled { name: name.to_string(), enabled });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/mods/enable".into(), said), "ModSummary", cx))
    }

    /// `POST /mods/promote`, into the first repository Fleet serves, as Classic's Promote sends it.
    pub fn promote_mod(&mut self, name: &str, cx: &App) -> Task<Result<ipc::ModPromoted, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.promote_mod(name));
        }
        let said = body(&ipc::PromoteMod { name: name.to_string(), manifest_id: None });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/mods/promote".into(), said), "ModPromoted", cx))
    }

    /// The connection a mod's panel reads its row from, or none for the mock, whose panel reads the walk's mods.
    pub fn fleet(&self) -> Option<Entity<FleetConnection>> {
        match self {
            Wire::Live(fleet) => Some(fleet.clone()),
            Wire::Mock(_) => None,
        }
    }

    /// `GET /mods/validate?name=`: the file Fleet checked for a mod, which its row opens to.
    pub fn validate_mod(&mut self, name: &str, cx: &App) -> Task<Result<ipc::ModChecked, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.validate_mod(name));
        }
        let path = format!("/mods/validate?name={}", crate::link::percent_encoded(name));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get(path), "ModChecked", cx))
    }

    /// `POST /mods/try`: a tracker mod tried against the repository Fleet picks for it.
    pub fn try_tracker_mod(&mut self, name: &str, cx: &App) -> Task<Result<ipc::TrackerTry, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.try_tracker_mod(name));
        }
        let said = body(&ipc::TryTrackerMod { name: name.to_string(), manifest_id: None });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/mods/try".into(), said), "TrackerTry", cx))
    }

    /// `GET /mods/tracker_tokens`: each tracker a mod reads a keychain token for, and whether this Mac holds it.
    pub fn tracker_tokens(&mut self, cx: &App) -> Task<Result<ipc::TrackerTokens, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.tracker_tokens());
        }
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Get("/mods/tracker_tokens".into()), "TrackerTokens", cx))
    }

    /// `POST /mods/tracker_tokens`: the token goes into this Mac's keychain, and is held nowhere else.
    pub fn save_tracker_token(&mut self, tracker: &str, token: String, cx: &App) -> Task<Result<ipc::TrackerTokenSaved, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.save_tracker_token(tracker));
        }
        let said = body(&ipc::SaveTrackerToken { tracker: tracker.to_string(), token });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/mods/tracker_tokens".into(), said), "TrackerTokenSaved", cx))
    }

    /// `POST /mods/tracker_tokens/:tracker/remove`: the token leaves this Mac's keychain. Fleet answers with the list.
    pub fn remove_tracker_token(&mut self, tracker: &str, cx: &App) -> Task<Result<ipc::TrackerTokens, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.remove_tracker_token(tracker));
        }
        let path = format!("/mods/tracker_tokens/{}/remove", crate::link::percent_encoded(tracker));
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post(path, String::new()), "TrackerTokens", cx))
    }

    /// `POST /mods/session` with nothing set: Create mod's empty Mod Job (`startEmptyModJob`).
    pub fn start_mod_session(&mut self, cx: &App) -> Task<Result<ipc::ModSessionStarted, Refused>> {
        if let Wire::Mock(mock) = self {
            return Task::ready(mock.start_mod_session());
        }
        let said = body(&ipc::StartModSession { title: None, model: None, effort: None, aim: None, note: None, said: None, from_job: None, from_tab: None });
        self.port(cx).map_or_else(unreachable, |port| request(port, Ask::Post("/mods/session".into(), said), "ModSessionStarted", cx))
    }

    /// Open settings.json in the editor settings.json names, off the main thread. The mock opens nothing.
    pub fn open_file(&mut self, list: &SettingsList, cx: &App) -> Task<Result<(), String>> {
        if let Wire::Mock(mock) = self {
            mock.opened += 1;
            return Task::ready(Ok(()));
        }
        let (editor, path) = (crate::editor::configured(list), list.path.clone());
        cx.background_spawn(async move { crate::editor::open(&editor, &path, 1) })
    }
}

#[cfg(test)]
mod refusal_tests {
    use gpui::TestAppContext;

    use super::{request, Ask, Refused};
    use crate::refusal::tests::{refusing, unanswered_port};

    const UNACCEPTABLE: &str = r#"{"code":"fleet.unacceptable_settings","message":"`theme` is not a choice","run_id":"r","fields":{"key":"theme"},"chain":[]}"#;

    fn asked(port: u16, ask: Ask, cx: &mut TestAppContext) -> Refused {
        let task = cx.update(|cx| request::<ipc::Preferences>(port, ask, "Preferences", cx));
        cx.foreground_executor().block_test(task).expect_err("Fleet did not take it")
    }

    #[gpui::test]
    fn a_status_outside_2xx_keeps_the_refusal_with_its_route_status_and_sentence(cx: &mut TestAppContext) {
        let (port, _) = refusing(422, UNACCEPTABLE);
        let refused = asked(port, Ask::Post("/preferences".into(), "{}".into()), cx);
        assert_eq!((refused.key.as_deref(), refused.said.as_str(), refused.code.as_deref()), (Some("theme"), "`theme` is not a choice", Some("fleet.unacceptable_settings")), "the settings pages read it as before");
        let refusal = refused.refusal.expect("the call Fleet refused is kept");
        assert_eq!((refusal.method, refusal.route.as_str(), refusal.status, refusal.sent), ("POST", "/preferences", 422, Some(2)));
        let (port, _) = refusing(502, "<html>bad gateway</html>");
        let refused = asked(port, Ask::Get("/settings".into()), cx);
        assert_eq!(refused.said, "Fleet answered 502");
        let refusal = refused.refusal.expect("a bare status is kept too");
        assert_eq!((refusal.method, refusal.route.as_str(), refusal.status, refusal.body.as_deref()), ("GET", "/settings", 502, Some("<html>bad gateway</html>")));
    }

    #[gpui::test]
    fn a_call_that_never_reached_fleet_keeps_no_refusal(cx: &mut TestAppContext) {
        let refused = asked(unanswered_port(), Ask::Get("/settings".into()), cx);
        assert_eq!(refused.refusal, None);
        assert!(!refused.said.is_empty());
    }
}
