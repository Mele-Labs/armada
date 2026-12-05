//! The Ideas tab's routes, each a request off the main thread on the port the Fleet connection read. Every act answers
//! `Projects` and publishes it as `projects.changed`, which the connection folds into what it holds, so the screen reads the
//! outcome from the rows and never from the answer.
//! `crates/ipc/operations/move_idea.toml`, `confirm_idea_proposal.toml`, `add_project_task.toml`, `list_sub_projects.toml`.

use gpui::{App, Task};
use ipc::{IdeaStage, ManifestId, MoveIdea, NewProjectTask, Projects, SubProjects};

use crate::link::percent_encoded;
use crate::settings::wire::{body, request, Ask, Refused};

/// `POST /projects/rows/:row/stage`: move an idea to a stage, whichever it is at. Records a move by him and clears a proposal.
pub fn move_idea(port: u16, row: &str, stage: IdeaStage, cx: &App) -> Task<Result<Projects, Refused>> {
    let path = format!("/projects/rows/{}/stage", percent_encoded(row));
    request(port, Ask::Post(path, body(&MoveIdea { stage })), "Projects", cx)
}

/// `POST /projects/rows/:row/stage/confirm`: take the stage a Job proposed.
pub fn confirm(port: u16, row: &str, cx: &App) -> Task<Result<Projects, Refused>> {
    let path = format!("/projects/rows/{}/stage/confirm", percent_encoded(row));
    request(port, Ask::Post(path, String::new()), "Projects", cx)
}

/// `POST /projects/tasks`: an idea in a repository the project holds, at the end of the project's rows.
pub fn add(port: u16, manifest: &str, project: &str, title: &str, cx: &App) -> Task<Result<Projects, Refused>> {
    let task = NewProjectTask { manifest_id: ManifestId::carried(manifest), project: Some(project.to_string()), title: title.to_string(), notes: String::new() };
    request(port, Ask::Post("/projects/tasks".to_string(), body(&task)), "Projects", cx)
}

/// `GET /sub_projects?project=`: the open sub projects of a project, oldest first.
pub fn sub_projects(port: u16, project: &str, cx: &App) -> Task<Result<SubProjects, Refused>> {
    request(port, Ask::Get(format!("/sub_projects?project={}", percent_encoded(project))), "SubProjects", cx)
}
