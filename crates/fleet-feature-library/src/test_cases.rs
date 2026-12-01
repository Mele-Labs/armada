//! A feature's test cases, and a sub project goal's: a Job drafts or imports them, he confirms them, and an edit is a new
//! version. `docs/concepts/feature-catalog.md`, *Test cases*.
//!
//! **A case runs at the newest version he confirmed**, and none a Job wrote runs before he has. Who writes is read off the
//! call, never claimed: a call no connection places is his from Bridge, and every other is a Job's.

use api::Refusal;
use ipc::{CaseSource, CheckedBy, Instant, TestCase, TestCaseHistory, TestCaseVersion, TestCaseWords, TestStep};
use store::{case_source, KeptCaseStep, KeptCaseVersion, KeptTestCase, Store};

use super::reading::Loaded;
use crate::Library;

pub const SUITE: &str = "fleet.test_case_suite";
pub const BLANK: &str = "fleet.test_case_blank";
pub const UNKNOWN: &str = "fleet.test_case_unknown";
pub const VERSION_UNKNOWN: &str = "fleet.test_case_version_unknown";
pub const HIS: &str = "fleet.test_case_his";

/// Who is writing: him from Bridge, or a Job.
pub enum Writer {
    Him,
    Job(String),
}

/// Where a case belongs: one feature, or one sub project, with the other empty.
pub struct Suite {
    pub project: String,
    pub feature_id: String,
    pub sub_project: String,
}

pub fn checked_by_name(by: CheckedBy) -> &'static str {
    match by {
        CheckedBy::Screen => "screen",
        CheckedBy::Log => "log",
        CheckedBy::Request => "request",
        CheckedBy::Command => "command",
    }
}

pub fn checked_by_of(name: &str) -> CheckedBy {
    match name {
        "log" => CheckedBy::Log,
        "request" => CheckedBy::Request,
        "command" => CheckedBy::Command,
        _ => CheckedBy::Screen,
    }
}

pub fn source_of(name: &str) -> CaseSource {
    match name {
        case_source::IMPORTED => CaseSource::Imported,
        case_source::WRITTEN => CaseSource::Written,
        _ => CaseSource::Drafted,
    }
}

/// What is missing from `words`, where something is.
pub fn blank(words: &TestCaseWords) -> Option<&'static str> {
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
pub fn version_of(case_id: &str, words: &TestCaseWords, source: &str, from_where: &str, job: &str, now: &str, confirmed: bool) -> KeptCaseVersion {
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

pub fn version_on_the_wire(kept: KeptCaseVersion) -> TestCaseVersion {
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
pub fn history_of(store: &Store, case: KeptTestCase) -> Result<Option<TestCaseHistory>, store::WriteError> {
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

impl Library {
    pub fn case_unknown(&self, id: &str) -> Refusal {
        Refusal::NotFound(ipc::WireError::raised(UNKNOWN, format!("no test case `{id}`"), self.ctx.run_id()))
    }
}

impl Library {
    /// A kept case and its versions, as the wire carries them.
    pub fn case_history(&self, store: &Store, case: KeptTestCase) -> Result<TestCaseHistory, Refusal> {
        let id = case.id.clone();
        history_of(store, case).map_err(|why| self.ctx.unwritten(why))?.ok_or_else(|| self.case_unknown(&id))
    }
}

impl Library {
    /// The suite a call names: one feature by slug, or one sub project by id, in one of `projects`.
    pub fn case_suite(&self, store: &Store, projects: &[String], feature: Option<&str>, sub_project: Option<&str>) -> Result<Suite, Refusal> {
        let given = |text: Option<&str>| text.map(str::trim).filter(|text| !text.is_empty()).map(str::to_string);
        match (given(feature), given(sub_project)) {
            (Some(slug), None) => {
                for project in projects {
                    let loaded = Loaded::read(store, project).map_err(|why| self.ctx.unwritten(why))?;
                    if let Some(found) = loaded.feature_named(&slug) {
                        return Ok(Suite { project: found.project.clone(), feature_id: found.id.clone(), sub_project: String::new() });
                    }
                }
                Err(self.refused(super::reading::UNKNOWN, &format!("no feature `{slug}` in this project")))
            }
            (None, Some(id)) => match store.sub_project(&id).map_err(|why| self.ctx.unwritten(why))? {
                Some(sub) if projects.contains(&sub.project) => Ok(Suite { project: sub.project, feature_id: String::new(), sub_project: sub.id }),
                _ => Err(self.refused(SUITE, &format!("no sub project `{id}` in this project"))),
            },
            _ => Err(self.refused(SUITE, "give one of `feature`, a slug, and `sub_project`, an id")),
        }
    }
}
