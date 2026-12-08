//! His projects over the wire. `docs/practices/protocol/projects.md`.
//!
//! Every route answers his projects and the loose tasks whole, so a handler is a decode and one call.

use std::net::SocketAddr;

use axum::body::Bytes;
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde::de::DeserializeOwned;

use crate::answers::{answer, refused, undecodable};
use crate::daemon::Refusal;
use crate::scoped::InManifest;
use crate::served::Served;

fn answered(served: &Served, result: Result<ipc::Projects, Refusal>) -> Response {
    match result {
        Ok(projects) => answer(StatusCode::OK, &projects, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

fn decoded<T: DeserializeOwned>(served: &Served, what: &'static str, body: &Bytes) -> Result<T, Response> {
    ipc::decode_body(what, body).map_err(|why| undecodable(&why.to_string(), served.run_id()))
}

pub(crate) async fn list_projects(State(served): State<Served>) -> Response {
    let result = served.projects().list_projects().await;
    answered(&served, result)
}

pub(crate) async fn add_project(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let project = match decoded(&served, "a project to add", &body) {
        Ok(project) => project,
        Err(response) => return response,
    };
    let result = served.projects().add_project(project).await;
    answered(&served, result)
}

pub(crate) async fn edit_project(
    State(served): State<Served>,
    Path(project): Path<String>,
    body: Bytes,
) -> Response {
    let edit = match decoded(&served, "a project's edit", &body) {
        Ok(edit) => edit,
        Err(response) => return response,
    };
    let result = served.projects().edit_project(project, edit).await;
    answered(&served, result)
}

pub(crate) async fn list_holding_projects(
    State(served): State<Served>,
    Query(scope): Query<InManifest>,
) -> Response {
    let result = served.projects().list_holding_projects(scope.manifest()).await;
    answered(&served, result)
}

/// `?project=&manifest_id=` on `get_values`, each optional.
#[derive(serde::Deserialize)]
pub(crate) struct ValuesFor {
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    manifest_id: Option<String>,
}

pub(crate) async fn get_values(State(served): State<Served>, Query(asked): Query<ValuesFor>) -> Response {
    let result = served.projects().get_values(asked.project, asked.manifest_id.map(ipc::ManifestId::carried)).await;
    match result {
        Ok(values) => answer(StatusCode::OK, &values, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?refresh=true` on `list_project_issues` asks the tracker again whatever is held.
#[derive(serde::Deserialize)]
pub(crate) struct Refresh {
    #[serde(default)]
    refresh: bool,
}

pub(crate) async fn list_project_issues(
    State(served): State<Served>,
    Path(project): Path<String>,
    Query(asked): Query<Refresh>,
) -> Response {
    match served.projects().list_project_issues(project, asked.refresh).await {
        Ok(list) => answer(StatusCode::OK, &list, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn set_project_workflow(
    State(served): State<Served>,
    Path(project): Path<String>,
    body: Bytes,
) -> Response {
    let set = match decoded(&served, "a project's workflow switch", &body) {
        Ok(set) => set,
        Err(response) => return response,
    };
    let result = served.projects().set_project_workflow(project, set).await;
    answered(&served, result)
}

pub(crate) async fn get_project_board(State(served): State<Served>, Path(project): Path<String>) -> Response {
    match served.projects().get_project_board(project).await {
        Ok(board) => answer(StatusCode::OK, &board, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn save_project_board(State(served): State<Served>, Path(project): Path<String>, body: Bytes) -> Response {
    let save: ipc::SaveProjectBoard = match decoded(&served, "a project's board", &body) {
        Ok(save) => save,
        Err(response) => return response,
    };
    match served.projects().save_project_board(project, save).await {
        Ok(board) => answer(StatusCode::OK, &board, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_first_mate(State(served): State<Served>, Path(project): Path<String>) -> Response {
    match served.projects().get_first_mate(project).await {
        Ok(contract) => answer(StatusCode::OK, &contract, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn save_first_mate(State(served): State<Served>, Path(project): Path<String>, body: Bytes) -> Response {
    let contract: ipc::FirstMateContract = match decoded(&served, "a first mate's contract", &body) {
        Ok(contract) => contract,
        Err(response) => return response,
    };
    match served.projects().save_first_mate(project, contract).await {
        Ok(contract) => answer(StatusCode::OK, &contract, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn list_brings_examples(State(served): State<Served>, Path(project): Path<String>) -> Response {
    match served.projects().list_brings_examples(project).await {
        Ok(examples) => answer(StatusCode::OK, &examples, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn write_brings_example(State(served): State<Served>, Path(project): Path<String>, body: Bytes) -> Response {
    let write: ipc::WriteBringsExample = match decoded(&served, "a brings example", &body) {
        Ok(write) => write,
        Err(response) => return response,
    };
    match served.projects().write_brings_example(project, write).await {
        Ok(example) => answer(StatusCode::OK, &example, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn list_errands(State(served): State<Served>, Path(project): Path<String>) -> Response {
    match served.projects().list_errands(project).await {
        Ok(errands) => answer(StatusCode::OK, &errands, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn set_errand(State(served): State<Served>, Path(project): Path<String>, body: Bytes) -> Response {
    let set: ipc::SetErrand = match decoded(&served, "an errand", &body) {
        Ok(set) => set,
        Err(response) => return response,
    };
    match served.projects().set_errand(project, set).await {
        Ok(errand) => answer(StatusCode::OK, &errand, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn end_errand(State(served): State<Served>, Path((project, errand)): Path<(String, String)>, body: Bytes) -> Response {
    let end: ipc::EndErrand = match decoded(&served, "an errand's end", &body) {
        Ok(end) => end,
        Err(response) => return response,
    };
    match served.projects().end_errand(project, errand, end).await {
        Ok(errand) => answer(StatusCode::OK, &errand, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn read_item(State(served): State<Served>, Path(project): Path<String>, body: Bytes) -> Response {
    let read: ipc::ReadItem = match decoded(&served, "a reading of an ask", &body) {
        Ok(read) => read,
        Err(response) => return response,
    };
    match served.projects().read_item(project, read).await {
        Ok(read) => answer(StatusCode::OK, &read, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn list_holds(State(served): State<Served>, Path(project): Path<String>) -> Response {
    match served.projects().list_holds(project).await {
        Ok(holds) => answer(StatusCode::OK, &holds, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn set_hold(State(served): State<Served>, Path(project): Path<String>, body: Bytes) -> Response {
    let set: ipc::SetHold = match decoded(&served, "a hold", &body) {
        Ok(set) => set,
        Err(response) => return response,
    };
    match served.projects().set_hold(project, set).await {
        Ok(hold) => {
            served.projects_shared().hold_changed(hold.project.clone(), hold.rule.clone(), true).await;
            answer(StatusCode::OK, &hold, served.run_id())
        }
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn lift_hold(State(served): State<Served>, Path((project, hold)): Path<(String, String)>) -> Response {
    let before = served.projects().list_holds(project.clone()).await.ok();
    match served.projects().lift_hold(project.clone(), hold.clone()).await {
        Ok(holds) => {
            if let Some(lifted) = before.and_then(|before| before.holds.into_iter().find(|one| one.id == hold)) {
                served.projects_shared().hold_changed(project, lifted.rule, false).await;
            }
            answer(StatusCode::OK, &holds, served.run_id())
        }
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn list_reminders(State(served): State<Served>, Path(project): Path<String>) -> Response {
    match served.projects().list_reminders(project).await {
        Ok(reminders) => answer(StatusCode::OK, &reminders, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn set_reminder(State(served): State<Served>, Path(project): Path<String>, body: Bytes) -> Response {
    let set: ipc::SetReminder = match decoded(&served, "a reminder", &body) {
        Ok(set) => set,
        Err(response) => return response,
    };
    match served.projects().set_reminder(project, set).await {
        Ok(reminder) => answer(StatusCode::OK, &reminder, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn drop_reminder(State(served): State<Served>, Path((project, reminder)): Path<(String, String)>) -> Response {
    match served.projects().drop_reminder(project, reminder).await {
        Ok(reminders) => answer(StatusCode::OK, &reminders, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// `?since=` on `list_first_mate_acts`, optional.
#[derive(serde::Deserialize)]
pub(crate) struct ActsSince {
    #[serde(default)]
    since: Option<String>,
}

pub(crate) async fn list_first_mate_acts(State(served): State<Served>, Path(project): Path<String>, Query(asked): Query<ActsSince>) -> Response {
    match served.projects().list_first_mate_acts(project, asked.since.filter(|since| !since.is_empty())).await {
        Ok(acts) => answer(StatusCode::OK, &acts, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn undo_first_mate_act(State(served): State<Served>, Path((project, act)): Path<(String, String)>, body: Bytes) -> Response {
    // A body with nothing in it is an undo with nothing to add.
    let undo: ipc::UndoFirstMateAct = match body.iter().all(u8::is_ascii_whitespace) {
        true => ipc::UndoFirstMateAct::default(),
        false => match decoded(&served, "an undo", &body) {
            Ok(undo) => undo,
            Err(response) => return response,
        },
    };
    match served.projects_shared().undo_first_mate_act(project, act, undo).await {
        Ok(undone) => answer(StatusCode::OK, &undone, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn start_lead(State(served): State<Served>, Path(project): Path<String>, body: Bytes) -> Response {
    let start: ipc::StartLead = match decoded(&served, "a goal to make a lead", &body) {
        Ok(start) => start,
        Err(response) => return response,
    };
    match served.projects_shared().start_lead(project, start).await {
        Ok(started) => answer(StatusCode::OK, &started, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn list_held_starts(State(served): State<Served>, Path(project): Path<String>) -> Response {
    match served.projects().list_held_starts(project).await {
        Ok(starts) => answer(StatusCode::OK, &starts, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn settle_start(State(served): State<Served>, Path((project, start)): Path<(String, String)>, body: Bytes) -> Response {
    let settle: ipc::SettleStart = match decoded(&served, "a start settled", &body) {
        Ok(settle) => settle,
        Err(response) => return response,
    };
    match served.projects_shared().settle_start(project, start, settle).await {
        Ok(settled) => answer(StatusCode::OK, &settled, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn list_notes(State(served): State<Served>) -> Response {
    match served.projects().list_notes().await {
        Ok(notes) => answer(StatusCode::OK, &notes, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn settle_note(State(served): State<Served>, Path(note): Path<String>, body: Bytes) -> Response {
    let settle: ipc::SettleNote = match decoded(&served, "a note's outcome", &body) {
        Ok(settle) => settle,
        Err(response) => return response,
    };
    match served.projects().settle_note(note, settle).await {
        Ok(settled) => answer(StatusCode::OK, &settled, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn read_metrics(State(served): State<Served>, Path(project): Path<String>) -> Response {
    match served.projects().read_metrics(project).await {
        Ok(readings) => answer(StatusCode::OK, &readings, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn try_metric(State(served): State<Served>, Path(project): Path<String>, body: Bytes) -> Response {
    let ask: ipc::TryMetric = match decoded(&served, "a metric recipe", &body) {
        Ok(ask) => ask,
        Err(response) => return response,
    };
    match served.projects().try_metric(project, ask).await {
        Ok(reading) => answer(StatusCode::OK, &reading, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn save_metric(State(served): State<Served>, Path(project): Path<String>, body: Bytes) -> Response {
    let ask: ipc::TryMetric = match decoded(&served, "a metric recipe", &body) {
        Ok(ask) => ask,
        Err(response) => return response,
    };
    match served.projects().save_metric(project, ask).await {
        Ok(saved) => answer(StatusCode::OK, &saved, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn remove_metric(State(served): State<Served>, Path((project, id)): Path<(String, String)>) -> Response {
    match served.projects().remove_metric(project, id).await {
        Ok(readings) => answer(StatusCode::OK, &readings, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn save_metric_token(State(served): State<Served>, Path(project): Path<String>, body: Bytes) -> Response {
    let save: ipc::SaveMetricToken = match decoded(&served, "a metric token", &body) {
        Ok(save) => save,
        Err(response) => return response,
    };
    match served.projects().save_metric_token(project, save).await {
        Ok(readings) => answer(StatusCode::OK, &readings, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn list_ranked_issues(State(served): State<Served>, Path(project): Path<String>) -> Response {
    match served.projects().list_ranked_issues(project).await {
        Ok(ranked) => answer(StatusCode::OK, &ranked, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_project_store(State(served): State<Served>, Path(project): Path<String>) -> Response {
    match served.projects().get_project_store(project).await {
        Ok(state) => answer(StatusCode::OK, &state, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn get_project_claims(State(served): State<Served>, Path(project): Path<String>) -> Response {
    match served.projects().get_project_claims(project).await {
        Ok(claims) => answer(StatusCode::OK, &claims, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn set_project_store(State(served): State<Served>, Path(project): Path<String>, body: Bytes) -> Response {
    let set: ipc::SetProjectStore = match decoded(&served, "a project's store", &body) {
        Ok(set) => set,
        Err(response) => return response,
    };
    match served.projects().set_project_store(project, set).await {
        Ok(state) => answer(StatusCode::OK, &state, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn deploy_project_store(State(served): State<Served>, Path(project): Path<String>, body: Bytes) -> Response {
    let deploy: ipc::DeployProjectStore = match decoded(&served, "a store's deploy", &body) {
        Ok(deploy) => deploy,
        Err(response) => return response,
    };
    match served.projects().deploy_project_store(project, deploy).await {
        Ok(deployed) => answer(StatusCode::OK, &deployed, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn save_kit_values(State(served): State<Served>, body: Bytes) -> Response {
    let save = match decoded(&served, "Kit's values", &body) {
        Ok(save) => save,
        Err(response) => return response,
    };
    match served.projects().save_kit_values(save).await {
        Ok(saved) => answer(StatusCode::OK, &saved, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn merge_projects(State(served): State<Served>, body: Bytes) -> Response {
    let merge = match decoded(&served, "two projects to merge", &body) {
        Ok(merge) => merge,
        Err(response) => return response,
    };
    let result = served.projects().merge_projects(merge).await;
    answered(&served, result)
}

pub(crate) async fn delete_project(
    State(served): State<Served>,
    Path(project): Path<String>,
) -> Response {
    let result = served.projects().delete_project(project).await;
    answered(&served, result)
}

pub(crate) async fn add_project_task(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let task = match decoded(&served, "a project task", &body) {
        Ok(task) => task,
        Err(response) => return response,
    };
    let result = served.projects().add_project_task(task).await;
    answered(&served, result)
}

pub(crate) async fn edit_project_task(
    State(served): State<Served>,
    Path(row): Path<String>,
    body: Bytes,
) -> Response {
    let task = match decoded(&served, "a project task", &body) {
        Ok(task) => task,
        Err(response) => return response,
    };
    let result = served.projects().edit_project_task(row, task).await;
    answered(&served, result)
}

pub(crate) async fn link_project_issue(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let link = match decoded(&served, "an issue to link", &body) {
        Ok(link) => link,
        Err(response) => return response,
    };
    let result = served.projects().link_project_issue(link).await;
    answered(&served, result)
}

pub(crate) async fn remove_project_row(
    State(served): State<Served>,
    Path(row): Path<String>,
) -> Response {
    let result = served.projects().remove_project_row(row).await;
    answered(&served, result)
}

pub(crate) async fn move_project_row(
    State(served): State<Served>,
    Path(row): Path<String>,
    body: Bytes,
) -> Response {
    let to = match decoded(&served, "where a project row goes", &body) {
        Ok(to) => to,
        Err(response) => return response,
    };
    let result = served.projects().move_project_row(row, to).await;
    answered(&served, result)
}

pub(crate) async fn move_project_task_repository(
    State(served): State<Served>,
    Path(row): Path<String>,
    body: Bytes,
) -> Response {
    let to = match decoded(&served, "which repository a project task goes to", &body) {
        Ok(to) => to,
        Err(response) => return response,
    };
    let result = served.projects().move_project_task_repository(row, to).await;
    answered(&served, result)
}

pub(crate) async fn tick_project_task(
    State(served): State<Served>,
    Path(row): Path<String>,
    body: Bytes,
) -> Response {
    let tick = match decoded(&served, "a tick", &body) {
        Ok(tick) => tick,
        Err(response) => return response,
    };
    let result = served.projects().tick_project_task(row, tick).await;
    answered(&served, result)
}

pub(crate) async fn add_project_subtask(
    State(served): State<Served>,
    Path(row): Path<String>,
    body: Bytes,
) -> Response {
    let task = match decoded(&served, "a project subtask", &body) {
        Ok(task) => task,
        Err(response) => return response,
    };
    let result = served.projects().add_project_subtask(row, task).await;
    answered(&served, result)
}

pub(crate) async fn link_task_issue(
    State(served): State<Served>,
    Path(row): Path<String>,
    body: Bytes,
) -> Response {
    let link = match decoded(&served, "an issue to link", &body) {
        Ok(link) => link,
        Err(response) => return response,
    };
    let result = served.projects().link_task_issue(row, link).await;
    answered(&served, result)
}

pub(crate) async fn unlink_task_issue(
    State(served): State<Served>,
    Path(row): Path<String>,
    body: Bytes,
) -> Response {
    let link = match decoded(&served, "an issue to unlink", &body) {
        Ok(link) => link,
        Err(response) => return response,
    };
    let result = served.projects().unlink_task_issue(row, link).await;
    answered(&served, result)
}

pub(crate) async fn link_task_job(
    State(served): State<Served>,
    Path(row): Path<String>,
    body: Bytes,
) -> Response {
    let link = match decoded(&served, "a job to link", &body) {
        Ok(link) => link,
        Err(response) => return response,
    };
    let result = served.projects().link_task_job(row, link).await;
    answered(&served, result)
}

pub(crate) async fn unlink_task_job(
    State(served): State<Served>,
    Path(row): Path<String>,
) -> Response {
    let result = served.projects().unlink_task_job(row).await;
    answered(&served, result)
}

pub(crate) async fn link_task_pull(
    State(served): State<Served>,
    Path(row): Path<String>,
    body: Bytes,
) -> Response {
    let link = match decoded(&served, "a pull request to link", &body) {
        Ok(link) => link,
        Err(response) => return response,
    };
    let result = served.projects().link_task_pull(row, link).await;
    answered(&served, result)
}

pub(crate) async fn unlink_task_pull(
    State(served): State<Served>,
    Path(row): Path<String>,
    body: Bytes,
) -> Response {
    let link = match decoded(&served, "a pull request to unlink", &body) {
        Ok(link) => link,
        Err(response) => return response,
    };
    let result = served.projects().unlink_task_pull(row, link).await;
    answered(&served, result)
}

pub(crate) async fn move_idea(State(served): State<Served>, Path(row): Path<String>, body: Bytes) -> Response {
    let to = match decoded(&served, "an idea's stage", &body) {
        Ok(to) => to,
        Err(response) => return response,
    };
    let result = served.projects().move_idea(row, to).await;
    answered(&served, result)
}

/// Who a Job's act is for: the connection the door placed, else the one the request arrived on. A call neither places is none,
/// which Fleet takes for his own.
fn placed(peer: Option<ConnectInfo<SocketAddr>>) -> Option<crate::Caller> {
    crate::acting::asking().or_else(|| peer.map(|ConnectInfo(peer)| crate::Caller::at(peer)))
}

pub(crate) async fn add_idea(State(served): State<Served>, peer: Option<ConnectInfo<SocketAddr>>, body: Bytes) -> Response {
    let idea = match decoded(&served, "an idea to add", &body) {
        Ok(idea) => idea,
        Err(response) => return response,
    };
    let result = served.projects().add_idea(placed(peer), idea).await;
    answered(&served, result)
}

pub(crate) async fn propose_idea_stage(
    State(served): State<Served>,
    peer: Option<ConnectInfo<SocketAddr>>,
    Path(row): Path<String>,
    body: Bytes,
) -> Response {
    let to = match decoded(&served, "a stage to propose", &body) {
        Ok(to) => to,
        Err(response) => return response,
    };
    let result = served.projects().propose_idea_stage(placed(peer), row, to).await;
    answered(&served, result)
}

pub(crate) async fn confirm_idea_proposal(State(served): State<Served>, Path(row): Path<String>) -> Response {
    let result = served.projects().confirm_idea_proposal(row).await;
    answered(&served, result)
}

pub(crate) async fn undo_idea_move(State(served): State<Served>, Path(row): Path<String>, body: Bytes) -> Response {
    let undo = match decoded(&served, "a move to undo", &body) {
        Ok(undo) => undo,
        Err(response) => return response,
    };
    let result = served.projects().undo_idea_move(row, undo).await;
    answered(&served, result)
}

pub(crate) async fn get_idea_moves(State(served): State<Served>, Path(row): Path<String>) -> Response {
    match served.projects().get_idea_moves(row).await {
        Ok(moves) => answer(StatusCode::OK, &moves, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn link_idea(State(served): State<Served>, Path(row): Path<String>, body: Bytes) -> Response {
    let link = match decoded(&served, "an idea's link", &body) {
        Ok(link) => link,
        Err(response) => return response,
    };
    let result = served.projects().link_idea(row, link).await;
    answered(&served, result)
}

pub(crate) async fn unlink_idea(State(served): State<Served>, Path(row): Path<String>, body: Bytes) -> Response {
    let link = match decoded(&served, "an idea's link", &body) {
        Ok(link) => link,
        Err(response) => return response,
    };
    let result = served.projects().unlink_idea(row, link).await;
    answered(&served, result)
}

pub(crate) async fn get_project_page(State(served): State<Served>, Path((project, page)): Path<(String, String)>) -> Response {
    match served.projects().get_project_page(project, page).await {
        Ok(page) => answer(StatusCode::OK, &page, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn write_project_page(
    State(served): State<Served>,
    peer: Option<ConnectInfo<SocketAddr>>,
    Path((project, page)): Path<(String, String)>,
    body: Bytes,
) -> Response {
    let write = match decoded(&served, "a project page's write", &body) {
        Ok(write) => write,
        Err(response) => return response,
    };
    match served.projects().write_project_page(placed(peer), project, page, write).await {
        Ok(kept) => answer(StatusCode::OK, &kept, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn add_project_note(State(served): State<Served>, body: Bytes) -> Response {
    let note = match decoded(&served, "a project note", &body) {
        Ok(note) => note,
        Err(response) => return response,
    };
    match served.projects().add_project_note(note).await {
        Ok(kept) => answer(StatusCode::OK, &kept, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

pub(crate) async fn remove_project_page(State(served): State<Served>, Path((project, page)): Path<(String, String)>) -> Response {
    let result = served.projects().remove_project_page(project, page).await;
    answered(&served, result)
}
