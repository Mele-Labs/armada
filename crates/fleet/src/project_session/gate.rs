//! The gate that keeps a project's session inside its own project. A call through the door that names a repository, a
//! Job or a pull request outside it is refused (`api::door`'s `operator_held` asks [`Fleet::operator_call_held`]), and so
//! is a file tool aimed at another project's checkout (`session_host::gate` asks [`Fleet::operator_gated`]). **A
//! repository two projects hold is inside both.** A repository no project holds is nobody's, so it is not held.
//!
//! What a call names is read off the call as the door built it: its path for a repository or a pull request, its body for a
//! Job or a start. **A Job it names must be in its own project**: one of another project, or of none, is held. **A plain read of the arguments**: a call that names its target some other way, such as a start with no
//! `manifest_id`, which starts in the caller's own, is not held.

use api::Caller;
use ipc::door::Call;
use ipc::{ClearWait, CloseSession, FileAsk, GateAnswer, ManifestId, PauseSession, PrioritiseSession, ReadItem, ResumeSession, SessionGate, StartAnotherSessions, StartLead, StopSession, TellSession, WaitOnJob};

use crate::daemon::Fleet;

/// The refusal for a call that names another project.
pub const OTHER_PROJECT: &str = "fleet.operator_other_project";

/// What [`Fleet::operator_job_outside`] answers for a Job in no project, which no first mate acts on.
const NO_PROJECT: &str = "";

/// What a held call asked, as the refusal quotes it.
const QUOTED: usize = 400;

/// `text` cut to what a refusal quotes.
fn quoted(text: &str) -> String {
    let text = text.trim();
    match text.char_indices().nth(QUOTED) {
        Some((at, _)) => format!("{}...", &text[..at]),
        None => text.to_string(),
    }
}

/// The segments of a call's path, its query left off.
pub(super) fn segments(path: &str) -> Vec<&str> {
    path.split('?').next().unwrap_or_default().split('/').filter(|part| !part.is_empty()).collect()
}

/// `path` with `.` and `..` resolved by reading it, never by touching disk. A relative path is returned as it came.
fn normalised(path: &str) -> String {
    if !path.starts_with('/') {
        return path.to_string();
    }
    let mut kept: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                kept.pop();
            }
            other => kept.push(other),
        }
    }
    format!("/{}", kept.join("/"))
}

/// The paths a file tool's call names, each made absolute against where the call stands.
fn paths_of(gate: &SessionGate) -> Vec<String> {
    if !matches!(gate.tool_name.as_str(), "Read" | "Grep" | "Glob" | "Edit" | "Write" | "MultiEdit" | "NotebookEdit") {
        return Vec::new();
    }
    let text = |key: &str| gate.tool_input.get(key).and_then(|said| said.as_str());
    let named = ["file_path", "notebook_path", "path"].into_iter().filter_map(text).map(str::to_string);
    // A Glob's pattern may itself be a path.
    let pattern = text("pattern").filter(|pattern| pattern.starts_with('/') && gate.tool_name == "Glob").map(str::to_string);
    named
        .chain(pattern)
        .map(|path| match path.starts_with('/') {
            true => normalised(&path),
            false if gate.cwd.starts_with('/') => normalised(&format!("{}/{path}", gate.cwd.trim_end_matches('/'))),
            false => path,
        })
        .collect()
}

impl Fleet {
    /// The deny for a file tool's call of `project`'s session that names another project's checkout, or none.
    pub fn operator_gated(&self, gate: &SessionGate, project: &str) -> Option<GateAnswer> {
        for path in paths_of(gate) {
            let Some(to) = self.operator_path_outside(project, &path) else { continue };
            let words = format!("{} {path}", if matches!(gate.tool_name.as_str(), "Read" | "Grep" | "Glob") { "read" } else { "change" });
            return Some(GateAnswer::deny(self.held_across(project, &to, &gate.tool_name, &words)));
        }
        None
    }

    /// The project a path is in the checkout of, where `from` is not one of the projects that hold that repository.
    fn operator_path_outside(&self, from: &str, path: &str) -> Option<String> {
        let served = self.repositories().served();
        let inside = |root: &str| path == root.trim_end_matches('/') || path.starts_with(&format!("{}/", root.trim_end_matches('/')));
        let owner = served.iter().filter(|one| inside(one.root())).max_by_key(|one| one.root().len())?;
        self.operator_repository_outside(from, owner.manifest().id().as_str())
    }

    /// `Admitting::call_held`: why `call` is refused to the project's session at `caller`, where it names another project. `None` for
    /// any other caller and for a call that stays inside.
    pub async fn operator_call_held(&self, caller: Caller, call: &Call) -> Option<String> {
        let (session, _) = self.session_placed(&caller)?;
        if !self.session_is_the_operator(&session) {
            return None;
        }
        let from = self.operator_project_of(&session).await?;
        let (to, words) = self.call_names_outside(&from, call).await?;
        Some(self.held_across(&from, &to, call.operation, &words))
    }

    /// `Admitting::call_resolved`: its own project named by its id, and its reads narrowed where it named nothing narrower.
    pub async fn operator_call_resolved(&self, caller: Caller, call: &Call) -> Option<Call> {
        let (session, _) = self.session_placed(&caller)?;
        if !self.session_is_the_operator(&session) {
            return None;
        }
        let from = self.operator_project_of(&session).await?;
        let named = self.own_project_by_id(&from, call);
        let defaulted = self.first_mate_defaulted(named.as_ref().unwrap_or(call)).await;
        defaulted.or(named)
    }

    /// `call` with its path naming `from`, the first mate's own project, by its id where it named it by its name.
    fn own_project_by_id(&self, from: &str, call: &Call) -> Option<Call> {
        let prefix = "/projects/project/";
        let rest = call.path.strip_prefix(prefix)?;
        let end = rest.find(['/', '?']).unwrap_or(rest.len());
        let named = &rest[..end];
        if named == from {
            return None;
        }
        // Its own name, and no other project's: two projects of one name are told apart by their ids alone.
        let held = self.projects_held();
        let mut bearing = held.running().filter(|one| one.name().as_str() == named);
        let own = bearing.next().filter(|one| one.id().as_str() == from)?;
        if bearing.next().is_some() {
            return None;
        }
        let path = format!("{prefix}{}{}", own.id().as_str(), &rest[end..]);
        Some(Call { path, ..call.clone() })
    }

    /// The project a call names that `from` is not in, and what it asked.
    async fn call_names_outside(&self, from: &str, call: &Call) -> Option<(String, String)> {
        let body = call.body.as_deref().unwrap_or_default().as_bytes();
        let parts = segments(&call.path);
        match call.operation {
            "start_another_session" => {
                let starts: StartAnotherSessions = ipc::decode_body("a start", body).ok()?;
                let named = starts.manifest_id.iter().map(|id| (id, starts.title.clone(), starts.message.clone())).chain(starts.jobs.iter().filter_map(|job| job.manifest_id.as_ref().map(|id| (id, Some(job.title.clone()), Some(job.message.clone())))));
                named.into_iter().find_map(|(manifest, title, message)| {
                    let to = self.operator_repository_outside(from, manifest.as_str())?;
                    let words = format!("start \"{}\": {}", title.unwrap_or_default(), quoted(&message.unwrap_or_default()));
                    Some((to, words))
                })
            }
            "close_session" => {
                let close: CloseSession = ipc::decode_body("an end", body).ok()?;
                let to = self.operator_job_outside(from, close.session_id.as_str()).await?;
                Some((to, format!("end Job {}", close.session_id.as_str())))
            }
            "tell_session" => {
                let tell: TellSession = ipc::decode_body("a message", body).ok()?;
                let to = self.operator_job_outside(from, tell.session_id.as_str()).await?;
                Some((to, quoted(&tell.text)))
            }
            "stop_session" => {
                let stop: StopSession = ipc::decode_body("a stop", body).ok()?;
                let to = self.operator_job_outside(from, stop.session_id.as_str()).await?;
                Some((to, format!("stop Job {}", stop.session_id.as_str())))
            }
            "pause_session" => {
                let pause: PauseSession = ipc::decode_body("a pause", body).ok()?;
                let to = self.operator_job_outside(from, pause.session_id.as_str()).await?;
                Some((to, format!("pause Job {}", pause.session_id.as_str())))
            }
            "resume_session" => {
                let resume: ResumeSession = ipc::decode_body("a resume", body).ok()?;
                let to = self.operator_job_outside(from, resume.session_id.as_str()).await?;
                Some((to, format!("resume Job {}", resume.session_id.as_str())))
            }
            "prioritise_session" => {
                let prioritise: PrioritiseSession = ipc::decode_body("a priority", body).ok()?;
                let to = self.operator_job_outside(from, prioritise.session_id.as_str()).await?;
                Some((to, format!("prioritise Job {}", prioritise.session_id.as_str())))
            }
            "wait_on_job" => {
                let wait: WaitOnJob = ipc::decode_body("a wait on a job", body).ok()?;
                let on = self.job_addressed(&wait.on).await;
                let named = wait.session_id.iter().map(|one| one.as_str().to_string()).chain(std::iter::once(on));
                for job in named {
                    if let Some(to) = self.operator_job_outside(from, &job).await {
                        return Some((to, format!("set a wait naming Job {job}")));
                    }
                }
                None
            }
            "clear_wait" => {
                let clear: ClearWait = ipc::decode_body("a wait to clear", body).ok()?;
                let job = clear.session_id?.as_str().to_string();
                let to = self.operator_job_outside(from, &job).await?;
                Some((to, format!("clear the wait of Job {job}")))
            }
            // `/pull_requests/:repository/:number/merge`
            "merge_pull_request_by_number" | "enable_auto_merge" => {
                let (repository, number) = (parts.get(1)?, parts.get(2)?);
                let to = self.operator_repository_outside(from, repository)?;
                Some((to, format!("{} pull request #{number} in {repository}", if call.operation == "enable_auto_merge" { "merge when checks pass" } else { "merge" })))
            }
            // `/issues/:repository`, `/issues/:repository/:reference`, `/issue_queries/:repository/search`
            "list_issues" | "get_issue" | "search_issues" => {
                let repository = parts.get(1)?;
                let to = self.operator_repository_outside(from, repository)?;
                Some((to, format!("read the issues of {repository}")))
            }
            // `/projects/project/:project/holds`, `/projects/project/:project/holds/:hold/lift`
            // `/projects/project/:project/first_mate/acts`
            // `/projects/project/:project/first_mate/brings_examples`, `/projects/project/:project/first_mate/errands`
            // and `/projects/project/:project/first_mate/errands/:errand/end`
            "list_holds" | "set_hold" | "lift_hold" | "list_first_mate_acts" | "write_brings_example" | "list_brings_examples" | "set_errand" | "end_errand" | "list_errands" => {
                let project = parts.get(2)?;
                if *project == from {
                    return None;
                }
                let words = match call.operation {
                    "list_holds" => format!("read the holds on {}", self.project_name(project)),
                    "list_first_mate_acts" => format!("read the acts of the first mate of {}", self.project_name(project)),
                    "lift_hold" => format!("lift a hold on {}", self.project_name(project)),
                    "list_errands" => format!("read the errands of the first mate of {}", self.project_name(project)),
                    "set_errand" => format!("keep an errand for the first mate of {}", self.project_name(project)),
                    "end_errand" => format!("end an errand of the first mate of {}", self.project_name(project)),
                    "list_brings_examples" => format!("read the brings examples of the first mate of {}", self.project_name(project)),
                    "write_brings_example" => format!("write a brings example for the first mate of {}", self.project_name(project)),
                    _ => format!("set a hold on {}", self.project_name(project)),
                };
                Some((project.to_string(), words))
            }
            // `/projects/project/:project/first_mate/items/read`: the project is in the path and the Job in the body, and both
            // must be its own.
            "read_item" => {
                let project = parts.get(2)?;
                let read: Option<ReadItem> = ipc::decode_body("a reading of an ask", body).ok();
                let job = read.as_ref().map(|read| read.session_id.as_str().to_string()).unwrap_or_default();
                let words = format!("read an ask of Job {job}");
                if *project != from {
                    return Some((project.to_string(), words));
                }
                // A body that does not read reaches the route, which refuses it.
                read?;
                let to = self.operator_job_outside(from, &job).await?;
                Some((to, words))
            }
            // `/asks/file`: the project is in the body.
            "file_ask" => {
                let file: FileAsk = ipc::decode_body("an ask to file", body).ok()?;
                let project = file.project.trim();
                if project == from {
                    return None;
                }
                Some((project.to_string(), format!("file an ask in {}: {}", self.project_name(project), quoted(&file.words))))
            }
            // `/projects/project/:project/first_mate/leads`: its own project, and a repository named in it.
            "start_lead" => {
                let project = parts.get(2)?;
                let start: Option<StartLead> = ipc::decode_body("a lead", body).ok();
                let goal = start.as_ref().map(|one| quoted(&one.goal)).unwrap_or_default();
                if *project != from {
                    return Some((project.to_string(), format!("make a lead in {}: {goal}", self.project_name(project))));
                }
                let manifest = start.and_then(|one| one.manifest_id)?;
                let to = self.operator_repository_outside(from, manifest.as_str())?;
                Some((to, format!("make a lead in {}: {goal}", manifest.as_str())))
            }
            // `/projects/project/:project/first_mate/starts`, `.../starts/:start/settle`
            "list_held_starts" | "settle_start" => {
                let project = parts.get(2)?;
                if *project == from {
                    return None;
                }
                let words = match call.operation {
                    "list_held_starts" => format!("read the starts held for the first mate of {}", self.project_name(project)),
                    _ => format!("settle a start a Job of {} asked for", self.project_name(project)),
                };
                Some((project.to_string(), words))
            }
            // `/projects/project/:project/first_mate/reminders`, `.../reminders/:reminder/drop`
            "list_reminders" | "set_reminder" | "drop_reminder" => {
                let project = parts.get(2)?;
                if *project == from {
                    return None;
                }
                let words = match call.operation {
                    "list_reminders" => format!("read the reminders of {}", self.project_name(project)),
                    "drop_reminder" => format!("drop a reminder of {}", self.project_name(project)),
                    _ => format!("set a reminder for {}", self.project_name(project)),
                };
                Some((project.to_string(), words))
            }
            _ => None,
        }
    }

    /// The repository named, as its manifest's id: its folder's name, or the id itself.
    fn repository_id_of(&self, name: &str) -> Option<String> {
        self.repositories().hosted().into_iter().find_map(|one| {
            let id = one.manifest().id().as_str().to_string();
            let folder = std::path::Path::new(one.root()).file_name().map(|folder| folder.to_string_lossy().to_string());
            (id == name || folder.as_deref() == Some(name)).then_some(id)
        })
    }

    /// Whether `from`'s session may act on repository `manifest`: it is in a project that holds it, or no project holds it.
    /// `Some(project)` is a project that holds it where `from` is not one of them.
    pub fn operator_repository_outside(&self, from: &str, manifest: &str) -> Option<String> {
        let manifest = self.repository_id_of(manifest).unwrap_or_else(|| manifest.to_string());
        let held = self.projects_held();
        let holding: Vec<String> = held.holding(&ManifestId::carried(manifest).to_domain()).into_iter().map(|one| one.id().as_str().to_string()).collect();
        match holding.iter().any(|one| one == from) {
            true => None,
            false => holding.into_iter().next(),
        }
    }

    /// The project outside `from` that Job `job` is in, or [`NO_PROJECT`] for a Job in none: **only `from`'s own Jobs
    /// are its to act on.**
    pub async fn operator_job_outside(&self, from: &str, job: &str) -> Option<String> {
        match self.project_of_job(job).await {
            Some(project) if project == from => None,
            Some(project) => Some(project),
            None => Some(NO_PROJECT.to_string()),
        }
    }

    /// The refusal of a call of `from`'s session that names `to`, with [`OTHER_PROJECT`]. Nothing is done.
    fn held_across(&self, from: &str, to: &str, act: &str, words: &str) -> String {
        let (from_name, to_name) = (self.project_name(from), self.project_name(to));
        format!("{OTHER_PROJECT}: held: `{act}` names something in {to_name}, and this session is {from_name}'s. Nothing was done: {words}")
    }

    /// A project as he names it: its name, else its id.
    pub(crate) fn project_name(&self, id: &str) -> String {
        if id == NO_PROJECT {
            return "no project".to_string();
        }
        core_model::ScopeId::new(id).ok().and_then(|scope| self.projects_held().get(&scope).map(|one| one.name().as_str().to_string())).unwrap_or_else(|| id.to_string())
    }
}
