//! What a pass reads and keeps: the issues nothing may be picked twice for, the reports offered, the
//! records of a pick, and the Autopilot as the wire carries it. The pass itself, which asks the
//! trackers and the picker and starts the Sessions, is Fleet's.
//!
//! **Asked again before each pick is kept.** A call takes seconds, and a Pause pressed while it
//! was out is honoured: the pick is dropped, never started.

use std::collections::BTreeSet;

use ipc::ManifestId;
use store::{KeptAutopilot, KeptPick};

use super::bounds::PickState;
use super::picking::{report_candidates, Candidate, SetAside, SurePick};
use super::starting::REPORT_URL;
use super::wire::Gathered;
use super::{AutopilotBook, Remembered};

impl AutopilotBook {
    /// The issues no pick may take: **every run's** live Sessions, so a Stop and a Start do not pick
    /// an issue twice, and this run's own picks, `picks`.
    pub async fn taken(&self, picks: &[KeptPick]) -> Result<BTreeSet<String>, String> {
        let store = self.ctx.store().lock().await;
        let mut taken: BTreeSet<String> = BTreeSet::new();
        for one in store
            .autopilot_picks_that_started_a_session()
            .map_err(|why| format!("{why:?}"))?
        {
            let live = one
                .started_session
                .as_deref()
                .and_then(|id| store.session(id).ok().flatten())
                .is_some_and(|session| session.state == store::SessionState::Live);
            if live {
                taken.insert(one.issue_url);
            }
        }
        taken.extend(picks.iter().map(|one| one.issue_url.clone()));
        Ok(taken)
    }

    /// The open reports nothing holds: not one a live Job holds, nor one of `taken`, nor one the
    /// Operator linked to an issue, which is offered in its place, nor one Armada's first mate holds
    /// or settled other than with a Job. **A Job that has ended holds
    /// none**, so a report it did not get fixed is offered again. `attached` is the kind a Job's
    /// attachment of a report is kept under.
    pub async fn reports_offered(
        &self,
        manifest_id: &ManifestId,
        taken: &BTreeSet<String>,
        attached: &str,
    ) -> Result<Vec<Candidate>, String> {
        let store = self.ctx.store().lock().await;
        let mut taken = taken.clone();
        let reports = store.bug_reports().map_err(|why| format!("{why:?}"))?;
        for report in reports.iter().filter(|report| report.fixed.is_none()) {
            let rows = store
                .attachments_at(attached, &report.id, Some(manifest_id.as_str()))
                .map_err(|why| format!("{why:?}"))?;
            let held = rows.iter().any(|row| {
                row.holder.kind == store::HolderKind::Session
                    && store
                        .session(&row.holder.id)
                        .ok()
                        .flatten()
                        .is_some_and(|session| session.state == store::SessionState::Live)
            });
            let linked = store.bug_report_issue(&report.id).map_err(|why| format!("{why:?}"))?.is_some();
            // Armada's first mate holds it, or settled it some way other than a Job.
            let sorting = store.first_mate_note(&report.id).map_err(|why| format!("{why:?}"))?.is_some_and(|note| match note.outcome.as_deref() {
                None => note.lapsed_at.is_none(),
                Some(outcome) => outcome != "job",
            });
            if held || linked || sorting {
                taken.insert(format!("{REPORT_URL}{}", report.id));
            }
        }
        Ok(report_candidates(&reports, &taken))
    }

    /// Whether `manifest_id`'s Autopilot is running: the owner is away. **A paused or stopped one is
    /// not**, and a store that cannot say reads as not.
    pub async fn running(&self, manifest_id: &str) -> bool {
        let kept = self.ctx.store().lock().await.autopilot(manifest_id);
        matches!(kept, Ok(Some(kept)) if super::bounds::State::from_stored(&kept.state) == Some(super::bounds::State::Running))
    }
}

/// A pick the picker was unsure of, as the store keeps it: `pick_id` made by Fleet, `at` its moment.
pub fn set_aside_pick(kept: &KeptAutopilot, aside: SetAside, pick_id: String, at: String) -> KeptPick {
    KeptPick {
        pick_id,
        run_id: kept.run_id.clone(),
        manifest_id: kept.manifest_id.clone(),
        issue_reference: aside.issue.reference,
        issue_title: aside.issue.title,
        issue_url: aside.issue.url,
        workflow_id: aside.workflow.map(|id| id.as_str().to_string()),
        started_session: None,
        state: PickState::SetAside.as_stored().to_string(),
        reason: aside.reason,
        at,
    }
}

/// A sure pick whose Session `session` started, as the store keeps it. **Takes the [`SurePick`]
/// whole**, so only reading the picker's answer makes one.
pub fn started_pick(kept: &KeptAutopilot, sure: &SurePick, session: String, pick_id: String, at: String) -> KeptPick {
    let issue = sure.issue();
    KeptPick {
        pick_id,
        run_id: kept.run_id.clone(),
        manifest_id: kept.manifest_id.clone(),
        issue_reference: issue.reference.clone(),
        issue_title: issue.title.clone(),
        issue_url: issue.url.clone(),
        workflow_id: Some(sure.workflow().as_str().to_string()),
        started_session: Some(session),
        state: PickState::Started.as_stored().to_string(),
        reason: sure.reason().to_string(),
        at,
    }
}

/// The wire's Autopilot, with why the last pass picked nothing where one did.
pub fn autopilot_wire(gathered: &Gathered, memory: &Remembered) -> ipc::Autopilot {
    let mut now = gathered.wire();
    now.fault = memory.fault(&gathered.kept.manifest_id);
    now
}
