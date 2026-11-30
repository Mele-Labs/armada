//! UAT rounds, served: each act reads the round from the store, applies one of `crate::uat_rounds`' rules, and keeps
//! what it changed. `docs/practices/protocol/uat-rounds.md`.
//!
//! In the library because a round is a suite of a feature or a sub project, found as its test cases are. **Who calls is
//! read off the call**, as it is for a test case: a call no connection places is his from Bridge, any other a Job's. A
//! waiver and a sign-off are his alone.

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::Refusal;
use ipc::{
    CaseResult, CaseRun, EnvironmentChange, Instant, ListUatRounds, RecordCaseResult, RoundCase, RoundSession, SessionId, SessionKind, SetUpCheck, SignOffUatRound, StartUatRound,
    StepEvidence, TestCaseHistory, TrimRoundCase, UatRound, UatRounds, UatSetUp, Waiver, WaiveRoundCase, WireError,
};
use store::{KeptCaseRun, KeptRound, KeptRoundCase, KeptRoundSession, KeptSetUp, Store};

use super::reading::Loaded;
use super::test_cases::{history_of, Suite, Writer};
use crate::daemon::Fleet;
use crate::uat_rounds::{result_kept, round_started, signed_off, trimmed, waived, RoundOpened, RoundRefused};

pub(super) const UNKNOWN: &str = "fleet.uat_round_unknown";
const HIS: &str = "fleet.uat_round_his";
const BLANK: &str = "fleet.uat_round_blank";
pub(super) const REPOSITORY: &str = "fleet.uat_round_repository";

pub(super) fn result_name(result: CaseResult) -> &'static str {
    match result {
        CaseResult::Passed => "passed",
        CaseResult::Failed => "failed",
        CaseResult::Blocked => "blocked",
    }
}

fn result_of(name: &str) -> CaseResult {
    match name {
        "passed" => CaseResult::Passed,
        "failed" => CaseResult::Failed,
        _ => CaseResult::Blocked,
    }
}

pub(super) fn kind_name(kind: SessionKind) -> &'static str {
    match kind {
        SessionKind::Full => "full",
        SessionKind::Retest => "retest",
    }
}

fn kind_of(name: &str) -> SessionKind {
    match name {
        "retest" => SessionKind::Retest,
        _ => SessionKind::Full,
    }
}

fn given(text: Option<&str>) -> Option<String> {
    text.map(str::trim).filter(|text| !text.is_empty()).map(str::to_string)
}

fn some(text: String) -> Option<String> {
    Some(text).filter(|text| !text.is_empty())
}

fn run_on_the_wire(run: KeptCaseRun) -> CaseRun {
    // The evidence is kept as the wire wrote it; a row that will not read keeps the result without it.
    let steps: Vec<StepEvidence> = ipc::decode("a case's evidence", run.steps.as_bytes()).unwrap_or_default();
    CaseRun { session: SessionId::carried(run.session_id), result: result_of(&run.result), note: run.note, steps, at: Instant::carried(run.at) }
}

fn case_on_the_wire(case: KeptRoundCase) -> RoundCase {
    RoundCase {
        case: case.case_id,
        number: case.number,
        feature: some(case.feature),
        title: case.title,
        version: case.version,
        trimmed: case.trimmed,
        latest: case.latest.map(run_on_the_wire),
        waiver: case.waived_at.map(|at| Waiver { reason: case.waiver, at: Instant::carried(at) }),
    }
}

/// A kept Set up as the wire carries it. Checks that will not read are left out.
fn set_up_on_the_wire(kept: KeptSetUp) -> UatSetUp {
    let checks: Vec<SetUpCheck> = ipc::decode("a Set up's checks", kept.checks.as_bytes()).unwrap_or_default();
    UatSetUp { at: Instant::carried(kept.at), session: some(kept.session_id).map(SessionId::carried), checks }
}

/// A kept round as the wire carries it: its feature by slug.
pub(super) fn round_on_the_wire(store: &Store, kept: KeptRound) -> Result<UatRound, store::WriteError> {
    let feature = match kept.feature_id.is_empty() {
        true => None,
        false => store.feature_by_id(&kept.feature_id)?.map(|feature| feature.slug),
    };
    let set_up = store.uat_set_up(&kept.id)?.map(set_up_on_the_wire);
    Ok(UatRound {
        id: kept.id,
        project: kept.project,
        feature,
        sub_project: some(kept.sub_project),
        release: kept.release,
        expected_version: kept.expected_version,
        repository: kept.repository,
        environment: kept.environment,
        started_at: Instant::carried(kept.started_at),
        started_by: some(kept.started_by).map(SessionId::carried),
        cases: kept.cases.into_iter().map(case_on_the_wire).collect(),
        sessions: kept
            .sessions
            .into_iter()
            .map(|one| RoundSession { session: SessionId::carried(one.session_id), kind: kind_of(&one.kind), cases: one.cases, started_at: Instant::carried(one.started_at) })
            .collect(),
        changes: kept
            .changes
            .into_iter()
            .map(|one| EnvironmentChange { id: one.id, session: SessionId::carried(one.session_id), what: one.what, ran: some(one.ran), put_back: one.put_back, at: Instant::carried(one.at) })
            .collect(),
        set_up,
        signed_off_at: kept.signed_off_at.map(Instant::carried),
    })
}

/// A new round as the store keeps it, under the suite's feature id.
fn round_kept(round: &UatRound, suite: &Suite) -> KeptRound {
    KeptRound {
        id: round.id.clone(),
        project: round.project.clone(),
        feature_id: suite.feature_id.clone(),
        sub_project: suite.sub_project.clone(),
        release: round.release.clone(),
        expected_version: round.expected_version.clone(),
        repository: round.repository.clone(),
        environment: round.environment.clone(),
        started_at: round.started_at.as_str().to_string(),
        started_by: round.started_by.as_ref().map(|id| id.as_str().to_string()).unwrap_or_default(),
        signed_off_at: None,
        cases: round
            .cases
            .iter()
            .map(|case| KeptRoundCase {
                case_id: case.case.clone(),
                number: case.number,
                feature: case.feature.clone().unwrap_or_default(),
                title: case.title.clone(),
                version: case.version,
                trimmed: case.trimmed,
                waiver: String::new(),
                waived_at: None,
                latest: None,
            })
            .collect(),
        sessions: Vec::new(),
        changes: Vec::new(),
    }
}

pub(super) fn session_kept(session: &RoundSession) -> KeptRoundSession {
    KeptRoundSession { session_id: session.session.as_str().to_string(), kind: kind_name(session.kind).to_string(), cases: session.cases.clone(), started_at: session.started_at.as_str().to_string() }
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
    /// A rule's refusal, under its code: 409 for a signed-off round, 422 for the rest.
    pub(super) fn round_refused(&self, why: RoundRefused) -> Refusal {
        let error = WireError::raised(why.code(), why.to_string(), self.run_id());
        match why {
            RoundRefused::Frozen => Refusal::IllegalMove(error),
            _ => Refusal::Unacceptable(error),
        }
    }

    /// One round, whole, as the wire carries it. 404 for an id Fleet does not hold.
    pub(super) fn round_read(&self, store: &Store, id: &str) -> Result<UatRound, Refusal> {
        let id = id.trim();
        let kept = store.uat_round(id).map_err(|why| self.ledger_fault(why))?;
        let kept = kept.ok_or_else(|| Refusal::NotFound(WireError::raised(UNKNOWN, format!("no UAT round `{id}`"), self.run_id())))?;
        round_on_the_wire(store, kept).map_err(|why| self.ledger_fault(why))
    }

    /// The suite's cases he has confirmed, with their versions: a feature's, or a sub project's own and those of each
    /// feature its Jobs touched.
    fn suite_histories(&self, store: &Store, suite: &Suite) -> Result<Vec<TestCaseHistory>, Refusal> {
        let mut kept = store.test_cases_of(&suite.project, &suite.feature_id, &suite.sub_project).map_err(|why| self.ledger_fault(why))?;
        if !suite.sub_project.is_empty() {
            let sub = store.sub_project(&suite.sub_project).map_err(|why| self.ledger_fault(why))?;
            let loaded = Loaded::read(store, &suite.project).map_err(|why| self.ledger_fault(why))?;
            for slug in sub.map(|sub| sub.features).unwrap_or_default() {
                if let Some(feature) = loaded.feature_named(&slug) {
                    kept.extend(store.test_cases_of(&suite.project, &feature.id, "").map_err(|why| self.ledger_fault(why))?);
                }
            }
        }
        let mut histories = Vec::new();
        for case in kept {
            if let Some(history) = history_of(store, case).map_err(|why| self.ledger_fault(why))?.filter(|history| history.case.runnable.is_some()) {
                histories.push(history);
            }
        }
        Ok(histories)
    }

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
        let suite = self.case_suite(&store, &projects, start.feature.as_deref(), start.sub_project.as_deref())?;
        let cases = self.suite_histories(&store, &suite)?;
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
        let round = round_started(opened, &cases, &environments).map_err(|why| self.round_refused(why))?;
        store.keep_uat_round(&round_kept(&round, &suite)).map_err(|why| self.ledger_fault(why))?;
        Ok(round)
    }

    /// `get_uat_round`.
    pub(super) async fn uat_round_got(&self, id: String) -> Result<UatRound, Refusal> {
        let store = self.store().lock().await;
        self.round_read(&store, &id)
    }

    /// `list_uat_rounds`: newest first, a project's or one suite's.
    pub(super) async fn uat_rounds_listed(&self, caller: Option<api::Caller>, list: ListUatRounds) -> Result<UatRounds, Refusal> {
        let store = self.store().lock().await;
        let (feature, sub_project) = (given(list.feature.as_deref()), given(list.sub_project.as_deref()));
        let mut kept = Vec::new();
        for project in self.projects_asked(&store, caller, list.project.as_deref())? {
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
        let mut round = self.round_read(&store, &trim.round)?;
        let case = trim.case.trim();
        trimmed(&mut round, case, trim.trimmed).map_err(|why| self.round_refused(why))?;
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
        let mut round = self.round_read(&store, &record.round)?;
        let record = RecordCaseResult { case: record.case.trim().to_string(), ..record };
        result_kept(&mut round, &record, &SessionId::carried(job.clone()), at.clone()).map_err(|why| self.round_refused(why))?;
        let latest = round.cases.iter().find(|one| one.case == record.case).and_then(|one| one.latest.as_ref());
        let steps = latest.map(|run| ipc::encode(&run.steps)).transpose().map_err(|why| self.hosted_fault("fleet.uat_evidence_unwritable", &why.to_string()))?.unwrap_or_default();
        let note = latest.map(|run| run.note.clone()).unwrap_or_default();
        let run = KeptCaseRun { round: round.id.clone(), case_id: record.case.clone(), session_id: job, result: result_name(record.result).to_string(), note, steps, at: at.as_str().to_string() };
        store.keep_case_run(&run).map_err(|why| self.ledger_fault(why))?;
        Ok(round)
    }

    /// His alone: any call a connection places is refused, the Operator's too.
    fn his_alone(&self, caller: Option<&api::Caller>, act: &str) -> Result<(), Refusal> {
        match caller {
            Some(_) => Err(self.hosted_refusal(HIS, &format!("only the person {act}, from Bridge"))),
            None => Ok(()),
        }
    }

    /// `waive_round_case`.
    pub(super) async fn round_case_waived(&self, caller: Option<api::Caller>, waive: WaiveRoundCase) -> Result<UatRound, Refusal> {
        self.his_alone(caller.as_ref(), "waives a case")?;
        let at = Instant::carried(self.now().as_str());
        let mut store = self.store().lock().await;
        let mut round = self.round_read(&store, &waive.round)?;
        let case = waive.case.trim();
        waived(&mut round, case, &waive.reason, at.clone()).map_err(|why| self.round_refused(why))?;
        store.waive_round_case(&round.id, case, waive.reason.trim(), at.as_str()).map_err(|why| self.ledger_fault(why))?;
        Ok(round)
    }

    /// `sign_off_uat_round`. **The round is frozen from then.**
    pub(super) async fn uat_round_signed_off(&self, caller: Option<api::Caller>, sign: SignOffUatRound) -> Result<UatRound, Refusal> {
        self.his_alone(caller.as_ref(), "signs a round off")?;
        let at = Instant::carried(self.now().as_str());
        let mut store = self.store().lock().await;
        let mut round = self.round_read(&store, &sign.round)?;
        signed_off(&mut round, at.clone()).map_err(|why| self.round_refused(why))?;
        store.sign_off_uat_round(&round.id, at.as_str()).map_err(|why| self.ledger_fault(why))?;
        Ok(round)
    }
}
