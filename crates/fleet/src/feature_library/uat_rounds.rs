//! UAT rounds, served: each act reads the round from the store, applies one of `crate::uat_rounds`' rules, and keeps
//! what it changed. `docs/practices/protocol/uat-rounds.md`.
//!
//! In the library because a round is a suite of a feature or a sub project, found as its test cases are. **Who calls is
//! read off the call**, as it is for a test case: a call no connection places is his from Bridge, any other a Job's. A
//! waiver and a sign-off are his alone.
//!
//! **Fleet's half.** `fleet_feature_library::uat_round_acts` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use api::Refusal;
use ipc::{
    Instant, ListUatRounds, RecordCaseResult, SessionId, SignOffUatRound, StartUatRound, TrimRoundCase, UatRound, UatRounds, WaiveRoundCase,
};
use store::KeptCaseRun;
use super::reading::Loaded;
use super::test_cases::Writer;
use crate::daemon::Fleet;
use crate::uat_rounds::{result_kept, round_started, signed_off, trimmed, waived, RoundOpened};

pub use fleet_feature_library::uat_round_acts::*;

impl Fleet {
    /// `start_uat_round`: the suite's confirmed cases, pinned, against an environment of the repository's that is not
    /// production.
    pub(super) async fn uat_round_started(&self, caller: Option<api::Caller>, start: StartUatRound) -> Result<UatRound, Refusal> {
        if start.release.trim().is_empty() || start.expected_version.trim().is_empty() {
            return Err(self.hosted_refusal(BLANK, "a round names its `release` and the `expected_version` each site runs"));
        }
        let writer = {
            let store = self.store().lock().await;
            self.case_writer(&store, caller, start.session_id.as_ref())?
        };
        let job = match &writer {
            Writer::Job(job) => Some(job.clone()),
            Writer::Him => None,
        };
        let root = match (given(start.repository.as_deref()), &job) {
            (Some(named), _) => self.run_repository(&named)?,
            (None, Some(job)) => self.job_repository(job).await.ok_or_else(|| self.hosted_refusal(REPOSITORY, "this job stands in no repository Fleet serves; name `repository`"))?,
            (None, None) => return Err(self.hosted_refusal(REPOSITORY, "name `repository`, whose Requests file holds the environment")),
        };
        let environments = self.round_environments(&root, job.as_deref()).await?;
        let now = Instant::carried(self.now().as_str());
        let mut store = self.store().lock().await;
        let projects = self.case_projects(&store, &writer, start.project.as_deref())?;
        let suite = self.feature_library().case_suite(&store, &projects, start.feature.as_deref(), start.sub_project.as_deref())?;
        let cases = self.feature_library().suite_histories(&store, &suite)?;
        let opened = RoundOpened {
            id: self.mint().ulid().as_str().to_lowercase(),
            project: suite.project.clone(),
            feature: given(start.feature.as_deref()).filter(|_| !suite.feature_id.is_empty()),
            sub_project: some(suite.sub_project.clone()),
            release: start.release.trim().to_string(),
            expected_version: start.expected_version.trim().to_string(),
            repository: root,
            environment: start.environment.trim().to_string(),
            started_by: job.map(SessionId::carried),
            at: now,
        };
        let round = round_started(opened, &cases, &environments).map_err(|why| self.feature_library().round_refused(why))?;
        store.keep_uat_round(&round_kept(&round, &suite)).map_err(|why| self.ledger_fault(why))?;
        Ok(round)
    }

    /// `get_uat_round`.
    pub(super) async fn uat_round_got(&self, id: String) -> Result<UatRound, Refusal> {
        let store = self.store().lock().await;
        self.feature_library().round_read(&store, &id)
    }

    /// `list_uat_rounds`: newest first, a project's or one suite's.
    pub(super) async fn uat_rounds_listed(&self, caller: Option<api::Caller>, list: ListUatRounds) -> Result<UatRounds, Refusal> {
        let store = self.store().lock().await;
        let (feature, sub_project) = (given(list.feature.as_deref()), given(list.sub_project.as_deref()));
        let mut kept = Vec::new();
        for project in self.feature_library().projects_asked(&store, list.project.as_deref(), &self.projects_held(), || caller.and_then(|caller| self.session_holding(&caller)))? {
            let feature_id = match &feature {
                Some(slug) => match Loaded::read(&store, &project).map_err(|why| self.ledger_fault(why))?.feature_named(slug) {
                    Some(found) => Some(found.id.clone()),
                    None => continue,
                },
                None => None,
            };
            kept.extend(store.uat_rounds_of(&project, feature_id.as_deref(), sub_project.as_deref()).map_err(|why| self.ledger_fault(why))?);
        }
        kept.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        let rounds = kept.into_iter().map(|one| round_on_the_wire(&store, one)).collect::<Result<_, _>>().map_err(|why| self.ledger_fault(why))?;
        Ok(UatRounds { rounds })
    }

    /// `trim_round_case`.
    pub(super) async fn round_case_trimmed(&self, caller: Option<api::Caller>, trim: TrimRoundCase) -> Result<UatRound, Refusal> {
        let mut store = self.store().lock().await;
        self.case_writer(&store, caller, trim.session_id.as_ref())?;
        let mut round = self.feature_library().round_read(&store, &trim.round)?;
        let case = trim.case.trim();
        trimmed(&mut round, case, trim.trimmed).map_err(|why| self.feature_library().round_refused(why))?;
        store.trim_round_case(&round.id, case, trim.trimmed).map_err(|why| self.ledger_fault(why))?;
        Ok(round)
    }

    /// `record_case_result`: only the round's newest session keeps a result, and only for its own cases.
    pub(super) async fn case_result_recorded(&self, caller: Option<api::Caller>, record: RecordCaseResult) -> Result<UatRound, Refusal> {
        let at = Instant::carried(self.now().as_str());
        let mut store = self.store().lock().await;
        let job = match self.case_writer(&store, caller, record.session_id.as_ref())? {
            Writer::Job(job) => job,
            Writer::Him => return Err(self.hosted_refusal("fleet.uat_session_not_running", "a round's session job records its results")),
        };
        let mut round = self.feature_library().round_read(&store, &record.round)?;
        let record = RecordCaseResult { case: record.case.trim().to_string(), ..record };
        result_kept(&mut round, &record, &SessionId::carried(job.clone()), at.clone()).map_err(|why| self.feature_library().round_refused(why))?;
        let latest = round.cases.iter().find(|one| one.case == record.case).and_then(|one| one.latest.as_ref());
        let steps = latest.map(|run| ipc::encode(&run.steps)).transpose().map_err(|why| self.hosted_fault("fleet.uat_evidence_unwritable", &why.to_string()))?.unwrap_or_default();
        let note = latest.map(|run| run.note.clone()).unwrap_or_default();
        let run = KeptCaseRun { round: round.id.clone(), case_id: record.case.clone(), session_id: job, result: result_name(record.result).to_string(), note, steps, at: at.as_str().to_string() };
        store.keep_case_run(&run).map_err(|why| self.ledger_fault(why))?;
        Ok(round)
    }

    /// `waive_round_case`.
    pub(super) async fn round_case_waived(&self, caller: Option<api::Caller>, waive: WaiveRoundCase) -> Result<UatRound, Refusal> {
        self.feature_library().his_alone(caller.as_ref(), "waives a case")?;
        let at = Instant::carried(self.now().as_str());
        let mut store = self.store().lock().await;
        let mut round = self.feature_library().round_read(&store, &waive.round)?;
        let case = waive.case.trim();
        waived(&mut round, case, &waive.reason, at.clone()).map_err(|why| self.feature_library().round_refused(why))?;
        store.waive_round_case(&round.id, case, waive.reason.trim(), at.as_str()).map_err(|why| self.ledger_fault(why))?;
        Ok(round)
    }

    /// `sign_off_uat_round`. **The round is frozen from then.**
    pub(super) async fn uat_round_signed_off(&self, caller: Option<api::Caller>, sign: SignOffUatRound) -> Result<UatRound, Refusal> {
        self.feature_library().his_alone(caller.as_ref(), "signs a round off")?;
        let at = Instant::carried(self.now().as_str());
        let mut store = self.store().lock().await;
        let mut round = self.feature_library().round_read(&store, &sign.round)?;
        signed_off(&mut round, at.clone()).map_err(|why| self.feature_library().round_refused(why))?;
        store.sign_off_uat_round(&round.id, at.as_str()).map_err(|why| self.ledger_fault(why))?;
        drop(store);
        self.ideas_done_by_round(&round).await;
        Ok(round)
    }
}
