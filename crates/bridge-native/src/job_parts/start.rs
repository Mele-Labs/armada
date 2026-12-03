//! What the Start-a-Job sheet offers that the screens below it name too: the repositories Fleet serves and his projects
//! with theirs, a project and a Job as a row of its picker carries them, and the blocking ask to Fleet it starts a Job
//! with.

use gpui::SharedString;
use ipc::{ManifestId, RepositorySummary};

use crate::refusal::Failed;

/// One of his projects, as a row of the picker carries it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InProject {
    /// Fleet's id, which the start sends.
    pub id: SharedString,
    pub name: SharedString,
}

/// A Job the brief can wait on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub id: SharedString,
    pub title: SharedString,
}

/// A repository Fleet serves: the name its chip carries and the id a Job there starts with.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Served {
    pub name: SharedString,
    pub id: ManifestId,
    /// Where it is checked out: what a queued idea keeps, as Electron's does.
    pub root: String,
    /// No Manifest has loaded: the title bar's picker says `Not set up`, and so does this one.
    pub not_set_up: bool,
}

/// The served repositories that can start a Job: each by the name the title bar's picker gives it, with the
/// id it starts on (its Manifest's, else the one Fleet gives a repository with none). One with neither is left out.
pub(crate) fn served(repositories: &[RepositorySummary]) -> Vec<Served> {
    let listed = crate::titlebar::repositories_of(repositories, &[]);
    repositories
        .iter()
        .zip(listed)
        .filter_map(|(one, listed)| {
            let id = one.manifest.as_ref().map(|manifest| manifest.id.clone()).or_else(|| one.implicit_id.clone())?;
            Some(Served { name: listed.name, id, root: one.root.clone(), not_set_up: listed.not_set_up })
        })
        .collect()
}

/// A project and its repositories by the names the picker gives them, in its members' order.
pub(crate) type ProjectRepositories = (InProject, Vec<SharedString>);

/// One project as the title bar holds it, with the repositories of its members once, in their order.
pub(crate) fn project_repositories(project: &crate::titlebar::Project, repositories: &[crate::titlebar::Repository]) -> ProjectRepositories {
    let mut names: Vec<SharedString> = Vec::new();
    for member in &project.members {
        if let Some(one) = repositories.get(member.repository).filter(|one| !names.contains(&one.name)) {
            names.push(one.name.clone());
        }
    }
    (InProject { id: project.id.clone(), name: project.name.clone() }, names)
}

/// His own projects as the title bar holds them.
pub(crate) fn projects_of(projects: &[crate::titlebar::Project], repositories: &[crate::titlebar::Repository]) -> Vec<ProjectRepositories> {
    projects.iter().map(|project| project_repositories(project, repositories)).collect()
}

/// Ask Fleet: a POST where there is a body, else a GET. Blocks, so it runs on the background executor. A refusal
/// is Fleet's own sentence.
pub(crate) fn call(port: u16, path: String, body: Option<String>) -> Result<Vec<u8>, String> {
    Ok(answered(port, path, body, false)?)
}

/// The same, keeping a refusal whole for the failure toast.
pub(crate) fn ask(port: u16, path: String, body: Option<String>) -> Result<Vec<u8>, Failed> {
    answered(port, path, body, false)
}

/// A POST to a route that asks a model inside the request: the proposal and the wait read wait as long
/// as Electron's do.
pub(crate) fn call_model(port: u16, path: String, body: String) -> Result<Vec<u8>, String> {
    Ok(answered(port, path, Some(body), true)?)
}

fn answered(port: u16, path: String, body: Option<String>, model: bool) -> Result<Vec<u8>, Failed> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
    let (method, sent) = match &body {
        Some(body) => ("POST", Some(body.len())),
        None => ("GET", None),
    };
    let (status, bytes) = runtime.block_on(async {
        match body {
            Some(body) if model => crate::transport::post_to_model(port, &path, body).await,
            Some(body) => crate::transport::post(port, &path, body).await,
            None => crate::transport::get(port, &path).await,
        }
    })?;
    Ok(crate::refusal::answered(method, &path, sent, status, bytes)?)
}
