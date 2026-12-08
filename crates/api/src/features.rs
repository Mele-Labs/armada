//! A project's feature library over the wire. `docs/concepts/feature-catalog.md`.
//!
//! Every route is a decode and one call. **The caller is the connection** a Job's call arrived on, so a read with no
//! `project` is answered for the project that Job works in.

use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::answers::{answer, refused, undecodable};
use crate::served::Served;

/// `?project=&feature=` on the two reads of one feature.
#[derive(serde::Deserialize)]
pub(crate) struct OfFeature {
    #[serde(default)]
    project: Option<String>,
    feature: String,
}

/// `?project=&feature=&section=&files=` on `get_feature_page`.
#[derive(serde::Deserialize)]
pub(crate) struct OfFeaturePage {
    #[serde(default)]
    project: Option<String>,
    feature: String,
    #[serde(default)]
    section: Option<String>,
    /// The floor plan's rooms filled with their files. Only Bridge asks; an agent's read stays small.
    #[serde(default)]
    files: bool,
}

/// `?project=` on the routes that read a project and nothing else.
#[derive(serde::Deserialize)]
pub(crate) struct OfProject {
    #[serde(default)]
    project: Option<String>,
}

/// `?project=&view=` on `list_features`.
#[derive(serde::Deserialize)]
pub(crate) struct OfLibrary {
    #[serde(default)]
    project: Option<String>,
    /// Absent is the whole library, which Bridge reads.
    #[serde(default)]
    view: ipc::FeatureView,
}

/// `?project=&ended=` on `list_sub_projects`.
#[derive(serde::Deserialize)]
pub(crate) struct OfSubProjects {
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    ended: bool,
}

/// `?project=&words=` on `get_features_by_meaning`.
#[derive(serde::Deserialize)]
pub(crate) struct OfWords {
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    words: String,
}

/// `?project=&since=` on `get_since_you_looked`.
#[derive(serde::Deserialize)]
pub(crate) struct OfSince {
    #[serde(default)]
    project: Option<String>,
    since: String,
}

/// `?path=&project=&manifest_id=` on `get_features_of_path`.
#[derive(serde::Deserialize)]
pub(crate) struct OfPath {
    path: String,
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    manifest_id: Option<String>,
}

/// `?weeks=` on `get_first_edit_searches`.
#[derive(serde::Deserialize)]
pub(crate) struct Weeks {
    #[serde(default)]
    weeks: Option<u32>,
}

pub(crate) async fn list_features(State(served): State<Served>, Query(asked): Query<OfLibrary>) -> Response {
    match served.features().list_features(crate::acting::asking(), asked.project).await {
        Ok(library) => match asked.view {
            ipc::FeatureView::Full => answer(StatusCode::OK, &library, served.run_id()),
            ipc::FeatureView::Summary => answer(StatusCode::OK, &ipc::FeatureCatalog::of(&library), served.run_id()),
        },
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_features_by_meaning(State(served): State<Served>, Query(asked): Query<OfWords>) -> Response {
    match served.features().get_features_by_meaning(crate::acting::asking(), asked.project, asked.words).await {
        Ok(found) => answer(StatusCode::OK, &found, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_feature_page(State(served): State<Served>, Query(asked): Query<OfFeaturePage>) -> Response {
    match served.features().get_feature_page(crate::acting::asking(), asked.project, asked.feature, asked.section, asked.files).await {
        Ok(page) => answer(StatusCode::OK, &page, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_glossary(State(served): State<Served>, Query(asked): Query<OfProject>) -> Response {
    match served.features().get_glossary(crate::acting::asking(), asked.project).await {
        Ok(glossary) => answer(StatusCode::OK, &glossary, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_project_overview(State(served): State<Served>, Query(asked): Query<OfProject>) -> Response {
    match served.features().get_project_overview(crate::acting::asking(), asked.project).await {
        Ok(overview) => answer(StatusCode::OK, &overview, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_since_you_looked(State(served): State<Served>, Query(asked): Query<OfSince>) -> Response {
    match served.features().get_since_you_looked(crate::acting::asking(), asked.project, asked.since).await {
        Ok(looked) => answer(StatusCode::OK, &looked, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_whos_on_what(State(served): State<Served>, Query(asked): Query<OfProject>) -> Response {
    match served.features().get_whos_on_what(crate::acting::asking(), asked.project).await {
        Ok(who) => answer(StatusCode::OK, &who, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_feature_brief(State(served): State<Served>, Query(asked): Query<OfFeature>) -> Response {
    match served.features().get_feature_brief(crate::acting::asking(), asked.project, asked.feature).await {
        Ok(brief) => answer(StatusCode::OK, &brief, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_features_of_path(State(served): State<Served>, Query(asked): Query<OfPath>) -> Response {
    match served.features().get_features_of_path(crate::acting::asking(), asked.project, asked.manifest_id, asked.path).await {
        Ok(found) => answer(StatusCode::OK, &found, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A Job rewrites sections of a feature. **The session is placed by the connection**, as `all_done`'s is.
pub(crate) async fn write_feature_sections(State(served): State<Served>, body: Bytes) -> Response {
    let write: ipc::WriteFeatureSections = match ipc::decode_body("sections of a feature", &body) {
        Ok(write) => write,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().write_feature_sections(crate::acting::asking(), write).await {
        Ok(written) => answer(StatusCode::OK, &written, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A Job keeps a picture of a screen under a feature. **The session is placed by the connection**, as `all_done`'s is.
pub(crate) async fn add_feature_picture(State(served): State<Served>, body: Bytes) -> Response {
    let add: ipc::AddFeaturePicture = match ipc::decode_body("a picture of a feature", &body) {
        Ok(add) => add,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().add_feature_picture(crate::acting::asking(), add).await {
        Ok(added) => answer(StatusCode::OK, &added, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A Job drafts test cases for a feature or a sub project. **The session is placed by the connection**, as `all_done`'s is.
pub(crate) async fn draft_test_cases(State(served): State<Served>, body: Bytes) -> Response {
    let draft: ipc::DraftTestCases = match ipc::decode_body("test cases to draft", &body) {
        Ok(draft) => draft,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().draft_test_cases(crate::acting::asking(), draft).await {
        Ok(kept) => answer(StatusCode::OK, &kept, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A Job keeps test cases a sheet or a doc held. **Placed as `draft_test_cases` is.**
pub(crate) async fn import_test_cases(State(served): State<Served>, body: Bytes) -> Response {
    let import: ipc::ImportTestCases = match ipc::decode_body("test cases to import", &body) {
        Ok(import) => import,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().import_test_cases(crate::acting::asking(), import).await {
        Ok(kept) => answer(StatusCode::OK, &kept, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// One suite's test cases.
pub(crate) async fn list_test_cases(State(served): State<Served>, Query(asked): Query<ipc::ListTestCases>) -> Response {
    match served.features().list_test_cases(crate::acting::asking(), asked).await {
        Ok(cases) => answer(StatusCode::OK, &cases, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?case=` on `get_test_case`.
#[derive(serde::Deserialize)]
pub(crate) struct OfTestCase {
    case: String,
}

/// One test case with every version of it.
pub(crate) async fn get_test_case(State(served): State<Served>, Query(asked): Query<OfTestCase>) -> Response {
    match served.features().get_test_case(crate::acting::asking(), asked.case).await {
        Ok(history) => answer(StatusCode::OK, &history, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// A new test case or a new version of one, his from Bridge or a Job's. **The caller decides whether it waits for his confirm.**
pub(crate) async fn write_test_case(State(served): State<Served>, body: Bytes) -> Response {
    let write: ipc::WriteTestCase = match ipc::decode_body("a test case", &body) {
        Ok(write) => write,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().write_test_case(crate::acting::asking(), write).await {
        Ok(case) => answer(StatusCode::OK, &case, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// His confirm of a test case's version. **His alone**: the door refuses it inside a Job, and Fleet refuses a placed caller.
pub(crate) async fn confirm_test_case(State(served): State<Served>, body: Bytes) -> Response {
    let confirm: ipc::ConfirmTestCase = match ipc::decode_body("a test case to confirm", &body) {
        Ok(confirm) => confirm,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().confirm_test_case(crate::acting::asking(), confirm).await {
        Ok(case) => answer(StatusCode::OK, &case, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner's Not this feature on a picture, or the Operator's. **Placed as `answer_retire` is.**
pub(crate) async fn remove_feature_picture(State(served): State<Served>, body: Bytes) -> Response {
    let remove: ipc::RemoveFeaturePicture = match ipc::decode_body("a picture to take off its feature", &body) {
        Ok(remove) => remove,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().remove_feature_picture(crate::acting::asking(), remove).await {
        Ok(removed) => answer(StatusCode::OK, &removed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?id=` on `get_feature_picture`.
#[derive(serde::Deserialize)]
pub(crate) struct OfPicture {
    id: String,
}

/// One picture's bytes, as a PNG.
pub(crate) async fn get_feature_picture(State(served): State<Served>, Query(asked): Query<OfPicture>) -> Response {
    match served.features().get_feature_picture(asked.id).await {
        Ok(bytes) => crate::answers::file("picture.png", bytes),
        Err(refusal) => refused(refusal),
    }
}

/// The Operator or the owner keeps areas and features. **Placed as `change_feature` is.**
pub(crate) async fn upsert_features(State(served): State<Served>, body: Bytes) -> Response {
    let upsert: ipc::UpsertFeatures = match ipc::decode_body("areas and features to keep", &body) {
        Ok(upsert) => upsert,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().upsert_features(crate::acting::asking(), upsert).await {
        Ok(kept) => answer(StatusCode::OK, &kept, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner or the Operator answers a proposal to retire a feature. **Placed as `upsert_features` is.**
pub(crate) async fn answer_retire(State(served): State<Served>, body: Bytes) -> Response {
    let retiring: ipc::AnswerRetire = match ipc::decode_body("an answer to a proposal to retire a feature", &body) {
        Ok(retiring) => retiring,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().answer_retire(crate::acting::asking(), retiring).await {
        Ok(answered) => answer(StatusCode::OK, &answered, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner's Check on a feature's docs, or the Operator's. **Placed as `answer_retire` is.**
pub(crate) async fn check_docs(State(served): State<Served>, body: Bytes) -> Response {
    let check: ipc::CheckDocs = match ipc::decode_body("a feature whose docs to check", &body) {
        Ok(check) => check,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().check_docs(crate::acting::asking(), check).await {
        Ok(checked) => answer(StatusCode::OK, &checked, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner's Dismiss on a doc that disagrees with the code. **Placed as `answer_retire` is.**
pub(crate) async fn dismiss_doc_flag(State(served): State<Served>, body: Bytes) -> Response {
    let flag: ipc::DocFlag = match ipc::decode_body("a doc whose flag to dismiss", &body) {
        Ok(flag) => flag,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().dismiss_doc_flag(crate::acting::asking(), flag).await {
        Ok(dismissed) => answer(StatusCode::OK, &dismissed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner's Start a Job on a doc that disagrees with the code. **Placed as `answer_retire` is.**
pub(crate) async fn start_doc_job(State(served): State<Served>, body: Bytes) -> Response {
    let flag: ipc::DocFlag = match ipc::decode_body("a doc to start a Job on", &body) {
        Ok(flag) => flag,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features_shared().start_doc_job(crate::acting::asking(), flag).await {
        Ok(started) => answer(StatusCode::OK, &started, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_library_start(State(served): State<Served>, Query(asked): Query<OfProject>) -> Response {
    match served.features().get_library_start(crate::acting::asking(), asked.project).await {
        Ok(start) => answer(StatusCode::OK, &start, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner's Draft as Pending on a project with no feature of its own, or the Operator's. **Placed as `answer_retire` is.**
pub(crate) async fn draft_module_features(State(served): State<Served>, body: Bytes) -> Response {
    let draft: ipc::DraftModules = match ipc::decode_body("a project whose modules to draft", &body) {
        Ok(draft) => draft,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().draft_module_features(crate::acting::asking(), draft).await {
        Ok(drafted) => answer(StatusCode::OK, &drafted, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner groups the Jobs he picked in the Jobs list.
pub(crate) async fn start_sub_project(State(served): State<Served>, body: Bytes) -> Response {
    let start: ipc::StartSubProject = match ipc::decode_body("a name and the Jobs to group under it", &body) {
        Ok(start) => start,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features_shared().start_sub_project(start).await {
        Ok(started) => answer(StatusCode::OK, &started, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn list_sub_projects(State(served): State<Served>, Query(asked): Query<OfSubProjects>) -> Response {
    match served.features_shared().list_sub_projects(asked.project, asked.ended).await {
        Ok(listed) => answer(StatusCode::OK, &listed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner turns a running Job into a sub project's orchestrator.
pub(crate) async fn turn_into_orchestrator(State(served): State<Served>, body: Bytes) -> Response {
    let turn: ipc::TurnIntoOrchestrator = match ipc::decode_body("a Job to turn into a sub project's orchestrator and a goal", &body) {
        Ok(turn) => turn,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features_shared().turn_into_orchestrator(turn).await {
        Ok(started) => answer(StatusCode::OK, &started, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn ungroup_sub_project(State(served): State<Served>, body: Bytes) -> Response {
    let ungroup: ipc::UngroupSubProject = match ipc::decode_body("a sub project to ungroup", &body) {
        Ok(ungroup) => ungroup,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().ungroup_sub_project(ungroup).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn set_sub_project_release(State(served): State<Served>, Path(id): Path<String>, body: Bytes) -> Response {
    let set: ipc::SetSubProjectRelease = match ipc::decode_body("a sub project's release date", &body) {
        Ok(set) => set,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features_shared().set_sub_project_release(id, set).await {
        Ok(listed) => answer(StatusCode::OK, &listed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The Operator seeds a project. **Placed by its connection**, as `all_done`'s is.
pub(crate) async fn seed_features(State(served): State<Served>, body: Bytes) -> Response {
    let seed: ipc::SeedFeatures = match ipc::decode_body("a project to seed", &body) {
        Ok(seed) => seed,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().seed_features(crate::acting::asking(), seed).await {
        Ok(seeded) => answer(StatusCode::OK, &seeded, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner or the Operator presses Catch up: the project's librarian runs now. **Placed as `upsert_features` is.**
pub(crate) async fn run_librarian(State(served): State<Served>, body: Bytes) -> Response {
    let run: ipc::RunLibrarian = match ipc::decode_body("a project to run the librarian for", &body) {
        Ok(run) => run,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().run_librarian(crate::acting::asking(), run).await {
        Ok(ran) => answer(StatusCode::OK, &ran, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The owner or the Operator presses Stop on a running Catch up. **Placed as `run_librarian` is.**
pub(crate) async fn stop_librarian(State(served): State<Served>, body: Bytes) -> Response {
    let stop: ipc::StopLibrarian = match ipc::decode_body("a project whose librarian to stop", &body) {
        Ok(stop) => stop,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().stop_librarian(crate::acting::asking(), stop).await {
        Ok(stopping) => answer(StatusCode::OK, &stopping, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// He asks the librarian from the Ask box. **Placed as `run_librarian` is.**
pub(crate) async fn ask_librarian(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::AskLibrarian = match ipc::decode_body("an ask of the librarian", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().ask_librarian(crate::acting::asking(), asked).await {
        Ok(answered) => answer(StatusCode::OK, &answered, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// He presses Undo under an answer. **Placed as `run_librarian` is.**
pub(crate) async fn undo_librarian_ask(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::UndoLibrarianAsk = match ipc::decode_body("an ask to undo", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().undo_librarian_ask(crate::acting::asking(), asked).await {
        Ok(answered) => answer(StatusCode::OK, &answered, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// He presses Move under a filed doc. **Placed as `run_librarian` is.**
pub(crate) async fn refile_librarian_ask(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::RefileLibrarianAsk = match ipc::decode_body("a filed doc to move", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().refile_librarian_ask(crate::acting::asking(), asked).await {
        Ok(answered) => answer(StatusCode::OK, &answered, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// He presses Rank with the librarian. **Placed as `run_librarian` is.**
pub(crate) async fn rank_with_librarian(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::RankWithLibrarian = match ipc::decode_body("a project to rank", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().rank_with_librarian(crate::acting::asking(), asked).await {
        Ok(answered) => answer(StatusCode::OK, &answered, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// He presses Reset on the ranked lists. **Placed as `run_librarian` is.**
pub(crate) async fn forget_librarian_ranking(State(served): State<Served>, body: Bytes) -> Response {
    let asked: ipc::RankWithLibrarian = match ipc::decode_body("a project whose ranking to forget", &body) {
        Ok(asked) => asked,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().forget_librarian_ranking(crate::acting::asking(), asked).await {
        Ok(answered) => answer(StatusCode::OK, &answered, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The mod's hook asks which pages a Job is owed. **The Job is named in the body**: the hook runs in the harness's process,
/// not on the agent's connection.
pub(crate) async fn hand_over_features(State(served): State<Served>, body: Bytes) -> Response {
    let hand: ipc::HandOverFeatures = match ipc::decode_body("feature pages to hand over", &body) {
        Ok(hand) => hand,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().hand_over_features(hand).await {
        Ok(handed) => answer(StatusCode::OK, &handed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The Operator or the owner merges, renames or moves a feature. **A door call is placed by its connection**, as `all_done`'s is; a call by no door is the owner's, from Bridge.
pub(crate) async fn change_feature(State(served): State<Served>, body: Bytes) -> Response {
    let change: ipc::ChangeFeature = match ipc::decode_body("a change to a feature", &body) {
        Ok(change) => change,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().change_feature(crate::acting::asking(), change).await {
        Ok(changed) => answer(StatusCode::OK, &changed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The Operator or the owner makes, renames, splits or merges an area. **Placed as `change_feature` is.**
pub(crate) async fn change_area(State(served): State<Served>, body: Bytes) -> Response {
    let change: ipc::ChangeArea = match ipc::decode_body("a change to an area", &body) {
        Ok(change) => change,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().change_area(crate::acting::asking(), change).await {
        Ok(changed) => answer(StatusCode::OK, &changed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// His Not this feature or Doesn't go together. **Placed as `change_feature` is.**
pub(crate) async fn reject_in_catalog(State(served): State<Served>, body: Bytes) -> Response {
    let reject: ipc::RejectInCatalog = match ipc::decode_body("a reject in the catalog", &body) {
        Ok(reject) => reject,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().reject_in_catalog(crate::acting::asking(), reject).await {
        Ok(kept) => answer(StatusCode::OK, &kept, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn list_catalog_rules(State(served): State<Served>, Query(asked): Query<OfProject>) -> Response {
    match served.features().list_catalog_rules(asked.project).await {
        Ok(rules) => answer(StatusCode::OK, &rules, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// One catalog rule taken out. **Placed as `change_feature` is.**
pub(crate) async fn drop_catalog_rule(State(served): State<Served>, body: Bytes) -> Response {
    let drop: ipc::DropCatalogRule = match ipc::decode_body("a catalog rule to drop", &body) {
        Ok(drop) => drop,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().drop_catalog_rule(crate::acting::asking(), drop).await {
        Ok(rules) => answer(StatusCode::OK, &rules, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// The mod's hook asks before a `git commit` runs. **The Job is named in the body**, as `hand_over_features`'s is.
pub(crate) async fn check_commit_feature(State(served): State<Served>, body: Bytes) -> Response {
    let check: ipc::CheckCommitFeature = match ipc::decode_body("a commit about to run", &body) {
        Ok(check) => check,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.features().check_commit_feature(check).await {
        Ok(checked) => answer(StatusCode::OK, &checked, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_first_edit_searches(State(served): State<Served>, Query(asked): Query<Weeks>) -> Response {
    match served.features().get_first_edit_searches(asked.weeks).await {
        Ok(figure) => answer(StatusCode::OK, &figure, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
