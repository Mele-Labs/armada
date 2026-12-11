//! What a screen reads where no Fleet answers it: a walk, `--mock`, a check, or a pane whose Fleet read has not landed.
//! The app installs one source when it starts (`lib.rs`, the mock's `Fixtures`), and a screen asks [`get`] for it
//! rather than naming the mock, so a screen builds without the fixtures and a fixture edit rebuilds only the app.
//! Each method is the mock's function of the same name (`mock.rs`), or `parts_`/`margin_` before `mock_parts.rs`'s
//! and `mock_margin.rs`'s.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;
use std::time::Duration;

use ipc::{
    AnswerPart, Instant, IssueList, JobArtifact, JobThread, MarginAct, MarginOn, MarginThreads, ModelChoices, NeedsYou, SessionQuick, SessionRecord, SettingValue, WaitingItem,
    WorkflowChange,
};
use serde::Deserialize;

/// What the message box reads from Fleet beside the Job, past its models: the quick bar's look and
/// answers, the repository's files and its issues.
pub struct Catalogue {
    pub look: SettingValue,
    pub quick: SessionQuick,
    pub files: Vec<String>,
    pub issues: IssueList,
    /// What a mock helper says to Talk in each Job, by Job id.
    pub talk: HashMap<String, crate::voice::Script>,
}

/// One Job's system as the mock's Fleet answers it: after `first_read_ms`, its reading with the
/// graphs' past readings, or its refusal.
#[derive(Deserialize, Clone)]
pub struct SystemSeed {
    pub(crate) session_id: String,
    pub first_read_ms: u64,
    #[serde(default)]
    pub cpu: Vec<f64>,
    #[serde(default)]
    pub memory: Vec<f64>,
    #[serde(default)]
    pub system: Option<ipc::SessionSystem>,
    #[serde(default)]
    pub refused: Option<String>,
}

pub trait DataSource: Send + Sync {
    // The scenario and its clock.
    fn scenario_is(&self, name: &str) -> bool;
    fn fixed_now(&self) -> Option<chrono::DateTime<chrono::Local>>;
    fn jobs(&self, scenario: &str) -> Result<Vec<SessionRecord>, String>;
    fn threads(&self, scenario: &str) -> Result<HashMap<String, JobThread>, String>;
    fn empty_thread(&self, id: &str, started: &str) -> Result<JobThread, String>;
    fn thread_refused(&self, id: &str) -> Option<String>;
    fn reads_slowly(&self) -> bool;
    fn refusals(&self) -> usize;

    // Jobs the walks name.
    fn air_jobs(&self) -> [&'static str; 3];
    fn air_page(&self) -> &'static str;
    fn side_job(&self) -> &'static str;
    fn first_mate(&self) -> &'static str;
    fn lead(&self) -> &'static str;
    fn lesson_job(&self) -> &'static str;
    fn lessons_job(&self) -> &'static str;
    fn filing_each(&self) -> Duration;
    fn started_side_job(&self, repository: &str, project: Option<&str>) -> Result<SessionRecord, String>;

    // Fleet's lists.
    fn repositories(&self) -> Vec<ipc::RepositorySummary>;
    fn repository_areas(&self) -> ipc::RepositoryAreas;
    fn projects(&self) -> ipc::Projects;
    fn project_artifacts(&self, project: &str) -> Vec<ipc::ProjectArtifact>;
    fn design_catalogue(&self) -> (Vec<ipc::CatalogueComponent>, Vec<ipc::CataloguePattern>);
    fn mods(&self) -> Vec<ipc::ModSummary>;
    fn mod_sheet(&self, name: &str) -> Option<&'static str>;
    fn workflows(&self) -> Vec<ipc::WorkflowSummary>;
    fn workflow_changes(&self) -> Result<BTreeMap<i64, WorkflowChange>, String>;
    fn models(&self) -> Option<ModelChoices>;
    fn catalogue(&self) -> Option<Catalogue>;
    fn judge_types(&self, project: Option<&str>) -> Vec<ipc::JudgeType>;
    fn judge_types_kept(&self) -> Vec<ipc::JudgeType>;
    fn judge_types_seen(&self, kept: &[ipc::JudgeType], project: Option<&str>) -> Vec<ipc::JudgeType>;
    fn preview_offers(&self, skipped: bool) -> ipc::PreviewOffers;
    fn queued(&self) -> ipc::QueuedList;
    fn fleet_asks(&self) -> Vec<ipc::FleetAsk>;
    fn session_mcp(&self) -> ipc::SessionMcp;
    fn kept_styles(&self, hash: &str) -> ipc::KeptStyles;

    // A Job's tabs and asks.
    fn for_you(&self) -> Option<ipc::ForYou>;
    fn questions(&self) -> Option<ipc::JobQuestions>;
    fn needs_you(&self, job: &str, items: &[WaitingItem], away: &dyn Fn(&str) -> bool) -> NeedsYou;
    fn rows_from_started(&self, job: &str) -> &'static [&'static str];
    fn join_started(&self, view: &mut NeedsYou, started: &str, title: &str, items: &[WaitingItem], away: &dyn Fn(&str) -> bool);
    fn asks_from_started(&self, job: &str) -> &'static [(&'static str, u32)];
    fn explanation(&self, about: &str) -> String;
    fn explanation_again(&self) -> String;
    fn items_settled(&self, route: &str, body: &str) -> Result<ipc::ItemsSettled, String>;
    fn act_refused(&self, route: &str) -> Option<String>;
    fn walk_refused(&self, url: &str) -> Option<String>;
    fn sketch_answered(&self, head: &mut ipc::ThreadHead, items: &mut Vec<ipc::ThreadItem>, sketch: &str, how: ipc::SketchHow, at: &str, words: Option<String>) -> Option<usize>;
    fn asides(&self, job: &str) -> Vec<ipc::Aside>;
    fn asked(&self, ask: &ipc::AskAside, n: usize) -> ipc::Aside;
    fn told(&self, aside: &ipc::Aside) -> ipc::Aside;
    fn told_words(&self, aside: &ipc::Aside) -> String;
    /// The subagent's read as `GET /sessions/subagent` sends it, which the caller decodes into its own type.
    fn subagent(&self, job: &str, id: &str) -> Option<Vec<u8>>;
    fn watches(&self, job: &str) -> Option<Vec<ipc::WatchSummary>>;
    fn watch_log(&self, watch: &str, log: &str) -> Option<ipc::WatchLog>;
    fn retro(&self, job: &str) -> Option<Vec<u8>>;
    fn worked_with(&self, job: &str) -> Option<Vec<u8>>;
    fn lead_picture(&self, job: &str) -> Option<Vec<u8>>;
    fn lessons_filed(&self, ids: &[String]) -> Vec<ipc::LessonFiled>;

    // Pages, pictures and files.
    fn page_source(&self, page: &str, revision: u32, his: &[String]) -> Result<String, String>;
    fn tick_source(&self, page: &str, his: &[String]) -> Result<String, String>;
    fn sealed_page(&self, page: &str, revision: u32, presses: &[ipc::PagePress], votes: &[ipc::VoteCast]) -> Result<String, String>;
    fn sealed_revision(&self, page: &str, revision: u32, his: &[String], presses: &[ipc::PagePress], votes: &[ipc::VoteCast]) -> Result<String, String>;
    fn page_answer(&self, posted: &ipc::PageToHost) -> Result<Vec<u8>, (String, Option<String>)>;
    fn still(&self, image: &str) -> Option<&'static [u8]>;
    fn shown_still(&self, image: &str) -> Option<&'static [u8]>;
    fn shown_text(&self, path: &str) -> Option<String>;
    fn repository_file(&self, path: &str) -> Option<Result<String, String>>;
    fn check_output(&self, run: u64) -> Option<ipc::CheckOutput>;

    // Pull requests, issues and the merge line.
    fn pull_page(&self, key: &str) -> Option<ipc::PullRequestPage>;
    fn pull_compare(&self, key: &str) -> Option<ipc::PullRequestCompare>;
    fn pull_notes(&self, key: &str) -> Option<Vec<ipc::PullRequestNote>>;
    fn pull_file_content(&self, key: &str, path: &str, side: ipc::PullRequestSide) -> Option<Result<ipc::RepositoryFile, String>>;
    fn patches(&self, key: &str) -> Option<ipc::PullRequestFilePatches>;
    fn commit_patches(&self, key: &str) -> Option<ipc::PullRequestFilePatches>;
    fn branch_patch(&self, job: &str) -> Option<ipc::SessionBranchPatch>;
    fn tests_reaching(&self, key: &str) -> Option<ipc::TestsReaching>;
    fn merge_lines(&self) -> Option<Vec<ipc::MergeLineView>>;
    fn issue(&self, key: &str) -> Option<ipc::IssueRead>;
    fn lifecycles(&self, manifest: &str) -> Option<ipc::RepositoryLifecycles>;

    // The System block and the bays.
    fn system(&self, job: &str) -> Option<SystemSeed>;
    fn job_time(&self, job: &str) -> Option<ipc::JobTime>;
    fn pool(&self) -> Option<Vec<ipc::WorktreeSlot>>;
    fn pool_act(&self, pool: &mut Vec<ipc::WorktreeSlot>, manifest: &str, slot: u32, act: ipc::SlotAct) -> Result<Option<ipc::SlotPoolChanged>, (String, Option<&'static str>)>;
    fn rescue_act(&self, pool: &mut [ipc::WorktreeSlot], manifest: &str, slot: u32, act: ipc::RescueAct) -> Result<Option<ipc::SlotRescued>, String>;
    fn bay_clashes(&self) -> Option<ipc::AllWriteClashes>;
    fn bay_history(&self, manifest: &str, slot: u32) -> Option<ipc::BayHistory>;
    fn clash_file(&self, other: &str, path: &str) -> Option<ipc::ClashFile>;

    // An artifact of parts (`mock_parts.rs`).
    fn parts_id(&self) -> &'static str;
    fn parts_holder(&self) -> &'static str;
    fn parts_prototype(&self) -> JobArtifact;
    fn parts_initial(&self) -> Option<Vec<JobArtifact>>;
    fn parts_earlier_verdicts(&self) -> Vec<(&'static str, u32, &'static str)>;
    fn parts_apply(&self, artifact: &mut JobArtifact, said: &AnswerPart) -> Result<(), String>;
    fn parts_folds(&self) -> bool;
    fn parts_redraw(&self, artifact: &mut JobArtifact, now: Instant);

    // A page's margin threads (`mock_margin.rs`).
    fn margin_threads(&self, job: &str, page: &str) -> MarginThreads;
    fn margin_comment(&self, kept: &mut MarginThreads, on: &MarginOn, text: &str, hold: bool) -> Result<(), String>;
    fn margin_send_held(&self, kept: &mut MarginThreads) -> Result<(), String>;
    fn margin_act(&self, kept: &mut MarginThreads, named: &str, act: &MarginAct, newest: u32) -> Result<Option<(String, String)>, String>;
}

static SOURCE: OnceLock<Box<dyn DataSource>> = OnceLock::new();

/// Install the source every screen reads. The first install stands.
pub fn install(source: Box<dyn DataSource>) {
    let _ = SOURCE.set(source);
}

/// The source the app installed. A test reads the mock's, as no `run` installs one.
pub fn get() -> &'static dyn DataSource {
    #[cfg(test)]
    let source = SOURCE.get_or_init(|| Box::new(crate::mock::source::Fixtures));
    #[cfg(not(test))]
    let source = SOURCE.get().expect("the app installs its data source before a screen reads one");
    source.as_ref()
}
