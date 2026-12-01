//! UAT rounds, served: each act reads the round from the store, applies one of `crate::uat_rounds`' rules, and keeps
//! what it changed. `docs/practices/protocol/uat-rounds.md`.
//!
//! In the library because a round is a suite of a feature or a sub project, found as its test cases are. **Who calls is
//! read off the call**, as it is for a test case: a call no connection places is his from Bridge, any other a Job's. A
//! waiver and a sign-off are his alone.

use api::Refusal;
use ipc::{
    CaseResult, CaseRun, EnvironmentChange, Instant, RoundCase, RoundSession, SessionId, SessionKind, SetUpCheck,
    StepEvidence, TestCaseHistory, UatRound, UatSetUp, Waiver, WireError,
};
use store::{KeptCaseRun, KeptRound, KeptRoundCase, KeptRoundSession, KeptSetUp, Store};

use super::reading::Loaded;
use super::test_cases::{history_of, Suite};
use crate::Library;
use crate::uat_rounds::RoundRefused;

pub const UNKNOWN: &str = "fleet.uat_round_unknown";
pub const HIS: &str = "fleet.uat_round_his";
pub const BLANK: &str = "fleet.uat_round_blank";
pub const REPOSITORY: &str = "fleet.uat_round_repository";

pub fn result_name(result: CaseResult) -> &'static str {
    match result {
        CaseResult::Passed => "passed",
        CaseResult::Failed => "failed",
        CaseResult::Blocked => "blocked",
    }
}

pub fn result_of(name: &str) -> CaseResult {
    match name {
        "passed" => CaseResult::Passed,
        "failed" => CaseResult::Failed,
        _ => CaseResult::Blocked,
    }
}

pub fn kind_name(kind: SessionKind) -> &'static str {
    match kind {
        SessionKind::Full => "full",
        SessionKind::Retest => "retest",
    }
}

pub fn kind_of(name: &str) -> SessionKind {
    match name {
        "retest" => SessionKind::Retest,
        _ => SessionKind::Full,
    }
}

pub fn given(text: Option<&str>) -> Option<String> {
    text.map(str::trim).filter(|text| !text.is_empty()).map(str::to_string)
}

pub fn some(text: String) -> Option<String> {
    Some(text).filter(|text| !text.is_empty())
}

pub fn run_on_the_wire(run: KeptCaseRun) -> CaseRun {
    // The evidence is kept as the wire wrote it; a row that will not read keeps the result without it.
    let steps: Vec<StepEvidence> = ipc::decode("a case's evidence", run.steps.as_bytes()).unwrap_or_default();
    CaseRun { session: SessionId::carried(run.session_id), result: result_of(&run.result), note: run.note, steps, at: Instant::carried(run.at) }
}

pub fn case_on_the_wire(case: KeptRoundCase) -> RoundCase {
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
pub fn set_up_on_the_wire(kept: KeptSetUp) -> UatSetUp {
    let checks: Vec<SetUpCheck> = ipc::decode("a Set up's checks", kept.checks.as_bytes()).unwrap_or_default();
    UatSetUp { at: Instant::carried(kept.at), session: some(kept.session_id).map(SessionId::carried), checks }
}

/// A kept round as the wire carries it: its feature by slug.
pub fn round_on_the_wire(store: &Store, kept: KeptRound) -> Result<UatRound, store::WriteError> {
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
pub fn round_kept(round: &UatRound, suite: &Suite) -> KeptRound {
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

pub fn session_kept(session: &RoundSession) -> KeptRoundSession {
    KeptRoundSession { session_id: session.session.as_str().to_string(), kind: kind_name(session.kind).to_string(), cases: session.cases.clone(), started_at: session.started_at.as_str().to_string() }
}

impl Library {
    /// A rule's refusal, under its code: 409 for a signed-off round, 422 for the rest.
    pub fn round_refused(&self, why: RoundRefused) -> Refusal {
        let error = WireError::raised(why.code(), why.to_string(), self.ctx.run_id());
        match why {
            RoundRefused::Frozen => Refusal::IllegalMove(error),
            _ => Refusal::Unacceptable(error),
        }
    }
}

impl Library {
    /// One round, whole, as the wire carries it. 404 for an id Fleet does not hold.
    pub fn round_read(&self, store: &Store, id: &str) -> Result<UatRound, Refusal> {
        let id = id.trim();
        let kept = store.uat_round(id).map_err(|why| self.ctx.unwritten(why))?;
        let kept = kept.ok_or_else(|| Refusal::NotFound(WireError::raised(UNKNOWN, format!("no UAT round `{id}`"), self.ctx.run_id())))?;
        round_on_the_wire(store, kept).map_err(|why| self.ctx.unwritten(why))
    }
}

impl Library {
    /// The suite's cases he has confirmed, with their versions: a feature's, or a sub project's own and those of each
    /// feature its Jobs touched.
    pub fn suite_histories(&self, store: &Store, suite: &Suite) -> Result<Vec<TestCaseHistory>, Refusal> {
        let mut kept = store.test_cases_of(&suite.project, &suite.feature_id, &suite.sub_project).map_err(|why| self.ctx.unwritten(why))?;
        if !suite.sub_project.is_empty() {
            let sub = store.sub_project(&suite.sub_project).map_err(|why| self.ctx.unwritten(why))?;
            let loaded = Loaded::read(store, &suite.project).map_err(|why| self.ctx.unwritten(why))?;
            for slug in sub.map(|sub| sub.features).unwrap_or_default() {
                if let Some(feature) = loaded.feature_named(&slug) {
                    kept.extend(store.test_cases_of(&suite.project, &feature.id, "").map_err(|why| self.ctx.unwritten(why))?);
                }
            }
        }
        let mut histories = Vec::new();
        for case in kept {
            if let Some(history) = history_of(store, case).map_err(|why| self.ctx.unwritten(why))?.filter(|history| history.case.runnable.is_some()) {
                histories.push(history);
            }
        }
        Ok(histories)
    }
}

impl Library {
    /// His alone: any call a connection places is refused, a project's session's too.
    pub fn his_alone(&self, caller: Option<&api::Caller>, act: &str) -> Result<(), Refusal> {
        match caller {
            Some(_) => Err(self.refused(HIS, &format!("only the person {act}, from Bridge"))),
            None => Ok(()),
        }
    }
}
