//! A UAT round's rules, as functions over the round: which cases a round pins, which a session runs, what a result
//! may change, and when he may sign it off. Fleet reads the round from the store, applies one of these, and keeps what
//! it answers. `docs/concepts/uat-rounds.md`.
//!
//! **A signed-off round is frozen**: every rule here that changes a round refuses one with a sign-off.

use ipc::{CaseResult, CaseRun, Instant, RecordCaseResult, RecordEnvironmentChange, RequestEnvironment, RoundCase, RoundSession, SessionId, SessionKind, TestCaseHistory, UatRound, Waiver};

/// The environment `named` as a UAT round's: **a production one is refused**, and so is a name no
/// environment has.
pub fn round_environment<'a>(environments: &'a [RequestEnvironment], named: &str) -> Result<&'a RequestEnvironment, String> {
    let environment = environments
        .iter()
        .find(|one| one.name == named)
        .ok_or_else(|| format!("there is no environment {named:?}"))?;
    match environment.production {
        true => Err(format!("{named} is marked production, and a round never runs against production")),
        false => Ok(environment),
    }
}

/// Why a rule refused. `code` is what Fleet answers it under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoundRefused {
    /// The environment is not there, or is marked production.
    Environment(String),
    /// The suite holds no case he has confirmed.
    NoCases,
    /// He signed the round off.
    Frozen,
    /// No case of the round has this id.
    CaseUnknown(String),
    /// The session is not one of the round's.
    SessionUnknown(String),
    /// A session other than the round's newest.
    NotNewest(String),
    /// The session does not run this case.
    NotInSession { case: String },
    /// A result names no step.
    NoEvidence,
    /// Every case passed or is waived, so a retest has nothing to run.
    NothingToRun,
    /// Sign-off waits on these cases, each as `feature number`, or its number alone in a sub project's own suite.
    NotReady { open: Vec<String> },
    /// A passed case is not waived.
    Passed { case: String },
    /// A waiver gives its reason.
    NoReason,
    /// A case that has run stays in the round, so a failure is waived by him and never trimmed away.
    Ran { case: String },
    /// No change of the round has this id.
    ChangeUnknown(i64),
    /// A put-back says how.
    NoPutBack,
    /// A change of the session's own says what changed.
    NoChange,
}

impl RoundRefused {
    pub fn code(&self) -> &'static str {
        match self {
            RoundRefused::Environment(_) => "fleet.uat_environment",
            RoundRefused::NoCases => "fleet.uat_no_cases",
            RoundRefused::Frozen => "fleet.uat_round_signed_off",
            RoundRefused::CaseUnknown(_) => "fleet.uat_case_unknown",
            RoundRefused::SessionUnknown(_) | RoundRefused::NotNewest(_) => "fleet.uat_session_not_running",
            RoundRefused::NotInSession { .. } => "fleet.uat_case_not_in_session",
            RoundRefused::NoEvidence => "fleet.uat_no_evidence",
            RoundRefused::NothingToRun => "fleet.uat_nothing_to_run",
            RoundRefused::NotReady { .. } => "fleet.uat_not_ready",
            RoundRefused::Passed { .. } => "fleet.uat_case_passed",
            RoundRefused::NoReason => "fleet.uat_no_reason",
            RoundRefused::Ran { .. } => "fleet.uat_case_ran",
            RoundRefused::ChangeUnknown(_) => "fleet.uat_change_unknown",
            RoundRefused::NoPutBack => "fleet.uat_no_put_back",
            RoundRefused::NoChange => "fleet.uat_no_change",
        }
    }
}

impl std::fmt::Display for RoundRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RoundRefused::Environment(why) => write!(f, "{why}"),
            RoundRefused::NoCases => write!(f, "the suite has no case the person has confirmed, so a round has nothing to run"),
            RoundRefused::Frozen => write!(f, "the round is signed off, and nothing in it changes"),
            RoundRefused::CaseUnknown(case) => write!(f, "the round has no case `{case}`"),
            RoundRefused::SessionUnknown(session) => write!(f, "job `{session}` is not a session of this round"),
            RoundRefused::NotNewest(session) => write!(f, "job `{session}` is an earlier session of this round; only the newest keeps results"),
            RoundRefused::NotInSession { case } => write!(f, "this session does not run case `{case}`"),
            RoundRefused::NoEvidence => write!(f, "a result keeps the evidence of at least one step in `steps`"),
            RoundRefused::NothingToRun => write!(f, "every case passed or is waived, so a retest has nothing to run"),
            RoundRefused::NotReady { open } => write!(f, "sign-off waits until every case passed or is waived; still open: {}", open.join(", ")),
            RoundRefused::Passed { case } => write!(f, "case `{case}` passed, so it needs no waiver"),
            RoundRefused::NoReason => write!(f, "a waiver gives its reason"),
            RoundRefused::Ran { case } => write!(f, "case `{case}` has run, so it stays in the round; the person may waive it"),
            RoundRefused::ChangeUnknown(id) => write!(f, "the round has no change {id}"),
            RoundRefused::NoPutBack => write!(f, "a put-back says how the change was put back, in `put_back`"),
            RoundRefused::NoChange => write!(f, "a change says what changed, in `what`, or names one Fleet logged in `change`"),
        }
    }
}

/// What a round starts with, beside the suite's cases.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoundOpened {
    pub id: String,
    pub project: String,
    pub feature: Option<String>,
    pub sub_project: Option<String>,
    pub release: String,
    pub expected_version: String,
    pub repository: String,
    pub environment: String,
    pub started_by: Option<SessionId>,
    pub at: Instant,
}

/// A round of the suite's cases, each pinned at the newest version he confirmed. **A case he has confirmed no version
/// of is left out**, so a round never runs what he has not read; a production environment starts no round.
pub fn round_started(opened: RoundOpened, cases: &[TestCaseHistory], environments: &[RequestEnvironment]) -> Result<UatRound, RoundRefused> {
    round_environment(environments, &opened.environment).map_err(RoundRefused::Environment)?;
    let mut pinned: Vec<RoundCase> = cases
        .iter()
        .filter_map(|history| {
            let (case, version) = (&history.case, history.case.runnable?);
            let title = history.versions.iter().find(|one| one.version == version)?.words.title.clone();
            Some(RoundCase { case: case.id.clone(), number: case.number, feature: case.feature.clone(), title, version, trimmed: false, latest: None, waiver: None })
        })
        .collect();
    if pinned.is_empty() {
        return Err(RoundRefused::NoCases);
    }
    pinned.sort_by(|a, b| (&a.feature, a.number).cmp(&(&b.feature, b.number)));
    Ok(UatRound {
        id: opened.id,
        project: opened.project,
        feature: opened.feature,
        sub_project: opened.sub_project,
        release: opened.release,
        expected_version: opened.expected_version,
        repository: opened.repository,
        environment: opened.environment,
        started_at: opened.at,
        started_by: opened.started_by,
        cases: pinned,
        sessions: Vec::new(),
        changes: Vec::new(),
        set_up: None,
        signed_off_at: None,
    })
}

fn unfrozen(round: &UatRound) -> Result<(), RoundRefused> {
    match round.signed_off_at {
        Some(_) => Err(RoundRefused::Frozen),
        None => Ok(()),
    }
}

/// Whether a case still needs running: not trimmed, not waived, and not passed at its newest run.
fn open(case: &RoundCase) -> bool {
    !case.trimmed && case.waiver.is_none() && case.latest.as_ref().map(|run| run.result) != Some(CaseResult::Passed)
}

/// The round's next session: the first runs every case not trimmed, and each after it only the cases still failed,
/// blocked or never run. Kept on the round, and answered.
pub fn session_begun(round: &mut UatRound, session: SessionId, at: Instant) -> Result<RoundSession, RoundRefused> {
    unfrozen(round)?;
    let kind = match round.sessions.is_empty() {
        true => SessionKind::Full,
        false => SessionKind::Retest,
    };
    let cases: Vec<String> = round.cases.iter().filter(|case| open(case)).map(|case| case.case.clone()).collect();
    if cases.is_empty() {
        return Err(RoundRefused::NothingToRun);
    }
    let begun = RoundSession { session, kind, cases, started_at: at };
    round.sessions.push(begun.clone());
    Ok(begun)
}

/// The newest session's result for one of its cases, with each step's evidence. It is the case's latest run.
pub fn result_kept(round: &mut UatRound, record: &RecordCaseResult, session: &SessionId, at: Instant) -> Result<(), RoundRefused> {
    unfrozen(round)?;
    let newest = round.sessions.last().ok_or_else(|| RoundRefused::SessionUnknown(session.as_str().to_string()))?;
    if &newest.session != session {
        return Err(match round.sessions.iter().any(|one| &one.session == session) {
            true => RoundRefused::NotNewest(session.as_str().to_string()),
            false => RoundRefused::SessionUnknown(session.as_str().to_string()),
        });
    }
    if !newest.cases.contains(&record.case) {
        return match round.cases.iter().any(|one| one.case == record.case) {
            true => Err(RoundRefused::NotInSession { case: record.case.clone() }),
            false => Err(RoundRefused::CaseUnknown(record.case.clone())),
        };
    }
    if record.steps.is_empty() {
        return Err(RoundRefused::NoEvidence);
    }
    let case = round.cases.iter_mut().find(|one| one.case == record.case).ok_or_else(|| RoundRefused::CaseUnknown(record.case.clone()))?;
    case.latest = Some(CaseRun { session: session.clone(), result: record.result, note: record.note.trim().to_string(), steps: record.steps.clone(), at });
    Ok(())
}

/// Leaves a case out of the round, or puts it back. Only before it has run, since a result is the round's record.
pub fn trimmed(round: &mut UatRound, case: &str, trimmed: bool) -> Result<(), RoundRefused> {
    unfrozen(round)?;
    let found = round.cases.iter_mut().find(|one| one.case == case).ok_or_else(|| RoundRefused::CaseUnknown(case.to_string()))?;
    if found.latest.is_some() {
        return Err(RoundRefused::Ran { case: case.to_string() });
    }
    found.trimmed = trimmed;
    Ok(())
}

/// His waiver of a case that has not passed, with its reason.
pub fn waived(round: &mut UatRound, case: &str, reason: &str, at: Instant) -> Result<(), RoundRefused> {
    unfrozen(round)?;
    let found = round.cases.iter_mut().find(|one| one.case == case).ok_or_else(|| RoundRefused::CaseUnknown(case.to_string()))?;
    if found.latest.as_ref().map(|run| run.result) == Some(CaseResult::Passed) {
        return Err(RoundRefused::Passed { case: case.to_string() });
    }
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(RoundRefused::NoReason);
    }
    found.waiver = Some(Waiver { reason: reason.to_string(), at });
    Ok(())
}

/// The cases sign-off still waits on, as `feature number`.
fn still_open(round: &UatRound) -> Vec<String> {
    let named = |case: &RoundCase| match &case.feature {
        Some(feature) => format!("{feature} {}", case.number),
        None => case.number.to_string(),
    };
    round.cases.iter().filter(|case| open(case)).map(named).collect()
}

/// Whether every case not trimmed has passed or is waived.
pub fn sign_off_ready(round: &UatRound) -> bool {
    round.signed_off_at.is_none() && still_open(round).is_empty()
}

/// His sign-off, which freezes the round.
pub fn signed_off(round: &mut UatRound, at: Instant) -> Result<(), RoundRefused> {
    unfrozen(round)?;
    let open = still_open(round);
    if !open.is_empty() {
        return Err(RoundRefused::NotReady { open });
    }
    round.signed_off_at = Some(at);
    Ok(())
}

/// What a session said of a change to the environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeSaid {
    /// How a change the round logged was put back.
    PutBack { id: i64, put_back: String },
    /// A change it made outside the app's screens, and how it was put back where it says.
    Own { what: String, put_back: String },
}

/// A session's word on a change: any session of the round may say it, until he signs the round off.
pub fn change_said(round: &UatRound, session: &SessionId, record: &RecordEnvironmentChange) -> Result<ChangeSaid, RoundRefused> {
    unfrozen(round)?;
    if !round.sessions.iter().any(|one| &one.session == session) {
        return Err(RoundRefused::SessionUnknown(session.as_str().to_string()));
    }
    let put_back = record.put_back.trim().to_string();
    match record.change {
        Some(id) if !round.changes.iter().any(|one| one.id == id) => Err(RoundRefused::ChangeUnknown(id)),
        Some(_) if put_back.is_empty() => Err(RoundRefused::NoPutBack),
        Some(id) => Ok(ChangeSaid::PutBack { id, put_back }),
        None if record.what.trim().is_empty() => Err(RoundRefused::NoChange),
        None => Ok(ChangeSaid::Own { what: record.what.trim().to_string(), put_back }),
    }
}
