//! A feature's test cases, and a sub project goal's: a Job drafts or imports them, he confirms them, and an edit is a new
//! version. `docs/concepts/feature-catalog.md`, *Test cases*.
//!
//! **A case runs at the newest version he confirmed**, and none a Job wrote runs before he has. Who writes is read off the
//! call, never claimed: a call no connection places is his from Bridge, and every other is a Job's.
//!
//! **Fleet's half.** `fleet_feature_library::test_cases` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use api::Refusal;
use ipc::{ConfirmTestCase, DraftTestCases, ImportTestCases, ListTestCases, SessionId, TestCase, TestCaseHistory, TestCaseWords, TestCases, TestCasesKept, WriteTestCase};
use store::{case_source, KeptCaseVersion, KeptTestCase, SessionState, Store};
use crate::daemon::Fleet;

pub use fleet_feature_library::test_cases::*;

impl Fleet {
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
            Writer::Him => self.feature_library().projects_asked(store, named, &self.projects_held(), || None),
            Writer::Job(job) => {
                let mut projects = self.projects_of_job_in(store, job);
                if let Some(named) = named.map(str::trim).filter(|named| !named.is_empty()) {
                    projects.insert(0, named.to_string());
                }
                Ok(projects)
            }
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
        let suite = self.feature_library().case_suite(&store, &projects, suite.0, suite.1)?;
        let new: Vec<(KeptTestCase, KeptCaseVersion)> = cases
            .iter()
            .map(|words| {
                let id = self.mint().ulid().as_str().to_lowercase();
                let case = KeptTestCase { id: id.clone(), project: suite.project.clone(), feature_id: suite.feature_id.clone(), sub_project: suite.sub_project.clone(), number: 0, made_at: now.clone() };
                (case, version_of(&id, words, source, from_where, &job, &now, false))
            })
            .collect();
        let kept = store.add_test_cases(new).map_err(|why| self.ledger_fault(why))?;
        let cases = kept.into_iter().map(|case| self.feature_library().case_history(&store, case).map(|history| history.case)).collect::<Result<_, _>>()?;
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
        let projects = self.feature_library().projects_asked(&store, list.project.as_deref(), &self.projects_held(), || caller.and_then(|caller| self.session_holding(&caller)))?;
        let suite = self.feature_library().case_suite(&store, &projects, list.feature.as_deref(), list.sub_project.as_deref())?;
        let mut cases = Vec::new();
        for case in store.test_cases_of(&suite.project, &suite.feature_id, &suite.sub_project).map_err(|why| self.ledger_fault(why))? {
            let case = self.feature_library().case_history(&store, case)?.case;
            if !list.runnable || case.runnable.is_some() {
                cases.push(case);
            }
        }
        Ok(TestCases { cases })
    }

    /// `get_test_case`.
    pub(super) async fn test_case_read(&self, id: String) -> Result<TestCaseHistory, Refusal> {
        let store = self.store().lock().await;
        let case = store.test_case(id.trim()).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.feature_library().case_unknown(&id))?;
        self.feature_library().case_history(&store, case)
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
                let case = store.test_case(id).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.feature_library().case_unknown(id))?;
                if matches!(writer, Writer::Job(_)) && !self.case_projects(&store, &writer, None)?.contains(&case.project) {
                    return Err(self.feature_library().case_unknown(id));
                }
                store.add_test_case_version(&version_of(&case.id, &write.words, source, "", &job, &now, confirmed)).map_err(|why| self.ledger_fault(why))?;
                case
            }
            None => {
                let projects = self.case_projects(&store, &writer, write.project.as_deref())?;
                let suite = self.feature_library().case_suite(&store, &projects, write.feature.as_deref(), write.sub_project.as_deref())?;
                let id = self.mint().ulid().as_str().to_lowercase();
                let case = KeptTestCase { id: id.clone(), project: suite.project, feature_id: suite.feature_id, sub_project: suite.sub_project, number: 0, made_at: now.clone() };
                let first = version_of(&id, &write.words, source, "", &job, &now, confirmed);
                store.add_test_cases(vec![(case, first)]).map_err(|why| self.ledger_fault(why))?.remove(0)
            }
        };
        self.feature_library().case_history(&store, case).map(|history| history.case)
    }

    /// `confirm_test_case`. **His alone**: any call a connection places is refused, a project's session's too.
    pub(super) async fn test_case_confirmed(&self, caller: Option<api::Caller>, confirm: ConfirmTestCase) -> Result<TestCase, Refusal> {
        if caller.is_some() {
            return Err(self.hosted_refusal(HIS, "only the person confirms a test case, from Bridge"));
        }
        let id = confirm.case.trim();
        let now = self.now().as_str().to_string();
        let mut store = self.store().lock().await;
        let case = store.test_case(id).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.feature_library().case_unknown(id))?;
        if !store.confirm_test_case_version(&case.id, confirm.version, &now).map_err(|why| self.ledger_fault(why))? {
            return Err(Refusal::NotFound(ipc::WireError::raised(VERSION_UNKNOWN, format!("test case `{id}` has no version {}", confirm.version), self.run_id())));
        }
        self.feature_library().case_history(&store, case).map(|history| history.case)
    }
}
