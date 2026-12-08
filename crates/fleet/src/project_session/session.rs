//! The session itself: a hosted session for one project, with Fleet's tools. **It has no repository, no slot and no
//! Manifest.** It starts in a folder of its own under the sessions' folder, as a Mod Job starts in the mods folder, so
//! the door answers it without a Manifest and offers it the reads and acts that name their repository themselves. A
//! hand on at the context limit keeps `operator` and the project on the successor.

use std::path::PathBuf;
use std::sync::Arc;

use api::Refusal;
use ipc::{CloseSession, ManifestId, SessionVoice, StartSession};

use crate::daemon::Fleet;
use crate::session_host::Marked;


/// Its first turn. Its rules are in its system prompt, so this only wakes it.
const BEGIN: &str = "You are up. Your watch starts now.";

/// The refusal for an act only a project's session may make.
pub const NOT_THE_OPERATOR: &str = "fleet.not_the_operator";

impl Fleet {
    /// Whether `id` is a project's session, as its placed process says.
    pub fn session_is_the_operator(&self, id: &str) -> bool {
        self.hosts().of(id).state().operator
    }

    /// The folder the sessions run in, beside the journal. Each project's is under it, named for the project.
    pub fn operator_dir(&self) -> PathBuf {
        let journal = self.journal_dir();
        journal.parent().map(|home| home.join("session")).unwrap_or_else(|| journal.join("session"))
    }

    /// Every live session as its project and id, oldest first. A session of no project, which an earlier Fleet
    /// started, has the empty project.
    pub async fn operator_sessions(&self) -> Vec<(String, String)> {
        let hostings = self.store().lock().await.live_operator_hostings().unwrap_or_default();
        hostings.into_iter().map(|hosting| (hosting.project.unwrap_or_default(), hosting.session_id)).collect()
    }

    /// The project the session `session_id` is for, where it is one.
    pub async fn operator_project_of(&self, session_id: &str) -> Option<String> {
        let hosting = self.store().lock().await.hosting(session_id).ok().flatten()?;
        hosting.project.filter(|_| hosting.operator)
    }

    /// Refuse a caller that is not a project's session, and name the session otherwise.
    pub fn operator_called(&self, caller: Option<api::Caller>) -> Result<String, Refusal> {
        caller
            .and_then(|caller| self.session_holding(&caller))
            .filter(|id| self.session_is_the_operator(id))
            .ok_or_else(|| self.hosted_refusal(NOT_THE_OPERATOR, "only a project's own session may call this"))
    }

    /// Refuse a call through the door that is not a project's session, and let through a call that arrived by no door.
    /// **The door is the only thing that places a caller** (`api::acting::asking`), so a call with none is the person's own
    /// from Bridge, and `api::callers::THE_PERSONS_OWN` has already refused it to a process held inside a Job.
    pub fn owner_or_operator_called(&self, caller: Option<api::Caller>) -> Result<(), Refusal> {
        match caller {
            None => Ok(()),
            Some(_) => self
                .operator_called(caller)
                .map(drop)
                .map_err(|_| self.hosted_refusal(NOT_THE_OPERATOR, "only Bridge or a project's own session may call this")),
        }
    }

    /// Once a tick: start the session of every project that wants one and has none, and end the session of every project
    /// that does not. **Fleet makes no project here**: a repository in no project stays in none.
    pub async fn project_sessions_kept(self: &Arc<Self>) {
        let _one = self.project_session_seat().session.lock().await;
        let wanted = self.project_sessions_wanted().await;
        let live = self.operator_sessions().await;
        for project in wanted.iter().filter(|project| !live.iter().any(|(has, _)| has == *project)) {
            if let Err(why) = self.project_session_started(project).await {
                self.warned("a project's session did not start", format!("{project}: {why:?}"));
            }
        }
        for (project, id) in live.iter().filter(|(has, _)| wanted.contains(has)) {
            self.contract_told(project, id).await;
        }
        for (_, id) in live.iter().filter(|(has, _)| !wanted.contains(has)) {
            if let Err(why) = self.closed_and_parked(CloseSession { session_id: ipc::SessionId::carried(id) }).await {
                self.warned("a project's session did not end", format!("{id}: {why:?}"));
            }
        }
    }

    /// Tell `project`'s running session its contract where it reads otherwise than it was last told. **A session's own
    /// start reads the contract**, so the first time a session is seen here only marks the contract it started with.
    async fn contract_told(self: &Arc<Self>, project: &str, id: &str) {
        let contract = super::contract::told(&self.first_mate_of(project).await.unwrap_or_default());
        let before = self.project_session_seat().told.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(project.to_string(), contract.clone());
        if before.is_none_or(|before| before == contract) {
            return;
        }
        let text = format!("He changed your contract. It now reads:\n\n{contract}");
        if let Err(why) = self.told_news_by_fleet(id, &text, ipc::Notice::Taught).await {
            self.warned("a first mate was not told its contract changed", format!("{project}: {why:?}"));
        }
    }

    /// The projects whose session should run now: those whose first mate contract is on (`contract`). A session of a
    /// project whose contract is off, or of one he no longer has, is ended.
    async fn project_sessions_wanted(&self) -> Vec<String> {
        self.first_mates_on().await
    }

    /// Start `project`'s session under its first mate's name, and send its first turn. A tick that finds it wanted calls
    /// this.
    pub async fn project_session_started(self: &Arc<Self>, project: &str) -> Result<String, Refusal> {
        let dir = self.operator_dir().join(project);
        std::fs::create_dir_all(&dir).map_err(|why| self.hosted_refusal("fleet.operator_session_folder", &format!("the session's folder could not be made: {why}")))?;
        // The contract its start reads, marked as told.
        let contract = super::contract::told(&self.first_mate_of(project).await.unwrap_or_default());
        self.project_session_seat().told.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(project.to_string(), contract);
        let start = self.operator_start_of(project, Some(self.first_mate_name(project).await)).await;
        let id = self.started_hosted(start, Marked::Operator).await?.id.as_str().to_string();
        self.first_message_from(&id, SessionVoice::You, BEGIN).await?;
        Ok(id)
    }

    /// What `project`'s session is started with beyond the model: the first mate's rules, then its contract as he
    /// wrote it, read again at every start, so a session restarted or handed on holds the contract as saved.
    pub async fn operator_prompt_of(&self, project: &str) -> adapters::OperatorPrompt {
        let contract = self.first_mate_of(project).await.unwrap_or_default();
        let named = format!(
            "Your project is {} and its id is {project}. Pass that id as `:project`, never the name, in every path that names a project.",
            self.project_name(project)
        );
        adapters::OperatorPrompt { extra: format!("{named}\n\n{}", super::contract::told(&contract)), ..adapters::OperatorPrompt::default() }
    }

    /// The start of `project`'s session, on the strongest model switched on, Opus where it is, whatever the Job default
    /// says: its calls are judgement, and it hands quick replies and lookups to a subagent on a fast model itself. The
    /// roster runs strongest first, and a model not on it would be set back to the Job default at the process's start.
    /// At the Session default's effort. **The one start both a first session
    /// and its successor take.**
    pub async fn operator_start_of(&self, project: &str, title: Option<String>) -> StartSession {
        StartSession {
            harness: None,
            project: Some(project.to_string()),
            manifest_id: ManifestId::carried(""),
            title,
            model: self.models_on().into_iter().next(),
            effort: None,
            mode: None,
            root: None,
            fork: None,
            request: None,
            after: None,
            held: false,
            project_rows: Vec::new(),
            on_your_words: None,
            workflow: None,
        }
    }

    /// `project` as one of his own, or the refusal that says there is none.
    pub async fn operator_project_known(&self, project: &str) -> Result<String, Refusal> {
        let kept = self.store().lock().await.projects().map_err(|why| self.ledger_fault(why))?;
        match kept.projects.iter().any(|one| one.id == project) {
            true => Ok(project.to_string()),
            false => Err(Refusal::NotFound(ipc::WireError::raised(crate::projects::NO_SUCH_PROJECT, format!("there is no project {project}"), self.run_id()))),
        }
    }
}
