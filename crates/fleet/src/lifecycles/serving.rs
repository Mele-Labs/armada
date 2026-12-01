//! [`Lifecycles`] for Fleet: what applies to a repository, read from the places a piece is kept, and
//! what a Job holds, read from the store.
//!
//! **Read when asked, never cached**, for `piece_places`' reason. **A Job's lifecycles are those
//! `lifecycles_that_apply` hands the keeper**, so the instances, the states they stand in and the
//! definitions sent with them are the same ones; when a Job's copy is frozen that function changes
//! and this follows.

use std::collections::HashMap;
use std::path::Path;

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::{Lifecycles, Projects, Refusal};
use core_model::{InstanceRef, Lifecycle, Standing};
use ipc::{
    AppliedLifecycle, AppliedRule, AutonomyLayer, HeldInstance, InstanceLink, InstanceMove, JobLifecycles, ManifestId,
    RepositoryAutonomy, RepositoryLifecycleRules, RepositoryLifecycles, RuleActReading, SessionId, WireError,
};
use store::Store;

use super::holding::rebuilt;
use super::keeping::{JOB, PULL_REQUEST};
use super::wire;
use crate::daemon::Fleet;
use crate::job_lanes::{editor_lanes, Drafts, EditorInput, PiecesRead, RepositoryRead, WorkspaceRead};
use crate::session_host::NO_SUCH_SESSION;

/// `get_workflow_lanes` or `get_lifecycle_lanes` asked for a level that is not the default's, a Workspace that holds the repository, or a
/// repository read with it. A 422.
const NO_SUCH_LANES_LEVEL: &str = "fleet.no_such_lanes_level";

const UNPLACED: &str = "fleet.job_lifecycles_unplaced";

/// What a person reads for an instance: the ticket's key, `PR #812`, the Job's title. **A Job with
/// no title, or none Fleet holds, is its id**, and nothing is made up in its place.
pub(super) fn label_of(store: &Store, subject: &InstanceRef) -> String {
    match subject.lifecycle().as_str() {
        PULL_REQUEST => format!("PR #{}", subject.key()),
        JOB => store
            .session(subject.key())
            .ok()
            .flatten()
            .and_then(|kept| kept.title)
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| subject.key().to_string()),
        _ => subject.key().to_string(),
    }
}

/// The rules `session` froze, as the file each was read from says them. **Where it was kept is read from the
/// path**: a file under a repository's `.armada` is the repository's, and any other is Kit's.
fn copy_rules(store: &Store, session: &str) -> Vec<AppliedRule> {
    let Some(copy) = store.job_copy_of(session).ok().flatten() else { return Vec::new() };
    copy.pieces
        .iter()
        .filter(|piece| piece.kind == store::PieceKind::Rule)
        .filter_map(|piece| {
            let rule = config::parse_rule(Path::new(&piece.path), &piece.text).ok()?;
            let source = if piece.path.contains("/.armada/") { "repository" } else { "kit" };
            let reach = match rule.scope() {
                core_model::LifecycleScope::Everywhere => "everywhere",
                core_model::LifecycleScope::Within(_) => "repository",
            };
            Some(AppliedRule {
                rule: wire::rule(&rule),
                kept: ipc::PieceKept {
                    rank: ipc::PieceRank { reach: reach.to_string(), source: source.to_string(), home: false },
                    path: Some(piece.path.clone()),
                    overridden_by: None,
                    hides: None,
                },
            })
        })
        .collect()
}

/// What `session` holds, as the wire spells it. **Empty** for a Job that holds nothing, which is every
/// Job that began before lifecycles existed, and for one in no repository. **`applying` is
/// `Fleet::lifecycles_that_apply`**, passed in because the pieces it reads are Fleet's and not the store's.
pub(crate) fn job_lifecycles_of(store: &Store, session: &str, applying: &dyn Fn(&str) -> Vec<Lifecycle>) -> JobLifecycles {
    let mut held = JobLifecycles {
        session_id: SessionId::carried(session),
        lifecycles: Vec::new(),
        instances: Vec::new(),
        moves: Vec::new(),
        acts: Vec::new(),
        rules: Vec::new(),
        changes: Vec::new(),
    };
    let pieces = store.job_copy_of(session).ok().flatten().map(|kept| kept.pieces).unwrap_or_default();
    held.changes = store.job_copy_marks(session).unwrap_or_default().iter().map(|mark| crate::session_host::job_copying::mark_wire(mark, &pieces)).collect();
    held.rules = copy_rules(store, session);
    let Some(manifest) = store.session(session).ok().flatten().and_then(|kept| kept.manifest_id) else {
        return held;
    };
    let lifecycles = applying(&manifest);
    let kept = store.lifecycle_instances_of(session).unwrap_or_default();
    let ended: HashMap<(&str, &str), &str> =
        kept.iter().filter(|one| !one.ended_at.is_empty()).map(|one| ((one.lifecycle.as_str(), one.key.as_str()), one.ended_at.as_str())).collect();
    let instances = rebuilt(&lifecycles, &kept);
    held.instances = instances
        .all()
        .iter()
        .map(|one| HeldInstance {
            lifecycle: one.subject().lifecycle().as_str().to_string(),
            key: one.subject().key().to_string(),
            label: label_of(store, one.subject()),
            ended_at: ended.get(&(one.subject().lifecycle().as_str(), one.subject().key())).map(|at| ipc::Instant::carried(*at)),
            standing: wire::standing(one.standing()),
            links: one
                .links()
                .iter()
                .map(|link| InstanceLink { lifecycle: link.lifecycle().as_str().to_string(), key: link.key().to_string() })
                .collect(),
        })
        .collect();
    held.lifecycles = lifecycles
        .iter()
        .filter(|lifecycle| held.instances.iter().any(|one| one.lifecycle == lifecycle.id().as_str()))
        .map(wire::lifecycle)
        .collect();
    held.moves = store
        .lifecycle_moves_of(session)
        .unwrap_or_default()
        .into_iter()
        .filter(|one| held.instances.iter().any(|held| held.lifecycle == one.lifecycle && held.key == one.key))
        .filter_map(|one| {
            Some(InstanceMove {
                from: wire::standing(&Standing::from_wire(&one.from)?),
                to: wire::standing(&Standing::from_wire(&one.to)?),
                lifecycle: one.lifecycle,
                key: one.key,
                source: one.seen_source,
                at: ipc::Instant::carried(one.at),
            })
        })
        .collect();
    held.acts = store
        .rule_acts_of(session)
        .unwrap_or_default()
        .into_iter()
        .map(|one| RuleActReading {
            rule: one.rule_id,
            text: one.text,
            course: one.course,
            standing: one.state,
            said: Some(one.said).filter(|said| !said.is_empty()),
            at: ipc::Instant::carried(one.raised_at),
            settled_at: Some(one.settled_at).filter(|at| !at.is_empty()).map(ipc::Instant::carried),
            on: one.on.map(|(lifecycle, key)| InstanceLink { lifecycle, key }),
            entered: one.entered.map(|(lifecycle, key)| InstanceLink { lifecycle, key }),
        })
        .collect();
    held
}

/// The rules of `applying` as the wire spells them, each under the autonomy `defaults` lay for its acts.
fn applied_rules(applying: &config::Rules, defaults: &core_model::rule::AutonomyDefaults) -> Vec<AppliedRule> {
    applying
        .files()
        .iter()
        .map(|file| AppliedRule {
            rule: wire::rule_under(file.rule(), defaults),
            kept: wire::kept(file.rank(), Some(file.path()), file.overridden_by(), file.hides()),
        })
        .collect()
}

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// Tell Bridge what `session` holds now. **A Job that holds nothing, and has changed nothing in its copy,
    /// publishes nothing.** A live Job that holds instances publishes its row too, since the row carries
    /// `in_flight` and every move, take-on and end is a chance for it to differ. It is published without
    /// asking whether it did: the row is the one place a client reads that list, and every other publish
    /// of the row carries it, so no memory kept here of what was last sent could stay right.
    ///
    /// **The Job that started this one is published too**: its lanes draw a ticket it handed over in the state this Job reads it in.
    pub(crate) async fn job_lifecycles_published(&self, session: &str) {
        let (held, rows) = {
            let store = self.store().lock().await;
            let held = job_lifecycles_of(&store, session, &|manifest| self.lifecycles_that_apply(manifest));
            let live = |id: &str| match store.session(id) {
                Ok(Some(kept)) if kept.state == store::SessionState::Live => Some(kept),
                _ => None,
            };
            let parent = (!held.instances.is_empty())
                .then(|| store.attachments_of(&store::Holder::session(session)).unwrap_or_default())
                .and_then(|attached| attached.into_iter().find(|one| one.kind == "started_by"))
                .and_then(|link| live(&link.target));
            let rows: Vec<_> = live(session)
                .filter(|_| !held.instances.is_empty())
                .into_iter()
                .chain(parent)
                .filter_map(|kept| self.ledger_reads(&store, &kept).ok().map(|reads| (kept, reads)))
                .collect();
            (held, rows)
        };
        if !held.instances.is_empty() || !held.changes.is_empty() {
            self.publish(ipc::Event::JobLifecyclesChanged(held));
        }
        for (kept, reads) in rows {
            self.publish(ipc::Event::SessionChanged(self.ledger_built(&kept, reads)));
        }
    }

    /// What `session` holds, as `get_job_lifecycles` serves it. For a caller that already holds the lock.
    pub(crate) fn job_lifecycles_read(&self, store: &Store, session: &str) -> JobLifecycles {
        job_lifecycles_of(store, session, &|manifest| self.lifecycles_that_apply(manifest))
    }

    /// The rules that apply to the repository `manifest_id`, as `list_lifecycle_rules` serves them. None where the
    /// repository is not served.
    pub(crate) fn rules_that_apply(&self, manifest_id: &str) -> Vec<AppliedRule> {
        let id = core_model::ManifestId::carried(core_model::Ulid::carried(manifest_id));
        let (Ok(applying), Ok(autonomy)) = (self.rules_applying_to(&id), self.autonomy_applying_to(&id)) else {
            return Vec::new();
        };
        applied_rules(&applying, &autonomy.defaults())
    }

    /// What a workflow's editor reads for `current`: the Workspaces that hold it, its pieces, then those of the
    /// other repositories of its Workspaces that Fleet serves, as `readPieces` in Bridge's `fleet-pieces.ts` reads
    /// them. **Another repository whose pieces do not read is left out**; the refusal for `current` is the answer.
    async fn editor_pieces(&self, current: &ManifestId) -> Result<PiecesRead, Refusal> {
        let holding = self.list_holding_projects(Some(current.clone())).await?;
        let workspaces: Vec<WorkspaceRead> = holding
            .projects
            .iter()
            .filter(|one| one.unread.is_none())
            .map(|one| {
                let mut repositories: Vec<String> = Vec::new();
                for member in &one.members {
                    if !repositories.iter().any(|id| id == member.manifest_id.as_str()) {
                        repositories.push(member.manifest_id.as_str().to_string());
                    }
                }
                WorkspaceRead { id: one.id.clone(), name: one.name.clone(), repositories }
            })
            .filter(|one| one.repositories.iter().any(|id| id == current.as_str()))
            .collect();
        let mut wanted: Vec<String> = vec![current.as_str().to_string()];
        for id in workspaces.iter().flat_map(|one| &one.repositories) {
            if !wanted.contains(id) {
                wanted.push(id.clone());
            }
        }
        let mut repositories = Vec::new();
        for id in wanted {
            let Some(there) = self.repositories().serving(&id) else { continue };
            let named = Some(ManifestId::carried(id.clone()));
            let lifecycles = self.list_lifecycles(named.clone()).await.map(|read| read.lifecycles);
            let rules = self.list_lifecycle_rules(named).await.map(|read| read.rules);
            match (lifecycles, rules) {
                (Ok(lifecycles), Ok(rules)) => repositories.push(RepositoryRead {
                    name: crate::wire::manifest_summary(there.manifest(), "").repository,
                    id,
                    lifecycles,
                    rules,
                }),
                (Err(why), _) | (_, Err(why)) if id == current.as_str() => return Err(why),
                _ => {}
            }
        }
        Ok(PiecesRead { workspaces, repositories })
    }

    /// What `current`'s keep drafts would add, read from their text as Approve would save it. A draft whose text
    /// does not read is still one the piece waits on; a list that does not read has none.
    async fn editor_drafts(&self, current: &ManifestId) -> Drafts {
        let mut drafts = Drafts::default();
        for one in self.keep_drafts_listed(Some(current)).await.map(|kept| kept.drafts).unwrap_or_default() {
            let path = std::path::PathBuf::from(format!("{}.yml", one.id));
            match one.kind {
                ipc::CopyPieceKind::Lifecycle => {
                    drafts.keeps.push(format!("lifecycle:{}", one.id));
                    if let Ok(read) = config::parse_lifecycle(&path, &one.text) {
                        drafts.lifecycles.push(wire::lifecycle(&read));
                    }
                }
                ipc::CopyPieceKind::Rule => {
                    drafts.keeps.push(format!("rule:{}", one.id));
                    if let Ok(read) = config::parse_rule(&path, &one.text) {
                        drafts.rules.push(wire::rule(&read));
                    }
                }
            }
        }
        drafts
    }

    /// What a lanes call reads for `current` at `scope`, `default` where absent: the pieces, the level asked, and
    /// the keep drafts. **A level the pieces do not hold is refused**, as `fleet.no_such_lanes_level`.
    async fn editor_lanes_read(&self, current: &ManifestId, scope: Option<String>) -> Result<(PiecesRead, String, Drafts), Refusal> {
        let read = self.editor_pieces(current).await?;
        let scope = scope.unwrap_or_else(|| "default".into());
        if !read.levels().contains(&scope) {
            return Err(Refusal::Unacceptable(
                ipc::WireError::raised(
                    NO_SUCH_LANES_LEVEL,
                    format!("No lanes are kept at `{scope}`. Lanes are kept as Armada's defaults, for this repository, for a project this repository is in, or for another repository in one of those projects."),
                    self.run_id(),
                )
                .with_field("scope", ipc::WireValue::Str(scope)),
            ));
        }
        let drafts = self.editor_drafts(current).await;
        Ok((read, scope, drafts))
    }

    /// The Job a call is about: the hosted one holding the connection, else the one named, which
    /// Fleet must hold.
    async fn lifecycles_job(&self, caller: Option<api::Caller>, named: Option<&SessionId>) -> Result<String, Refusal> {
        if let Some(held) = caller.and_then(|caller| self.session_holding(&caller)) {
            return Ok(held);
        }
        let Some(named) = named.map(|named| named.as_str().trim().to_string()).filter(|id| !id.is_empty()) else {
            return Err(Refusal::Unacceptable(WireError::raised(
                UNPLACED,
                "Name a Job: this call came from outside a Job and gave no Job id.",
                self.run_id(),
            )));
        };
        match self.store().lock().await.session(&named).map_err(|why| self.ledger_fault(why))? {
            Some(_) => Ok(named),
            None => Err(Refusal::NotFound(WireError::raised(
                NO_SUCH_SESSION,
                format!("No Job has the id {named}."),
                self.run_id(),
            ))),
        }
    }
}

impl<H, V, W> Lifecycles for Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    async fn get_piece_draft(&self, piece: ipc::DeleteLifecyclePiece) -> Result<ipc::PieceDraft, Refusal> {
        self.piece_draft_read(piece).await
    }

    async fn put_piece_draft(&self, put: ipc::PutPieceDraft) -> Result<ipc::PieceDraft, Refusal> {
        self.piece_draft_put(put).await
    }

    async fn discard_piece_draft(&self, piece: ipc::DeleteLifecyclePiece) -> Result<ipc::PieceDraftDiscarded, Refusal> {
        self.piece_draft_discarded(piece).await
    }

    async fn publish_piece_draft(&self, publish: ipc::PublishPieceDraft) -> Result<ipc::PiecePublished, Refusal> {
        self.piece_draft_published(publish).await
    }

    async fn list_lifecycles(&self, manifest_id: Option<ManifestId>) -> Result<RepositoryLifecycles, Refusal> {
        let served = self.served_named(manifest_id.as_ref())?;
        let applying = self.lifecycles_applying_to(served.manifest().id())?;
        Ok(RepositoryLifecycles {
            manifest_id: ManifestId::from(served.manifest().id()),
            lifecycles: applying
                .files()
                .iter()
                .map(|file| AppliedLifecycle {
                    lifecycle: wire::lifecycle(file.lifecycle()),
                    kept: wire::kept(file.rank(), file.path(), file.overridden_by(), file.hides()),
                })
                .collect(),
            left_out: wire::left_out(applying.left_out()),
        })
    }

    async fn list_lifecycle_rules(&self, manifest_id: Option<ManifestId>) -> Result<RepositoryLifecycleRules, Refusal> {
        let served = self.served_named(manifest_id.as_ref())?;
        let applying = self.rules_applying_to(served.manifest().id())?;
        let defaults = self.autonomy_applying_to(served.manifest().id())?.defaults();
        Ok(RepositoryLifecycleRules {
            manifest_id: ManifestId::from(served.manifest().id()),
            rules: applied_rules(&applying, &defaults),
            left_out: wire::left_out(applying.left_out()),
        })
    }

    async fn get_workflow_lanes(
        &self,
        workflow: String,
        scope: Option<String>,
        manifest_id: Option<ManifestId>,
    ) -> Result<ipc::JobLanesView, Refusal> {
        let served = self.served_named(manifest_id.as_ref())?;
        let held = served.workflows();
        let found = held
            .get(&core_model::WorkflowId::carried(core_model::Ulid::carried(&workflow)))
            .ok_or_else(|| self.no_such_definition(&workflow, None))?;
        let steps: Vec<(String, String)> = crate::rail::steps_of(found).into_iter().map(|step| (step.id, step.label)).collect();
        let current = ManifestId::from(served.manifest().id());
        let (read, scope, drafts) = self.editor_lanes_read(&current, scope).await?;
        Ok(editor_lanes(&EditorInput { workflow: Some(&workflow), steps: &steps, read: &read, drafts: &drafts, scope: &scope }))
    }

    async fn get_lifecycle_lanes(&self, scope: Option<String>, manifest_id: Option<ManifestId>) -> Result<ipc::JobLanesView, Refusal> {
        let served = self.served_named(manifest_id.as_ref())?;
        let current = ManifestId::from(served.manifest().id());
        let (read, scope, drafts) = self.editor_lanes_read(&current, scope).await?;
        Ok(editor_lanes(&EditorInput { workflow: None, steps: &[], read: &read, drafts: &drafts, scope: &scope }))
    }

    async fn list_autonomy_defaults(&self, manifest_id: Option<ManifestId>) -> Result<RepositoryAutonomy, Refusal> {
        let served = self.served_named(manifest_id.as_ref())?;
        let applying = self.autonomy_applying_to(served.manifest().id())?;
        // The order `Autonomies::defaults` lays them in, so Bridge lays them the way a rule's acts are resolved.
        let mut files: Vec<_> = applying.files().iter().collect();
        files.sort_by(|a, b| (a.rank(), a.piece().id()).cmp(&(b.rank(), b.piece().id())));
        Ok(RepositoryAutonomy {
            manifest_id: ManifestId::from(served.manifest().id()),
            armada: wire::armada_autonomy(),
            layers: files
                .into_iter()
                .map(|file| AutonomyLayer {
                    id: file.piece().id().as_str().to_string(),
                    scope: wire::scope(file.piece().scope()),
                    kept: wire::kept(file.rank(), Some(file.path()), file.overridden_by(), file.hides()),
                    defaults: wire::autonomy_set(file.piece().defaults()),
                })
                .collect(),
            left_out: wire::left_out(applying.left_out()),
        })
    }

    async fn list_keep_drafts(&self, manifest_id: Option<ManifestId>) -> Result<ipc::KeepDrafts, Refusal> {
        self.keep_drafts_listed(manifest_id.as_ref()).await
    }

    async fn get_job_lifecycles(
        &self,
        caller: Option<api::Caller>,
        session_id: Option<SessionId>,
    ) -> Result<JobLifecycles, Refusal> {
        let job = self.lifecycles_job(caller, session_id.as_ref()).await?;
        let store = self.store().lock().await;
        Ok(job_lifecycles_of(&store, &job, &|manifest| self.lifecycles_that_apply(manifest)))
    }

    async fn save_lifecycle_piece(&self, save: ipc::SaveLifecyclePiece) -> Result<ipc::LifecyclePieceSaved, Refusal> {
        self.lifecycle_piece_saved(save)
    }

    async fn teach_ticket_word(&self, teach: ipc::TeachTicketWord) -> Result<ipc::TicketWordTaught, Refusal> {
        self.ticket_word_taught(teach).await
    }

    async fn delete_lifecycle_piece(&self, delete: ipc::DeleteLifecyclePiece) -> Result<ipc::LifecyclePieceDeleted, Refusal> {
        self.lifecycle_piece_deleted(delete)
    }
}
