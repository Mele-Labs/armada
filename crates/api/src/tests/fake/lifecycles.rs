//! Workspaces, lifecycles and rules, as the fake answers them: nothing is read from a file, a
//! repository holds none of any, and one Job holds a pull request in review.

use ipc::{
    DeleteLifecyclePiece, LifecyclePiece, LifecyclePieceDeleted, LifecyclePieceKind, LifecyclePieceSaved, SaveLifecyclePiece,
    HeldInstance, InstanceLink, InstanceMove, InstanceStanding, Instant, JobLifecycles, LifecycleDefinition,
    LifecycleStateDefinition, LifecycleTransition, ManifestId, PieceScope, RepositoryAutonomy, RepositoryLifecycleRules, RepositoryLifecycles,
    SessionId, StateReadFrom, TeachTicketWord, TicketWordTaught,
};

use super::FakeDaemon;
use crate::{Caller, Lifecycles, Refusal};

/// The one Job the fake says holds something; any other holds nothing.
pub const THE_LIFECYCLE_JOB: &str = "job-with-a-pull-request";

/// The one piece id the fake says Kit already holds: a save of it needs `overwrite`, and a delete of
/// any other finds nothing.
pub const THE_KEPT_PIECE: &str = "kept";

/// A piece's draft as the fake answers it: one change by `you` holding `text`.
fn a_piece_draft(kind: LifecyclePieceKind, id: String, scope: PieceScope, text: String) -> ipc::PieceDraft {
    let at = ipc::Instant::carried("2026-11-13T09:00:00.000Z");
    ipc::PieceDraft {
        kind,
        id,
        scope,
        text: text.clone(),
        base: String::new(),
        unfit: None,
        changes: vec![ipc::DraftChange { id: 1, by: ipc::DraftBy::You, at: at.clone(), text, summary: None, change: None }],
        started_at: at.clone(),
        updated_at: at,
    }
}

fn refused(code: &str, said: String) -> Refusal {
    Refusal::Unacceptable(ipc::WireError::raised(code, said, super::run_id()))
}

fn state(id: &str, label: &str, fact: &str) -> LifecycleStateDefinition {
    LifecycleStateDefinition {
        id: id.to_string(),
        label: label.to_string(),
        read: StateReadFrom::Forge { fact: fact.to_string() },
    }
}

fn the_pull_request_lifecycle() -> LifecycleDefinition {
    LifecycleDefinition {
        id: "pr".to_string(),
        name: "Pull request".to_string(),
        scope: PieceScope::Everywhere,
        states: vec![state("ready", "Ready", "ready"), state("in_review", "In review", "in_review"), state("merged", "Merged", "merged")],
        transitions: vec![
            LifecycleTransition { from: "ready".to_string(), to: "in_review".to_string() },
            LifecycleTransition { from: "in_review".to_string(), to: "merged".to_string() },
        ],
        ends: vec!["merged".to_string()],
    }
}

fn the_job() -> JobLifecycles {
    JobLifecycles {
        session_id: SessionId::carried(THE_LIFECYCLE_JOB),
        lifecycles: vec![the_pull_request_lifecycle()],
        instances: vec![HeldInstance {
            lifecycle: "pr".to_string(),
            key: "812".to_string(),
            label: "PR #812".to_string(),
            standing: InstanceStanding::In { state: "in_review".to_string() },
            links: vec![InstanceLink { lifecycle: "ticket".to_string(), key: "ARM-41".to_string() }],
            ended_at: None,
        }],
        moves: vec![InstanceMove {
            lifecycle: "pr".to_string(),
            key: "812".to_string(),
            from: InstanceStanding::Unread,
            to: InstanceStanding::In { state: "in_review".to_string() },
            source: "forge".to_string(),
            at: Instant::carried("2026-10-30T09:00:00.000Z"),
        }],
        acts: Vec::new(),
        rules: Vec::new(),
        changes: Vec::new(),
    }
}

impl FakeDaemon {
    async fn repository(&self, named: Option<ManifestId>) -> Result<ManifestId, Refusal> {
        <FakeDaemon as crate::Queries>::scope(self, named).await
    }
}

impl Lifecycles for FakeDaemon {
    async fn list_lifecycles(&self, manifest_id: Option<ManifestId>) -> Result<RepositoryLifecycles, Refusal> {
        Ok(RepositoryLifecycles { manifest_id: self.repository(manifest_id).await?, lifecycles: Vec::new(), left_out: Vec::new() })
    }

    async fn list_lifecycle_rules(&self, manifest_id: Option<ManifestId>) -> Result<RepositoryLifecycleRules, Refusal> {
        Ok(RepositoryLifecycleRules { manifest_id: self.repository(manifest_id).await?, rules: Vec::new(), left_out: Vec::new() })
    }

    async fn get_workflow_lanes(
        &self,
        _workflow: String,
        _scope: Option<String>,
        _manifest_id: Option<ManifestId>,
    ) -> Result<ipc::JobLanesView, Refusal> {
        Err(self.fault("the fake holds no definition files"))
    }

    async fn get_lifecycle_lanes(&self, _scope: Option<String>, _manifest_id: Option<ManifestId>) -> Result<ipc::JobLanesView, Refusal> {
        Err(self.fault("the fake holds no definition files"))
    }

    async fn list_autonomy_defaults(&self, manifest_id: Option<ManifestId>) -> Result<RepositoryAutonomy, Refusal> {
        Ok(RepositoryAutonomy { manifest_id: self.repository(manifest_id).await?, armada: Vec::new(), layers: Vec::new(), left_out: Vec::new() })
    }

    async fn list_keep_drafts(&self, manifest_id: Option<ManifestId>) -> Result<ipc::KeepDrafts, Refusal> {
        Ok(ipc::KeepDrafts { manifest_id: self.repository(manifest_id).await?, drafts: Vec::new() })
    }

    async fn get_job_lifecycles(&self, _caller: Option<Caller>, session_id: Option<SessionId>) -> Result<JobLifecycles, Refusal> {
        let Some(job) = session_id else {
            return Err(Refusal::Unacceptable(ipc::WireError::raised(
                "fleet.job_lifecycles_unplaced",
                "Name a Job: this call came from outside a Job and gave no Job id.",
                super::run_id(),
            )));
        };
        match job.as_str() == THE_LIFECYCLE_JOB {
            true => Ok(the_job()),
            false => Ok(JobLifecycles { session_id: job, lifecycles: Vec::new(), instances: Vec::new(), moves: Vec::new(), acts: Vec::new(), rules: Vec::new(), changes: Vec::new() }),
        }
    }

    /// Writes nothing: answers the piece it was given, in a file named for it, and refuses
    /// [`THE_KEPT_PIECE`] without `overwrite`, so a route test can tell the body arrived whole.
    async fn save_lifecycle_piece(&self, save: SaveLifecyclePiece) -> Result<LifecyclePieceSaved, Refusal> {
        let (kind, id, scope) = match save.piece {
            LifecyclePiece::Lifecycle { lifecycle } => (LifecyclePieceKind::Lifecycle, lifecycle.id, lifecycle.scope),
            LifecyclePiece::Rule { rule } => (LifecyclePieceKind::Rule, rule.id, rule.scope),
            LifecyclePiece::Autonomy { autonomy } => (LifecyclePieceKind::Autonomy, autonomy.id, autonomy.scope),
        };
        let kept = id == THE_KEPT_PIECE;
        if kept && !save.overwrite {
            return Err(refused("fleet.piece_exists", format!("/kit/{id}.yml already declares `{id}` and nothing was written.")));
        }
        Ok(LifecyclePieceSaved { kind, file: format!("/kit/{id}.yml"), id, scope, replaced: kept })
    }

    async fn get_piece_draft(&self, piece: ipc::DeleteLifecyclePiece) -> Result<ipc::PieceDraft, Refusal> {
        Ok(a_piece_draft(piece.kind, piece.id, piece.scope, String::from("{}")))
    }

    async fn put_piece_draft(&self, put: ipc::PutPieceDraft) -> Result<ipc::PieceDraft, Refusal> {
        Ok(a_piece_draft(put.kind, put.id, put.scope, put.text))
    }

    async fn discard_piece_draft(&self, piece: ipc::DeleteLifecyclePiece) -> Result<ipc::PieceDraftDiscarded, Refusal> {
        Ok(ipc::PieceDraftDiscarded { kind: piece.kind, id: piece.id, scope: piece.scope })
    }

    async fn publish_piece_draft(&self, publish: ipc::PublishPieceDraft) -> Result<ipc::PiecePublished, Refusal> {
        Ok(ipc::PiecePublished {
            saved: LifecyclePieceSaved {
                file: format!("/kit/{}.yml", publish.id),
                kind: publish.kind,
                id: publish.id,
                scope: publish.scope,
                replaced: true,
            },
        })
    }

    /// Writes nothing: answers the Ticket within the repository it was given, and refuses a blank word,
    /// so a route test can tell the body arrived whole.
    async fn teach_ticket_word(&self, teach: TeachTicketWord) -> Result<TicketWordTaught, Refusal> {
        if teach.word.trim().is_empty() {
            return Err(refused("fleet.piece_unfit", "The word is blank.".to_string()));
        }
        let scope = PieceScope::Within { id: teach.manifest_id.as_str().to_string() };
        let saved = LifecyclePieceSaved { kind: LifecyclePieceKind::Lifecycle, id: "ticket".into(), scope, file: "/kit/ticket.yml".into(), replaced: false };
        Ok(TicketWordTaught { saved, jobs: vec![SessionId::carried(THE_LIFECYCLE_JOB)] })
    }

    async fn delete_lifecycle_piece(&self, delete: DeleteLifecyclePiece) -> Result<LifecyclePieceDeleted, Refusal> {
        if delete.id != THE_KEPT_PIECE {
            return Err(refused("fleet.piece_not_kept", format!("Kit holds no `{}` to delete.", delete.id)));
        }
        Ok(LifecyclePieceDeleted { file: format!("/kit/{}.yml", delete.id), kind: delete.kind, id: delete.id, scope: delete.scope })
    }
}
