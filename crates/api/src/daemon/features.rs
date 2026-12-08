//! A project's feature library: its areas and features, the sections Jobs write and what Fleet saw. Its own surface, for
//! [`Projects`](super::Projects)' reason: a handler taking only this cannot reach for a Job.
//! `docs/concepts/feature-catalog.md`.
//!
//! **`caller` places the project when none is named**, as a hosted session is placed for `all_done`: the project the
//! Job was started for, else the projects that hold its repository. A call that places none and names none is
//! [`Refusal::Unacceptable`]. The library lives on this Mac.

use std::future::Future;

use crate::daemon::Refusal;

#[api_twin::twin]
pub trait Features: Send + Sync + 'static {
    /// `list_features` — the project's areas and features in order, each with the live Jobs on it and the oldest merge
    /// a written section is stale since.
    fn list_features(
        &self,
        caller: Option<crate::Caller>,
        project: Option<String>,
    ) -> impl Future<Output = Result<ipc::FeatureLibrary, Refusal>> + Send;

    /// `get_features_by_meaning` — the slugs of the project's features, not pending, that `words` are about by meaning, nearest
    /// first, at most eight and none under the similarity floor. Placed as `list_features` is. **Empty, never refused, while
    /// the language model is not loaded** or the words are blank.
    fn get_features_by_meaning(
        &self,
        caller: Option<crate::Caller>,
        project: Option<String>,
        words: String,
    ) -> impl Future<Output = Result<ipc::FeaturesByMeaning, Refusal>> + Send;

    /// `get_feature_page` — one feature whole, or with `section` that one section alone, and with `files` the floor plan's
    /// rooms filled with their files. [`Refusal::NotFound`] (`fleet.feature_unknown`) for a slug the project does not hold,
    /// and [`Refusal::Unacceptable`] (`fleet.feature_section_unknown`) for a section that is none of the four.
    fn get_feature_page(
        &self,
        caller: Option<crate::Caller>,
        project: Option<String>,
        feature: String,
        section: Option<String>,
        files: bool,
    ) -> impl Future<Output = Result<ipc::FeaturePage, Refusal>> + Send;

    /// `get_glossary` — the project's terms, each with the words that should not be used for it. Placed as `list_features`
    /// is.
    fn get_glossary(
        &self,
        caller: Option<crate::Caller>,
        project: Option<String>,
    ) -> impl Future<Output = Result<ipc::Glossary, Refusal>> + Send;

    /// `get_project_overview` — the project's README sentence, code map, busiest features and glossary.
    fn get_project_overview(
        &self,
        caller: Option<crate::Caller>,
        project: Option<String>,
    ) -> impl Future<Output = Result<ipc::ProjectOverview, Refusal>> + Send;

    /// `get_since_you_looked` — the features that are new, changed or waiting on him since `since`. [`Refusal::Unacceptable`]
    /// (`fleet.feature_since_unreadable`) for a `since` that is no RFC 3339 instant.
    fn get_since_you_looked(
        &self,
        caller: Option<crate::Caller>,
        project: Option<String>,
        since: String,
    ) -> impl Future<Output = Result<ipc::SinceYouLooked, Refusal>> + Send;

    /// `get_whos_on_what` — who has an open pull request or a running Job on which feature of the project.
    fn get_whos_on_what(
        &self,
        caller: Option<crate::Caller>,
        project: Option<String>,
    ) -> impl Future<Output = Result<ipc::WhosOnWhat, Refusal>> + Send;

    /// `get_feature_brief` — the page condensed to about a thousand tokens. Refused as `get_feature_page` is.
    fn get_feature_brief(
        &self,
        caller: Option<crate::Caller>,
        project: Option<String>,
        feature: String,
    ) -> impl Future<Output = Result<ipc::FeatureBrief, Refusal>> + Send;

    /// `get_features_of_path` — the features a repository-relative path belongs to, the longest prefix first.
    fn get_features_of_path(
        &self,
        caller: Option<crate::Caller>,
        project: Option<String>,
        manifest_id: Option<String>,
        path: String,
    ) -> impl Future<Output = Result<ipc::FeaturesOfPath, Refusal>> + Send;

    /// `write_feature_sections` — the calling Job rewrites sections of a feature. [`Refusal::Unacceptable`] for a call
    /// that places no hosted session, an ended one, an unknown slug (`fleet.feature_unknown`) or a blank text
    /// (`fleet.feature_section_empty`).
    fn write_feature_sections(
        &self,
        caller: Option<crate::Caller>,
        write: ipc::WriteFeatureSections,
    ) -> impl Future<Output = Result<ipc::FeatureSectionsWritten, Refusal>> + Send;

    /// `add_feature_picture` — the calling Job keeps a picture of a screen under a feature. [`Refusal::Unacceptable`] for a call
    /// that places no hosted session, an ended one, an unknown slug (`fleet.feature_unknown`), no `url` and no `screen`
    /// (`fleet.picture_source`) or a file that is no readable PNG (`fleet.picture_unreadable`).
    fn add_feature_picture(
        &self,
        caller: Option<crate::Caller>,
        add: ipc::AddFeaturePicture,
    ) -> impl Future<Output = Result<ipc::FeaturePictureAdded, Refusal>> + Send;

    /// `remove_feature_picture` — his Not this feature on a picture. Refused as `answer_retire` is to any session but the
    /// Operator's (`fleet.not_the_operator`); [`Refusal::NotFound`] for an id Fleet does not hold (`fleet.picture_unknown`).
    fn remove_feature_picture(&self, caller: Option<crate::Caller>, remove: ipc::RemoveFeaturePicture) -> impl Future<Output = Result<ipc::FeaturePictureRemoved, Refusal>> + Send;

    /// `get_feature_picture` — one picture's PNG bytes. [`Refusal::NotFound`] (`fleet.picture_unknown`) for an id Fleet does not
    /// hold or whose file is gone.
    fn get_feature_picture(&self, id: String) -> impl Future<Output = Result<Vec<u8>, Refusal>> + Send;

    /// `draft_test_cases` — the calling Job drafts cases for a feature or a sub project, each waiting for his confirm.
    /// [`Refusal::Unacceptable`] for no suite or two (`fleet.test_case_suite`), an unknown slug (`fleet.feature_unknown`) or a
    /// case with no title, step or expected result (`fleet.test_case_blank`).
    fn draft_test_cases(&self, caller: Option<crate::Caller>, draft: ipc::DraftTestCases) -> impl Future<Output = Result<ipc::TestCasesKept, Refusal>> + Send;

    /// `import_test_cases` — as `draft_test_cases`, keeping what they came from.
    fn import_test_cases(&self, caller: Option<crate::Caller>, import: ipc::ImportTestCases) -> impl Future<Output = Result<ipc::TestCasesKept, Refusal>> + Send;

    /// `list_test_cases` — one suite's cases by number, or only the ones he confirmed.
    fn list_test_cases(&self, caller: Option<crate::Caller>, list: ipc::ListTestCases) -> impl Future<Output = Result<ipc::TestCases, Refusal>> + Send;

    /// `get_test_case` — one case with every version. [`Refusal::NotFound`] (`fleet.test_case_unknown`) for an id Fleet does not hold.
    fn get_test_case(&self, caller: Option<crate::Caller>, case: String) -> impl Future<Output = Result<ipc::TestCaseHistory, Refusal>> + Send;

    /// `write_test_case` — a new case or a new version: his, confirmed as written, or a Job's, waiting for his confirm.
    fn write_test_case(&self, caller: Option<crate::Caller>, write: ipc::WriteTestCase) -> impl Future<Output = Result<ipc::TestCase, Refusal>> + Send;

    /// `confirm_test_case` — his confirm of one version. [`Refusal::Unacceptable`] (`fleet.test_case_his`) for a call a connection
    /// places; [`Refusal::NotFound`] for an unknown case or version.
    fn confirm_test_case(&self, caller: Option<crate::Caller>, confirm: ipc::ConfirmTestCase) -> impl Future<Output = Result<ipc::TestCase, Refusal>> + Send;

    /// `start_uat_round` — a round of one suite's confirmed cases, each pinned at the version he confirmed, toward a release
    /// against an environment of the repository's Requests. [`Refusal::Unacceptable`] for a production or unknown environment
    /// (`fleet.uat_environment`), a suite with no confirmed case (`fleet.uat_no_cases`), no repository (`fleet.uat_round_repository`),
    /// or a suite refused as `draft_test_cases` refuses one.
    fn start_uat_round(&self, caller: Option<crate::Caller>, start: ipc::StartUatRound) -> impl Future<Output = Result<ipc::UatRound, Refusal>> + Send;

    /// `get_uat_round` — one round, whole. [`Refusal::NotFound`] (`fleet.uat_round_unknown`) for an id Fleet does not hold.
    fn get_uat_round(&self, caller: Option<crate::Caller>, round: String) -> impl Future<Output = Result<ipc::UatRound, Refusal>> + Send;

    /// `list_uat_rounds` — a project's rounds, or one suite's, newest first.
    fn list_uat_rounds(&self, caller: Option<crate::Caller>, list: ipc::ListUatRounds) -> impl Future<Output = Result<ipc::UatRounds, Refusal>> + Send;

    /// `trim_round_case` — a case left out of a round, or put back. Refused with the round rules' codes.
    fn trim_round_case(&self, caller: Option<crate::Caller>, trim: ipc::TrimRoundCase) -> impl Future<Output = Result<ipc::UatRound, Refusal>> + Send;

    /// `start_uat_session` — the round's next session, a Job on the `uat` workflow sent the cases it runs.
    /// [`Refusal::IllegalMove`] while the newest session's Job has not ended (`fleet.uat_session_live`) or for a signed-off round.
    fn start_uat_session(self: std::sync::Arc<Self>, caller: Option<crate::Caller>, start: ipc::StartUatSession) -> impl Future<Output = Result<ipc::UatSessionStarted, Refusal>> + Send;

    /// `record_case_result` — the calling session Job's result for one of its cases. [`Refusal::Unacceptable`]
    /// (`fleet.uat_session_not_running`) from any Job but the round's newest session.
    fn record_case_result(&self, caller: Option<crate::Caller>, record: ipc::RecordCaseResult) -> impl Future<Output = Result<ipc::UatRound, Refusal>> + Send;

    /// `waive_round_case` — his waiver of a case that did not pass. [`Refusal::Unacceptable`] (`fleet.uat_round_his`) for a
    /// call a connection places.
    fn waive_round_case(&self, caller: Option<crate::Caller>, waive: ipc::WaiveRoundCase) -> impl Future<Output = Result<ipc::UatRound, Refusal>> + Send;

    /// `sign_off_uat_round` — his sign-off, which freezes the round. Refused as `waive_round_case` is, and
    /// (`fleet.uat_not_ready`) while a case has not passed or been waived.
    fn sign_off_uat_round(&self, caller: Option<crate::Caller>, sign: ipc::SignOffUatRound) -> impl Future<Output = Result<ipc::UatRound, Refusal>> + Send;

    /// `set_up_uat_round` — what the round's environment answers, read and never changed, kept as the round's newest Set
    /// up. From Bridge or a session Job of the round: [`Refusal::Unacceptable`] (`fleet.uat_session_not_running`) from any
    /// other Job, [`Refusal::IllegalMove`] for a signed-off round.
    fn set_up_uat_round(&self, caller: Option<crate::Caller>, set: ipc::SetUpUatRound) -> impl Future<Output = Result<ipc::UatSetUp, Refusal>> + Send;

    /// `run_allowed_command` — the newest session Job of a round not signed off asks the person to run one of its
    /// environment's allowed commands, by name; answered at once. [`Refusal::Unacceptable`] from any other caller
    /// (`fleet.uat_session_not_running`) or for a name the environment does not allow (`fleet.uat_command_unknown`).
    fn run_allowed_command(&self, caller: Option<crate::Caller>, run: ipc::RunAllowedCommand) -> impl Future<Output = Result<ipc::UatAsked, Refusal>> + Send;

    /// `record_environment_change` — a session Job's word on what it changed outside the app's screens, or on how a
    /// change Fleet logged was put back. Refused with the round rules' codes.
    fn record_environment_change(&self, caller: Option<crate::Caller>, record: ipc::RecordEnvironmentChange) -> impl Future<Output = Result<ipc::UatRound, Refusal>> + Send;

    /// `upsert_features` — areas and features kept by slug, for the Operator's seeding and for the owner's confirming and
    /// splitting from Bridge. [`Refusal::Unacceptable`] for a call through the door from any session but the Operator's
    /// (`fleet.not_the_operator`), a feature in an area neither the call nor the project has (`fleet.feature_area_unknown`), a
    /// blank part (`fleet.feature_blank`) or a feature that is code only in a repository the project does not hold
    /// (`fleet.feature_not_a_member`), with nothing kept.
    fn upsert_features(&self, caller: Option<crate::Caller>, upsert: ipc::UpsertFeatures) -> impl Future<Output = Result<ipc::FeaturesUpserted, Refusal>> + Send;

    /// `answer_retire` — the owner's Retire or Keep for a feature the librarian proposed to retire. Refused as `upsert_features` is
    /// to any session but the Operator's (`fleet.not_the_operator`); [`Refusal::NotFound`] for an unknown feature
    /// (`fleet.feature_unknown`), [`Refusal::IllegalMove`] for one not proposed (`fleet.retire_not_proposed`).
    fn answer_retire(&self, caller: Option<crate::Caller>, answer: ipc::AnswerRetire) -> impl Future<Output = Result<ipc::RetireAnswered, Refusal>> + Send;

    /// `check_docs` — each doc of a feature put to the model against the feature's code, on the owner's press of Check, spent
    /// from the librarian's night share. Refused as `answer_retire` is to any session but the Operator's; [`Refusal::NotFound`]
    /// for an unknown feature, [`Refusal::IllegalMove`] where the share is spent (`fleet.librarian_share_spent`),
    /// [`Refusal::Unacceptable`] where there is no repository or no doc to check, [`Refusal::Fault`] where no answer could be read.
    fn check_docs(&self, caller: Option<crate::Caller>, check: ipc::CheckDocs) -> impl Future<Output = Result<ipc::DocsChecked, Refusal>> + Send;

    /// `dismiss_doc_flag` — the owner's Dismiss on a doc a check found disagreeing with the code: quiet until either changes.
    /// [`Refusal::IllegalMove`] where no disagreement stands on it (`fleet.doc_not_flagged`).
    fn dismiss_doc_flag(&self, caller: Option<crate::Caller>, flag: ipc::DocFlag) -> impl Future<Output = Result<ipc::DocFlag, Refusal>> + Send;

    /// `start_doc_job` — the owner's Start a Job on a doc a check found disagreeing with the code: a Job in the project sent a
    /// brief that quotes both and asks him which is right. Refused as `dismiss_doc_flag` is.
    fn start_doc_job(self: std::sync::Arc<Self>, caller: Option<crate::Caller>, flag: ipc::DocFlag) -> impl Future<Output = Result<ipc::DocJobStarted, Refusal>> + Send;

    /// `get_library_start` — the modules a project's build files name and the docs at the top of its repositories, read from
    /// its files. [`Refusal::Unacceptable`] for a project Fleet does not hold (`fleet.feature_project`) or one none of whose
    /// repositories is served (`fleet.start_no_repository`).
    fn get_library_start(&self, caller: Option<crate::Caller>, project: Option<String>) -> impl Future<Output = Result<ipc::LibraryStart, Refusal>> + Send;

    /// `draft_module_features` — each module of the project kept as a pending feature, on the owner's press of Draft as
    /// Pending. Refused as `answer_retire` is to any session but the Operator's; [`Refusal::IllegalMove`] for a project that
    /// holds a confirmed or seeded feature (`fleet.library_started`), [`Refusal::Unacceptable`] as `get_library_start` is and
    /// where no module is found (`fleet.no_module`).
    fn draft_module_features(&self, caller: Option<crate::Caller>, draft: ipc::DraftModules) -> impl Future<Output = Result<ipc::ModulesDrafted, Refusal>> + Send;

    /// `start_sub_project` — the Jobs the owner picked, kept under a name and his goal with the features whose live Jobs
    /// hold one of them now, and an orchestrator Job started for it. [`Refusal::Unacceptable`] for an empty name
    /// (`fleet.sub_project_no_name`), goal (`fleet.sub_project_no_goal`) or no Jobs (`fleet.sub_project_no_jobs`),
    /// [`Refusal::NotFound`] for a Job Fleet does not hold (`fleet.no_such_session`), [`Refusal::IllegalMove`] for a Job
    /// not filed in the project (`fleet.sub_project_across_projects`).
    fn start_sub_project(self: std::sync::Arc<Self>, start: ipc::StartSubProject) -> impl Future<Output = Result<ipc::SubProject, Refusal>> + Send;

    /// `list_sub_projects` — the open sub projects of `project`, or of every project where it is `None`, oldest first, or
    /// the ones folded away where `ended`. An open one kept without an orchestrator has one started, once.
    fn list_sub_projects(self: std::sync::Arc<Self>, project: Option<String>, ended: bool) -> impl Future<Output = Result<ipc::SubProjects, Refusal>> + Send;

    /// `turn_into_orchestrator` — a running Job made the orchestrator of a new sub project, its own work moved to a new
    /// first child Job. Refused as `start_sub_project` is, and [`Refusal::IllegalMove`] for a Job that has ended or
    /// orchestrates already (`fleet.sub_project_not_turnable`).
    fn turn_into_orchestrator(self: std::sync::Arc<Self>, turn: ipc::TurnIntoOrchestrator) -> impl Future<Output = Result<ipc::SubProject, Refusal>> + Send;

    /// `ungroup_sub_project` — the sub project dropped, its Jobs untouched. [`Refusal::NotFound`] for an unknown id
    /// (`fleet.no_such_sub_project`).
    fn ungroup_sub_project(&self, ungroup: ipc::UngroupSubProject) -> impl Future<Output = Result<(), Refusal>> + Send;

    /// `set_sub_project_release` — the date the sub project is meant to release, or none; answers the sub projects of its project as
    /// `list_sub_projects` does. [`Refusal::Unacceptable`] for a date that is not `YYYY-MM-DD` (`fleet.release_not_a_date`),
    /// [`Refusal::NotFound`] for an unknown id (`fleet.no_such_sub_project`).
    fn set_sub_project_release(
        self: std::sync::Arc<Self>,
        id: String,
        set: ipc::SetSubProjectRelease,
    ) -> impl Future<Output = Result<ipc::SubProjects, Refusal>> + Send;

    /// `seed_features` — the project's first areas and features from the seed Fleet carries, on the Operator's word.
    /// [`Refusal::Unacceptable`] for a caller that is not the Operator's session (`fleet.not_the_operator`) or a project none
    /// of whose repositories holds the seed's marker (`fleet.seed_not_for_project`) or a feature another repository's code
    /// (`fleet.feature_not_a_member`), [`Refusal::IllegalMove`] for a project that holds features (`fleet.feature_seeded`).
    fn seed_features(&self, caller: Option<crate::Caller>, seed: ipc::SeedFeatures) -> impl Future<Output = Result<ipc::FeaturesSeeded, Refusal>> + Send;

    /// `run_librarian` — the project's librarian runs its enabled parts now, on a press of Catch up, and keeps a record of the run.
    /// [`Refusal::Unacceptable`] for a call through the door from any session but the Operator's (`fleet.not_the_operator`) or a
    /// project Fleet does not hold (`fleet.feature_project`).
    fn run_librarian(&self, caller: Option<crate::Caller>, run: ipc::RunLibrarian) -> impl Future<Output = Result<ipc::LibrarianRan, Refusal>> + Send;

    /// `stop_librarian` — the project's running librarian run stops before its next step, on a press of Stop. Answers whether
    /// one was running. Refused as `run_librarian` is.
    fn stop_librarian(&self, caller: Option<crate::Caller>, stop: ipc::StopLibrarian) -> impl Future<Output = Result<ipc::LibrarianStopping, Refusal>> + Send;

    /// `ask_librarian` — his words to the project's librarian, from the screen he asked on: one model call, at most one act,
    /// already done. Refused as `run_librarian` is, and [`Refusal::Unacceptable`] for blank words and no files
    /// (`fleet.librarian_ask_blank`), [`Refusal::IllegalMove`] where the night's asks are spent (`fleet.librarian_asks_spent`).
    fn ask_librarian(&self, caller: Option<crate::Caller>, ask: ipc::AskLibrarian) -> impl Future<Output = Result<ipc::LibrarianAnswered, Refusal>> + Send;

    /// `undo_librarian_ask` — one ask's act taken back. Refused as `run_librarian` is, and [`Refusal::NotFound`] for an ask
    /// Fleet does not hold or whose act cannot be undone (`fleet.librarian_ask_unknown`).
    fn undo_librarian_ask(&self, caller: Option<crate::Caller>, undo: ipc::UndoLibrarianAsk) -> impl Future<Output = Result<ipc::LibrarianAskUndone, Refusal>> + Send;

    /// `refile_librarian_ask` — the doc one ask filed, moved to another feature. Refused as `undo_librarian_ask` is, and
    /// [`Refusal::NotFound`] for a slug the library does not hold (`fleet.feature_unknown`).
    fn refile_librarian_ask(&self, caller: Option<crate::Caller>, refile: ipc::RefileLibrarianAsk) -> impl Future<Output = Result<ipc::LibrarianAnswered, Refusal>> + Send;

    /// `rank_with_librarian` — the might-lists ranked by the librarian in one model call, held until forgotten. Refused as
    /// `ask_librarian` is where the night's asks are spent.
    fn rank_with_librarian(&self, caller: Option<crate::Caller>, rank: ipc::RankWithLibrarian) -> impl Future<Output = Result<ipc::RankedIssues, Refusal>> + Send;

    /// `forget_librarian_ranking` — the might-lists back in feature order. Refused as `run_librarian` is.
    fn forget_librarian_ranking(&self, caller: Option<crate::Caller>, forget: ipc::RankWithLibrarian) -> impl Future<Output = Result<ipc::RankedIssues, Refusal>> + Send;

    /// `change_feature` — the Operator or the owner merges a feature into another, renames it or moves it to an area. [`Refusal::Unacceptable`]
    /// (`fleet.not_the_operator`, `fleet.feature_change`, `fleet.feature_slug`), [`Refusal::NotFound`] (`fleet.feature_unknown`),
    /// [`Refusal::IllegalMove`] (`fleet.feature_slug_taken`).
    fn change_feature(&self, caller: Option<crate::Caller>, change: ipc::ChangeFeature) -> impl Future<Output = Result<ipc::FeatureChanged, Refusal>> + Send;

    /// `change_area` — the Operator or the owner makes, renames, splits or merges an area, his reason kept as a rule.
    /// [`Refusal::Unacceptable`] (`fleet.not_the_operator`, `fleet.area_change`, `fleet.feature_slug`, `fleet.feature_area_unknown`),
    /// [`Refusal::NotFound`] (`fleet.feature_unknown`), [`Refusal::IllegalMove`] (`fleet.area_slug_taken`).
    fn change_area(&self, caller: Option<crate::Caller>, change: ipc::ChangeArea) -> impl Future<Output = Result<ipc::AreaChanged, Refusal>> + Send;

    /// `reject_in_catalog` — his Not this feature or Doesn't go together, kept as a rule and nothing else. [`Refusal::Unacceptable`]
    /// (`fleet.not_the_operator`, `fleet.feature_project`, `fleet.catalog_reject`, `fleet.feature_area_unknown`),
    /// [`Refusal::NotFound`] (`fleet.feature_unknown`).
    fn reject_in_catalog(&self, caller: Option<crate::Caller>, reject: ipc::RejectInCatalog) -> impl Future<Output = Result<ipc::CatalogRuleKept, Refusal>> + Send;

    /// `list_catalog_rules` — the project's catalog rules, newest first. [`Refusal::Unacceptable`] (`fleet.feature_project`).
    fn list_catalog_rules(&self, project: Option<String>) -> impl Future<Output = Result<ipc::CatalogRules, Refusal>> + Send;

    /// `drop_catalog_rule` — one rule taken out. Refused as `reject_in_catalog` is, and [`Refusal::NotFound`]
    /// (`fleet.catalog_rule_unknown`).
    fn drop_catalog_rule(&self, caller: Option<crate::Caller>, drop: ipc::DropCatalogRule) -> impl Future<Output = Result<ipc::CatalogRules, Refusal>> + Send;

    /// `hand_over_features` — which feature pages the Job, or its subagent, is owed for what it is about to read or be told,
    /// each once. The Job is `hand.session_id`: the mod's hook is the caller, not the Job's own connection.
    fn hand_over_features(&self, hand: ipc::HandOverFeatures) -> impl Future<Output = Result<ipc::FeaturesHandedOver, Refusal>> + Send;

    /// `check_commit_feature` — whether the Job's `git commit` names the feature it serves. **Only a Job started after its
    /// project's catalog was seeded is refused.** Allowed where the Job is unknown, the project has no feature, the commit
    /// gives no message in its line or names a feature, or there is nothing to commit.
    fn check_commit_feature(&self, check: ipc::CheckCommitFeature) -> impl Future<Output = Result<ipc::CommitFeatureChecked, Refusal>> + Send;

    /// `get_first_edit_searches` — the weekly figure the library is judged by, `weeks` back, 8 where absent.
    fn get_first_edit_searches(&self, weeks: Option<u32>) -> impl Future<Output = Result<ipc::FirstEditSearches, Refusal>> + Send;
}
