//! The mock's answers as the app's data source, installed by `lib.rs` and read by screens through `crate::data_source`.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use ipc::{AnswerPart, Instant, JobArtifact, JobThread, MarginAct, MarginOn, MarginThreads, ModelChoices, NeedsYou, SessionRecord, WaitingItem, WorkflowChange};

use super::*;
use crate::data_source::DataSource;

pub struct Fixtures;

impl DataSource for Fixtures {
    fn scenario_is(&self, name: &str) -> bool {
        scenario_is(name)
    }

    fn fixed_now(&self) -> Option<chrono::DateTime<chrono::Local>> {
        fixed_now()
    }

    fn jobs(&self, scenario: &str) -> Result<Vec<SessionRecord>, String> {
        jobs(scenario)
    }

    fn threads(&self, scenario: &str) -> Result<HashMap<String, JobThread>, String> {
        threads(scenario)
    }

    fn empty_thread(&self, id: &str, started: &str) -> Result<JobThread, String> {
        empty_thread(id, started)
    }

    fn thread_refused(&self, id: &str) -> Option<String> {
        thread_refused(id)
    }

    fn reads_slowly(&self) -> bool {
        reads_slowly()
    }

    fn refusals(&self) -> usize {
        refusals()
    }

    fn air_jobs(&self) -> [&'static str; 3] {
        AIR_JOBS
    }

    fn air_page(&self) -> &'static str {
        AIR_PAGE
    }

    fn side_job(&self) -> &'static str {
        SIDE_JOB
    }

    fn first_mate(&self) -> &'static str {
        FIRST_MATE
    }

    fn lead(&self) -> &'static str {
        LEAD
    }

    fn lesson_job(&self) -> &'static str {
        LESSON_JOB
    }

    fn lessons_job(&self) -> &'static str {
        LESSONS_JOB
    }

    fn filing_each(&self) -> Duration {
        FILING_EACH
    }

    fn started_side_job(&self, repository: &str, project: Option<&str>) -> Result<SessionRecord, String> {
        started_side_job(repository, project)
    }

    fn repositories(&self) -> Vec<ipc::RepositorySummary> {
        repositories()
    }

    fn repository_areas(&self) -> ipc::RepositoryAreas {
        repository_areas()
    }

    fn projects(&self) -> ipc::Projects {
        projects()
    }

    fn project_artifacts(&self, project: &str) -> Vec<ipc::ProjectArtifact> {
        project_artifacts(project)
    }

    fn design_catalogue(&self) -> (Vec<ipc::CatalogueComponent>, Vec<ipc::CataloguePattern>) {
        design_catalogue()
    }

    fn mods(&self) -> Vec<ipc::ModSummary> {
        mods()
    }

    fn mod_sheet(&self, name: &str) -> Option<&'static str> {
        mod_sheet(name)
    }

    fn workflows(&self) -> Vec<ipc::WorkflowSummary> {
        workflows()
    }

    fn workflow_changes(&self) -> Result<BTreeMap<i64, WorkflowChange>, String> {
        workflow_changes()
    }

    fn models(&self) -> Option<ModelChoices> {
        models()
    }

    fn catalogue(&self) -> Option<Catalogue> {
        catalogue()
    }

    fn judge_types(&self, project: Option<&str>) -> Vec<ipc::JudgeType> {
        judge_types(project)
    }

    fn judge_types_kept(&self) -> Vec<ipc::JudgeType> {
        judge_types_kept()
    }

    fn judge_types_seen(&self, kept: &[ipc::JudgeType], project: Option<&str>) -> Vec<ipc::JudgeType> {
        judge_types_seen(kept, project)
    }

    fn preview_offers(&self, skipped: bool) -> ipc::PreviewOffers {
        preview_offers(skipped)
    }

    fn queued(&self) -> ipc::QueuedList {
        queued()
    }

    fn fleet_asks(&self) -> Vec<ipc::FleetAsk> {
        fleet_asks()
    }

    fn session_mcp(&self) -> ipc::SessionMcp {
        session_mcp()
    }

    fn kept_styles(&self, hash: &str) -> ipc::KeptStyles {
        kept_styles(hash)
    }

    fn for_you(&self) -> Option<ipc::ForYou> {
        for_you()
    }

    fn questions(&self) -> Option<ipc::JobQuestions> {
        questions()
    }

    fn needs_you(&self, job: &str, items: &[WaitingItem], away: &dyn Fn(&str) -> bool) -> NeedsYou {
        needs_you(job, items, away)
    }

    fn rows_from_started(&self, job: &str) -> &'static [&'static str] {
        rows_from_started(job)
    }

    fn join_started(&self, view: &mut NeedsYou, started: &str, title: &str, items: &[WaitingItem], away: &dyn Fn(&str) -> bool) {
        join_started(view, started, title, items, away)
    }

    fn asks_from_started(&self, job: &str) -> &'static [(&'static str, u32)] {
        asks_from_started(job)
    }

    fn explanation(&self, about: &str) -> String {
        explanation(about)
    }

    fn explanation_again(&self) -> String {
        explanation_again()
    }

    fn items_settled(&self, route: &str, body: &str) -> Result<ipc::ItemsSettled, String> {
        items_settled(route, body)
    }

    fn act_refused(&self, route: &str) -> Option<String> {
        act_refused(route)
    }

    fn walk_refused(&self, url: &str) -> Option<String> {
        walk_refused(url)
    }

    fn sketch_answered(&self, head: &mut ipc::ThreadHead, items: &mut Vec<ipc::ThreadItem>, sketch: &str, how: ipc::SketchHow, at: &str, words: Option<String>) -> Option<usize> {
        sketch_answered(head, items, sketch, how, at, words)
    }

    fn asides(&self, job: &str) -> Vec<ipc::Aside> {
        asides(job)
    }

    fn asked(&self, ask: &ipc::AskAside, n: usize) -> ipc::Aside {
        asked(ask, n)
    }

    fn told(&self, aside: &ipc::Aside) -> ipc::Aside {
        told(aside)
    }

    fn told_words(&self, aside: &ipc::Aside) -> String {
        told_words(aside)
    }

    fn subagent(&self, job: &str, id: &str) -> Option<Vec<u8>> {
        subagent::<serde_json::Value>(job, id).map(|read| read.to_string().into_bytes())
    }

    fn watches(&self, job: &str) -> Option<Vec<ipc::WatchSummary>> {
        watches(job)
    }

    fn watch_log(&self, watch: &str, log: &str) -> Option<ipc::WatchLog> {
        watch_log(watch, log)
    }

    fn retro(&self, job: &str) -> Option<Vec<u8>> {
        retro(job)
    }

    fn worked_with(&self, job: &str) -> Option<Vec<u8>> {
        worked_with(job)
    }

    fn lead_picture(&self, job: &str) -> Option<Vec<u8>> {
        lead_picture(job)
    }

    fn lessons_filed(&self, ids: &[String]) -> Vec<ipc::LessonFiled> {
        lessons_filed(ids)
    }

    fn page_source(&self, page: &str, revision: u32, his: &[String]) -> Result<String, String> {
        page_source(page, revision, his)
    }

    fn tick_source(&self, page: &str, his: &[String]) -> Result<String, String> {
        tick_source(page, his)
    }

    fn sealed_page(&self, page: &str, revision: u32, presses: &[ipc::PagePress], votes: &[ipc::VoteCast]) -> Result<String, String> {
        sealed_page(page, revision, presses, votes)
    }

    fn sealed_revision(&self, page: &str, revision: u32, his: &[String], presses: &[ipc::PagePress], votes: &[ipc::VoteCast]) -> Result<String, String> {
        sealed_revision(page, revision, his, presses, votes)
    }

    fn page_answer(&self, posted: &ipc::PageToHost) -> Result<Vec<u8>, (String, Option<String>)> {
        page_answer(posted)
    }

    fn still(&self, image: &str) -> Option<&'static [u8]> {
        still(image)
    }

    fn shown_still(&self, image: &str) -> Option<&'static [u8]> {
        shown_still(image)
    }

    fn shown_text(&self, path: &str) -> Option<String> {
        shown_text(path)
    }

    fn repository_file(&self, path: &str) -> Option<Result<String, String>> {
        repository_file(path)
    }

    fn check_output(&self, run: u64) -> Option<ipc::CheckOutput> {
        check_output(run)
    }

    fn pull_page(&self, key: &str) -> Option<ipc::PullRequestPage> {
        pull_page(key)
    }

    fn pull_compare(&self, key: &str) -> Option<ipc::PullRequestCompare> {
        pull_compare(key)
    }

    fn pull_notes(&self, key: &str) -> Option<Vec<ipc::PullRequestNote>> {
        pull_notes(key)
    }

    fn pull_file_content(&self, key: &str, path: &str, side: ipc::PullRequestSide) -> Option<Result<ipc::RepositoryFile, String>> {
        pull_file_content(key, path, side)
    }

    fn patches(&self, key: &str) -> Option<ipc::PullRequestFilePatches> {
        patches(key)
    }

    fn commit_patches(&self, key: &str) -> Option<ipc::PullRequestFilePatches> {
        commit_patches(key)
    }

    fn branch_patch(&self, job: &str) -> Option<ipc::SessionBranchPatch> {
        branch_patch(job)
    }

    fn tests_reaching(&self, key: &str) -> Option<ipc::TestsReaching> {
        tests_reaching(key)
    }

    fn merge_lines(&self) -> Option<Vec<ipc::MergeLineView>> {
        merge_lines()
    }

    fn issue(&self, key: &str) -> Option<ipc::IssueRead> {
        issue(key)
    }

    fn lifecycles(&self, manifest: &str) -> Option<ipc::RepositoryLifecycles> {
        lifecycles(manifest)
    }

    fn system(&self, job: &str) -> Option<SystemSeed> {
        system(job)
    }

    fn job_time(&self, job: &str) -> Option<ipc::JobTime> {
        job_time(job)
    }

    fn pool(&self) -> Option<Vec<ipc::WorktreeSlot>> {
        pool()
    }

    fn pool_act(&self, pool: &mut Vec<ipc::WorktreeSlot>, manifest: &str, slot: u32, act: ipc::SlotAct) -> Result<Option<ipc::SlotPoolChanged>, (String, Option<&'static str>)> {
        pool_act(pool, manifest, slot, act)
    }

    fn rescue_act(&self, pool: &mut [ipc::WorktreeSlot], manifest: &str, slot: u32, act: ipc::RescueAct) -> Result<Option<ipc::SlotRescued>, String> {
        rescue_act(pool, manifest, slot, act)
    }

    fn bay_clashes(&self) -> Option<ipc::AllWriteClashes> {
        bay_clashes()
    }

    fn bay_history(&self, manifest: &str, slot: u32) -> Option<ipc::BayHistory> {
        bay_history(manifest, slot)
    }

    fn clash_file(&self, other: &str, path: &str) -> Option<ipc::ClashFile> {
        clash_file(other, path)
    }

    fn parts_id(&self) -> &'static str {
        crate::mock_parts::ID
    }

    fn parts_holder(&self) -> &'static str {
        crate::mock_parts::holder()
    }

    fn parts_prototype(&self) -> JobArtifact {
        crate::mock_parts::prototype()
    }

    fn parts_initial(&self) -> Option<Vec<JobArtifact>> {
        crate::mock_parts::initial()
    }

    fn parts_earlier_verdicts(&self) -> Vec<(&'static str, u32, &'static str)> {
        crate::mock_parts::earlier_verdicts()
    }

    fn parts_apply(&self, artifact: &mut JobArtifact, said: &AnswerPart) -> Result<(), String> {
        crate::mock_parts::apply(artifact, said)
    }

    fn parts_folds(&self) -> bool {
        crate::mock_parts::folds()
    }

    fn parts_redraw(&self, artifact: &mut JobArtifact, now: Instant) {
        crate::mock_parts::redraw(artifact, now)
    }

    fn margin_threads(&self, job: &str, page: &str) -> MarginThreads {
        crate::mock_margin::threads(job, page)
    }

    fn margin_comment(&self, kept: &mut MarginThreads, on: &MarginOn, text: &str, hold: bool) -> Result<(), String> {
        crate::mock_margin::comment(kept, on, text, hold)
    }

    fn margin_send_held(&self, kept: &mut MarginThreads) -> Result<(), String> {
        crate::mock_margin::send_held(kept)
    }

    fn margin_act(&self, kept: &mut MarginThreads, named: &str, act: &MarginAct, newest: u32) -> Result<Option<(String, String)>, String> {
        crate::mock_margin::act(kept, named, act, newest)
    }
}
