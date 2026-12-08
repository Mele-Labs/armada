//! The Logbook: what Fleet learns from every Session of a repository, with no person's press, so
//! the next agent does not learn it again. `docs/concepts/logbook.md`.
//!
//! **Fleet's half.** Distilling, curating, the passes and a person's acts over the store are
//! `fleet_logbook`'s; what is left here reaches repositories served, projects, a hosted Session,
//! the machine note or the mods, and hands what it read to [`fleet_logbook::Logbooks`].
//! [`wire`] answers `api::Logbook`; [`passes`] runs the distils, the backlog pass, the tidies and
//! the sorts off the turn; [`files`] writes the files the Logbook is mirrored to.

internal! {
mod files;
mod passes;
mod wire;
}

use store::{LogKind, LogSection};

use crate::daemon::Fleet;
pub use fleet_logbook::{answer, curating, noting, organizing, recalling, serving, sorting, tidying};
pub use fleet_logbook::{Logged, Source, QUESTION};

impl Fleet {
    /// Everything the Logbook holds for a repository: its entries, the habits and this Mac's, and
    /// what the machine note knows, as entries. Forgotten entries are not in it.
    pub async fn logbook_read(&self, root: &str) -> Vec<Logged> {
        self.logbook_read_in(Some(root)).await
    }

    /// [`Self::logbook_read`], or with no repository the habits and this Mac's alone.
    pub async fn logbook_read_in(&self, root: Option<&str>) -> Vec<Logged> {
        let key = root.map(crate::run_memory::places::key_of).unwrap_or_default();
        let projects = root.map(|root| self.projects_holding_root(root)).unwrap_or_default();
        let mut all = self.logbooks().learnt(&key, &projects).await;
        let missing = self.missing_now().await;
        all.extend(
            missing
                .iter()
                .map(|name| Logged::folded(Source::Machine, LogKind::Environment, crate::machine_note::missing_line(name), 0)),
        );
        let browser = crate::machine_note::browser_line(adapters::browser_shell::found().as_deref());
        all.push(Logged::folded(Source::Machine, LogKind::Environment, browser, 0));
        all
    }

    /// The id of a project Fleet holds, or the refusal that says it holds none by that id.
    pub async fn logbook_project(&self, named: &str) -> Result<String, api::Refusal> {
        let projects = self.projects_held_read().await;
        let held = core_model::ScopeId::new(named).ok().and_then(|id| projects.get(&id).map(|one| one.id().as_str().to_string()));
        held.ok_or_else(|| {
            api::Refusal::NotFound(ipc::WireError::raised(crate::projects::NO_SUCH_PROJECT, format!("Fleet holds no project {named}"), self.run_id()))
        })
    }

    /// The ids of the projects that hold the repository at `root`, by its Manifest's id, or the implicit one it carries before it has an `armada.yml`.
    pub fn projects_holding_root(&self, root: &str) -> Vec<String> {
        let Some(repository) = self.repositories().at(root) else { return Vec::new() };
        let id = match repository.manifest() {
            Some(manifest) => manifest.id().clone(),
            None => ipc::ManifestId::carried(repository.implicit_id()).to_domain(),
        };
        self.projects_held().holding(&id).into_iter().map(|one| one.id().as_str().to_string()).collect()
    }

    /// The entries to serve a repository's next agent: standing ones, tripped first, then by how
    /// many Sessions bore each out, then the most recent, cut to `budget` tokens. Each learnt one
    /// served is marked, which keeps it from fading. The start note calls it.
    pub async fn logbook_to_serve(&self, root: &str, budget: usize) -> Vec<Logged> {
        let served = serving::served(self.logbook_read(root).await, budget);
        self.logbooks().marked(&served).await;
        served
    }

    /// The Logbook note a Session's process is started with: habits, then the repository's
    /// standing entries, then this Mac, about [`noting::NOTE_TOKENS`] in all. `root` is `None` for
    /// a Session with no repository, which is handed the habits and this Mac's.
    pub async fn logbook_note_of(&self, root: Option<&str>) -> Option<String> {
        let served = self.logbook_to_serve(root.unwrap_or_default(), noting::NOTE_TOKENS - noting::HEADER_TOKENS).await;
        noting::note(&served)
    }

    /// What a subagent starting under `session` is handed for the paths its `prompt` names, as a
    /// note, then the owner's ways (`crate::ways`). A Session Fleet does not know, or one
    /// with no repository, is handed the habits alone.
    pub async fn logbook_for_subagent(&self, session: &str, prompt: &str) -> String {
        let (manifest, project) = {
            let store = self.store().lock().await;
            (store.session(session).ok().flatten().and_then(|row| row.manifest_id), store.hosting(session).ok().flatten().and_then(|hosting| hosting.project))
        };
        let root = manifest.and_then(|id| self.served_named(Some(&ipc::ManifestId::carried(&id))).ok()).map(|one| one.root().to_string());
        let named = recalling::named_paths(prompt, root.as_deref().unwrap_or_default());
        let all = self.logbook_read(root.as_deref().unwrap_or_default()).await;
        let handed = recalling::for_subagent(all, &named, recalling::SUBAGENT_TOKENS - noting::SUBAGENT_HEADER_TOKENS);
        self.logbooks().marked(&handed).await;
        // The owner's ways go to every helper too, so what it hands back is what he takes in, and so do the holds on
        // the session's project.
        let ways = match project {
            Some(project) => match self.holds_note(&project).await {
                Some(holds) => format!("{holds}\n\n{}", self.ways_note()),
                None => self.ways_note(),
            },
            None => self.ways_note(),
        };
        match noting::subagent_note(&handed) {
            Some(note) => format!("{note}\n\n{ways}"),
            None => ways,
        }
    }

    /// The entries of the repository `manifest` names, the habits and this Mac's, that hold the
    /// words of `query`, best first. Marks nothing served.
    pub async fn logbook_recalled(
        &self,
        manifest: Option<&ipc::ManifestId>,
        query: &str,
        section: Option<&str>,
    ) -> Result<ipc::Recalled, api::Refusal> {
        let unasked = |what: String| {
            api::Refusal::Unacceptable(ipc::WireError::raised("fleet.session_unnamed", what, self.run_id()))
        };
        if query.trim().is_empty() {
            return Err(unasked("recall needs words to look for".to_string()));
        }
        let section = match section {
            None => None,
            Some(word) => Some(LogSection::of_text(word.trim()).ok_or_else(|| unasked(format!("`{word}` is not a section: `repo`, `project`, `habits` or `machine`")))?),
        };
        let root = self.served_named(manifest)?.root().to_string();
        let found = recalling::searched(self.logbook_read(&root).await, query, section);
        Ok(ipc::Recalled {
            entries: found
                .into_iter()
                .map(|one| ipc::RecalledEntry {
                    section: one.entry.section.as_text().to_string(),
                    kind: one.entry.kind.as_text().to_string(),
                    state: one.entry.state.as_text().to_string(),
                    confirmed_by: one.borne_out() as u32,
                    text: one.entry.text,
                })
                .collect(),
        })
    }
}
