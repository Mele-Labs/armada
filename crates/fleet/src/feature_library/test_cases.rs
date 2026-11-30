//! A feature's test cases, and a sub project goal's: a Job drafts or imports them, he confirms them, and an edit is a new
//! version. `docs/concepts/feature-catalog.md`, *Test cases*.
//!
//! **A case runs at the newest version he confirmed**, and none a Job wrote runs before he has. Who writes is read off the
//! call, never claimed: a call no connection places is his from Bridge, and every other is a Job's.

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use api::Refusal;
use ipc::{CaseSource, CheckedBy, ConfirmTestCase, DraftTestCases, ImportTestCases, Instant, ListTestCases, SessionId, TestCase, TestCaseHistory, TestCaseVersion, TestCaseWords, TestCases, TestCasesKept, TestStep, WriteTestCase};
use store::{case_source, KeptCaseStep, KeptCaseVersion, KeptTestCase, SessionState, Store};

use super::reading::Loaded;
use crate::daemon::Fleet;

const SUITE: &str = "fleet.test_case_suite";
const BLANK: &str = "fleet.test_case_blank";
const UNKNOWN: &str = "fleet.test_case_unknown";
const VERSION_UNKNOWN: &str = "fleet.test_case_version_unknown";
const HIS: &str = "fleet.test_case_his";

/// Who is writing: him from Bridge, or a Job.
pub(super) enum Writer {
    Him,
    Job(String),
}

/// Where a case belongs: one feature, or one sub project, with the other empty.
pub(super) struct Suite {
    pub(super) project: String,
    pub(super) feature_id: String,
    pub(super) sub_project: String,
}

fn checked_by_name(by: CheckedBy) -> &'static str {
    match by {
        CheckedBy::Screen => "screen",
        CheckedBy::Log => "log",
        CheckedBy::Request => "request",
        CheckedBy::Command => "command",
    }
}

fn checked_by_of(name: &str) -> CheckedBy {
    match name {
        "log" => CheckedBy::Log,
        "request" => CheckedBy::Request,
        "command" => CheckedBy::Command,
        _ => CheckedBy::Screen,
    }
}

fn source_of(name: &str) -> CaseSource {
    match name {
        case_source::IMPORTED => CaseSource::Imported,
        case_source::WRITTEN => CaseSource::Written,
        _ => CaseSource::Drafted,
    }
}

/// What is missing from `words`, where something is.
fn blank(words: &TestCaseWords) -> Option<&'static str> {
    let empty = |text: &str| text.trim().is_empty();
    if empty(&words.title) {
        Some("a case needs a title")
    } else if words.steps.is_empty() {
        Some("a case needs at least one step")
    } else if words.steps.iter().any(|step| empty(&step.does) || empty(&step.check)) {
        Some("each step says what is done and what its check looks for")
    } else if empty(&words.expected) {
        Some("a case says what passing looks like in `expected`")
    } else {
        None
    }
}

/// The first version of words a writer gave, trimmed, for the store to number.
fn version_of(case_id: &str, words: &TestCaseWords, source: &str, from_where: &str, job: &str, now: &str, confirmed: bool) -> KeptCaseVersion {
    KeptCaseVersion {
        case_id: case_id.to_string(),
        version: 0,
        title: words.title.trim().to_string(),
        preconditions: words.preconditions.trim().to_string(),
        steps: words
            .steps
            .iter()
            .map(|step| KeptCaseStep { does: step.does.trim().to_string(), checked_by: checked_by_name(step.checked_by).to_string(), check: step.check.trim().to_string() })
            .collect(),
        expected: words.expected.trim().to_string(),
        source: source.to_string(),
        from_where: from_where.trim().to_string(),
        job: job.to_string(),
        written_at: now.to_string(),
        confirmed_at: confirmed.then(|| now.to_string()),
    }
}

fn version_on_the_wire(kept: KeptCaseVersion) -> TestCaseVersion {
    let some = |text: String| Some(text).filter(|text| !text.is_empty());
    TestCaseVersion {
        version: kept.version,
        words: TestCaseWords {
            title: kept.title,
            preconditions: kept.preconditions,
            steps: kept.steps.into_iter().map(|step| TestStep { does: step.does, checked_by: checked_by_of(&step.checked_by), check: step.check }).collect(),
            expected: kept.expected,
        },
        source: source_of(&kept.source),
        from: some(kept.from_where),
        job: some(kept.job),
        written_at: Instant::carried(kept.written_at),
        confirmed_at: kept.confirmed_at.map(Instant::carried),
    }
}

/// A case and every version of it, as the wire carries them. `None` for a case with no version, which the store never keeps:
/// a case and its first version are one transaction.
pub(super) fn history_of(store: &Store, case: KeptTestCase) -> Result<Option<TestCaseHistory>, store::WriteError> {
    let versions: Vec<TestCaseVersion> = store.test_case_versions(&case.id)?.into_iter().map(version_on_the_wire).collect();
    let Some(latest) = versions.last().cloned() else {
        return Ok(None);
    };
    let feature = match case.feature_id.is_empty() {
        true => None,
        false => store.feature_by_id(&case.feature_id)?.map(|feature| feature.slug),
    };
    let runnable = versions.iter().filter(|one| one.confirmed_at.is_some()).map(|one| one.version).max();
    let sub_project = Some(case.sub_project).filter(|id| !id.is_empty());
    Ok(Some(TestCaseHistory { case: TestCase { id: case.id, number: case.number, feature, sub_project, latest, runnable }, versions }))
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
    fn case_unknown(&self, id: &str) -> Refusal {
        Refusal::NotFound(ipc::WireError::raised(UNKNOWN, format!("no test case `{id}`"), self.run_id()))
    }

    /// A kept case and its versions, as the wire carries them.
    fn case_history(&self, store: &Store, case: KeptTestCase) -> Result<TestCaseHistory, Refusal> {
        let id = case.id.clone();
        history_of(store, case).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.case_unknown(&id))
    }

    /// Who is calling: a call no connection places and that names no session is his, and any other is a Job's, which must
    /// not have ended.
    pub(super) fn case_writer(&self, store: &Store, caller: Option<api::Caller>, named: Option<&SessionId>) -> Result<Writer, Refusal> {
        if caller.is_none() && named.is_none() {
            return Ok(Writer::Him);
        }
        let job = self.waiting_session(caller, named)?;
        let session = store.session(&job).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.hosted_refusal(BLANK, "a job Fleet knows"))?;
        if session.state == SessionState::Ended {
            return Err(self.closed(&job));
        }
        Ok(Writer::Job(job))
    }

    /// The projects a writer may name a suite in: the one he names, or the Job's, the named one first.
    pub(super) fn case_projects(&self, store: &Store, writer: &Writer, named: Option<&str>) -> Result<Vec<String>, Refusal> {
        match writer {
            Writer::Him => self.projects_asked(store, None, named),
            Writer::Job(job) => {
                let mut projects = self.projects_of_job_in(store, job);
                if let Some(named) = named.map(str::trim).filter(|named| !named.is_empty()) {
                    projects.insert(0, named.to_string());
                }
                Ok(projects)
            }
        }
    }

    /// The suite a call names: one feature by slug, or one sub project by id, in one of `projects`.
    pub(super) fn case_suite(&self, store: &Store, projects: &[String], feature: Option<&str>, sub_project: Option<&str>) -> Result<Suite, Refusal> {
        let given = |text: Option<&str>| text.map(str::trim).filter(|text| !text.is_empty()).map(str::to_string);
        match (given(feature), given(sub_project)) {
            (Some(slug), None) => {
                for project in projects {
                    let loaded = Loaded::read(store, project).map_err(|why| self.ledger_fault(why))?;
                    if let Some(found) = loaded.feature_named(&slug) {
                        return Ok(Suite { project: found.project.clone(), feature_id: found.id.clone(), sub_project: String::new() });
                    }
                }
                Err(self.hosted_refusal(super::reading::UNKNOWN, &format!("no feature `{slug}` in this project")))
            }
            (None, Some(id)) => match store.sub_project(&id).map_err(|why| self.ledger_fault(why))? {
                Some(sub) if projects.contains(&sub.project) => Ok(Suite { project: sub.project, feature_id: String::new(), sub_project: sub.id }),
                _ => Err(self.hosted_refusal(SUITE, &format!("no sub project `{id}` in this project"))),
            },
            _ => Err(self.hosted_refusal(SUITE, "give one of `feature`, a slug, and `sub_project`, an id")),
        }
    }

    /// `draft_test_cases` and `import_test_cases`: new cases of one suite, each waiting for his confirm. **All or none.**
    async fn cases_kept(&self, caller: Option<api::Caller>, session: Option<&SessionId>, project: Option<&str>, suite: (Option<&str>, Option<&str>), cases: &[TestCaseWords], source: &str, from_where: &str) -> Result<TestCasesKept, Refusal> {
        if cases.is_empty() {
            return Err(self.hosted_refusal(BLANK, "give at least one case"));
        }
        if let Some(why) = cases.iter().find_map(blank) {
            return Err(self.hosted_refusal(BLANK, why));
        }
        if source == case_source::IMPORTED && from_where.trim().is_empty() {
            return Err(self.hosted_refusal(BLANK, "an import names what it came from in `from`"));
        }
        let now = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        let job = match self.case_writer(&store, caller, session)? {
            Writer::Job(job) => job,
            Writer::Him => return Err(self.hosted_refusal(BLANK, "a job drafts and imports cases; write yours with `write_test_case`")),
        };
        let projects = self.case_projects(&store, &Writer::Job(job.clone()), project)?;
        let suite = self.case_suite(&store, &projects, suite.0, suite.1)?;
        let new: Vec<(KeptTestCase, KeptCaseVersion)> = cases
            .iter()
            .map(|words| {
                let id = self.mint().ulid().as_str().to_lowercase();
                let case = KeptTestCase { id: id.clone(), project: suite.project.clone(), feature_id: suite.feature_id.clone(), sub_project: suite.sub_project.clone(), number: 0, made_at: now.clone() };
                (case, version_of(&id, words, source, from_where, &job, &now, false))
            })
            .collect();
        let kept = store.add_test_cases(new).map_err(|why| self.ledger_fault(why))?;
        let cases = kept.into_iter().map(|case| self.case_history(&store, case).map(|history| history.case)).collect::<Result<_, _>>()?;
        Ok(TestCasesKept { cases })
    }

    pub(super) async fn test_cases_drafted(&self, caller: Option<api::Caller>, draft: DraftTestCases) -> Result<TestCasesKept, Refusal> {
        let suite = (draft.feature.as_deref(), draft.sub_project.as_deref());
        self.cases_kept(caller, draft.session_id.as_ref(), draft.project.as_deref(), suite, &draft.cases, case_source::DRAFTED, "").await
    }

    pub(super) async fn test_cases_imported(&self, caller: Option<api::Caller>, import: ImportTestCases) -> Result<TestCasesKept, Refusal> {
        let suite = (import.feature.as_deref(), import.sub_project.as_deref());
        self.cases_kept(caller, import.session_id.as_ref(), import.project.as_deref(), suite, &import.cases, case_source::IMPORTED, &import.from).await
    }

    /// `list_test_cases`.
    pub(super) async fn test_cases_listed(&self, caller: Option<api::Caller>, list: ListTestCases) -> Result<TestCases, Refusal> {
        let store = self.store().lock().await;
        let projects = self.projects_asked(&store, caller, list.project.as_deref())?;
        let suite = self.case_suite(&store, &projects, list.feature.as_deref(), list.sub_project.as_deref())?;
        let mut cases = Vec::new();
        for case in store.test_cases_of(&suite.project, &suite.feature_id, &suite.sub_project).map_err(|why| self.ledger_fault(why))? {
            let case = self.case_history(&store, case)?.case;
            if !list.runnable || case.runnable.is_some() {
                cases.push(case);
            }
        }
        Ok(TestCases { cases })
    }

    /// `get_test_case`.
    pub(super) async fn test_case_read(&self, id: String) -> Result<TestCaseHistory, Refusal> {
        let store = self.store().lock().await;
        let case = store.test_case(id.trim()).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.case_unknown(&id))?;
        self.case_history(&store, case)
    }

    /// `write_test_case`: his version is confirmed as he writes it, and a Job's waits for his confirm.
    pub(super) async fn test_case_written(&self, caller: Option<api::Caller>, write: WriteTestCase) -> Result<TestCase, Refusal> {
        if let Some(why) = blank(&write.words) {
            return Err(self.hosted_refusal(BLANK, why));
        }
        let now = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        let writer = self.case_writer(&store, caller, write.session_id.as_ref())?;
        let (source, job, confirmed) = match &writer {
            Writer::Him => (case_source::WRITTEN, String::new(), true),
            Writer::Job(job) => (case_source::DRAFTED, job.clone(), false),
        };
        let case = match write.case.as_deref().map(str::trim).filter(|id| !id.is_empty()) {
            Some(id) => {
                let case = store.test_case(id).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.case_unknown(id))?;
                if matches!(writer, Writer::Job(_)) && !self.case_projects(&store, &writer, None)?.contains(&case.project) {
                    return Err(self.case_unknown(id));
                }
                store.add_test_case_version(&version_of(&case.id, &write.words, source, "", &job, &now, confirmed)).map_err(|why| self.ledger_fault(why))?;
                case
            }
            None => {
                let projects = self.case_projects(&store, &writer, write.project.as_deref())?;
                let suite = self.case_suite(&store, &projects, write.feature.as_deref(), write.sub_project.as_deref())?;
                let id = self.mint().ulid().as_str().to_lowercase();
                let case = KeptTestCase { id: id.clone(), project: suite.project, feature_id: suite.feature_id, sub_project: suite.sub_project, number: 0, made_at: now.clone() };
                let first = version_of(&id, &write.words, source, "", &job, &now, confirmed);
                store.add_test_cases(vec![(case, first)]).map_err(|why| self.ledger_fault(why))?.remove(0)
            }
        };
        self.case_history(&store, case).map(|history| history.case)
    }

    /// `confirm_test_case`. **His alone**: any call a connection places is refused, the Operator's too.
    pub(super) async fn test_case_confirmed(&self, caller: Option<api::Caller>, confirm: ConfirmTestCase) -> Result<TestCase, Refusal> {
        if caller.is_some() {
            return Err(self.hosted_refusal(HIS, "only the person confirms a test case, from Bridge"));
        }
        let id = confirm.case.trim();
        let now = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        let case = store.test_case(id).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.case_unknown(id))?;
        if !store.confirm_test_case_version(&case.id, confirm.version, &now).map_err(|why| self.ledger_fault(why))? {
            return Err(Refusal::NotFound(ipc::WireError::raised(VERSION_UNKNOWN, format!("test case `{id}` has no version {}", confirm.version), self.run_id())));
        }
        self.case_history(&store, case).map(|history| history.case)
    }
}
