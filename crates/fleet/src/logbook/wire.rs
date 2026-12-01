//! The Logbook as the wire has it: `get_logbook`, `edit_logbook_entry`, `lock_logbook_entry`,
//! `forget_logbook_entry`, `teach_logbook_entry`, `tidy_logbook` and Organize.
//! `docs/concepts/logbook.md`, and `fleet_logbook::acting` for the entries as the wire reads them.
//!
//! **Fleet's half**: which repository or project an act names, the mods a forgotten teaching
//! made, and the files written after an act. The store is `Logbooks`'.

use std::sync::Arc;

use api::{Logbook, Refusal};
use fleet_logbook::acting::{section_in, PROJECT_MISSING, REPOSITORY_MISSING};
use fleet_logbook::tidying::ask_model;
use ipc::{
    AppliedOrganizeLogbook, ApplyOrganizeLogbook, DismissedOrganizeLogbook, EditLogbookEntry, ForgottenLogbookEntry, LockLogbookEntry,
    LogbookEntry, LogbookSection, LogbookState, OrganizeAction, OrganizeLogbook, OrganizingLogbook, TeachLogbookEntry, TidiedLogbook,
    TidyLogbook, WireError,
};
use store::{LogEntry, LogSection};

use crate::daemon::Fleet;
use crate::run_memory::places::key_of;

impl Fleet {
    /// The root of the repository a key names, where Fleet holds one.
    fn logbook_root_of(&self, key: &str) -> Option<String> {
        if key.is_empty() {
            return None;
        }
        self.repositories().every().iter().map(|one| one.root().to_string()).find(|root| key_of(root) == key)
    }

    /// The repository a root names: any Fleet holds, with a Manifest or without, since a Job runs on either
    /// and `/repositories` lists both.
    fn logbook_repository(&self, repository: &str) -> Result<String, Refusal> {
        match self.repositories().at(repository) {
            Some(held) => Ok(held.root().to_string()),
            None => Err(Refusal::NotFound(WireError::raised(
                crate::run_memory::NOT_SERVED,
                format!("Fleet does not serve {repository}"),
                self.run_id(),
            ))),
        }
    }

    /// An entry as the wire reads it after an act.
    async fn logbook_entry_wired(&self, entry: LogEntry) -> LogbookEntry {
        let root = self.logbook_root_of(&entry.repository);
        self.logbooks().entry_wired(entry, root.as_deref()).await
    }

    /// Write the files after an act, as a Session's distil does. The habits and this Mac's go out
    /// beside a served repository's, any one when the entry is not a repository's.
    async fn logbook_mirrored(&self, key: &str) {
        let served: Vec<String> = self.repositories().served().iter().map(|one| one.root().to_string()).collect();
        let root = served.iter().find(|root| !key.is_empty() && key_of(root) == key).or(served.first());
        if let Some(root) = root {
            self.logbook_written(root).await;
        }
    }

    /// Start an Organize look on a task of its own, and return at once. Where one is already going
    /// nothing starts. `sorts` places topics first, which needs the model. The result replaces a
    /// held one only when the look finishes.
    pub fn logbook_organize_started_with<F, Fut>(
        self: &Arc<Self>,
        organize: OrganizeLogbook,
        sorts: bool,
        ask: F,
    ) -> Result<(), Refusal>
    where
        F: Fn(String) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = Result<String, String>> + Send,
    {
        let roots: Vec<String> = match &organize.repository {
            Some(root) => vec![self.logbook_repository(root)?],
            None => self.repositories().served().iter().map(|served| served.root().to_string()).collect(),
        };
        if !self.logbooks().organize_claimed() {
            return Ok(());
        }
        let keys: Vec<String> = roots.iter().map(|root| key_of(root)).collect();
        let fleet = Arc::clone(self);
        tokio::spawn(async move {
            fleet.logbooks().organize(organize.action, &keys, sorts, &ask).await;
        });
        Ok(())
    }
}

impl Logbook for Fleet {
    async fn get_logbook(
        &self,
        repository: Option<String>,
        section: Option<LogbookSection>,
        state: Option<LogbookState>,
    ) -> Result<ipc::Logbook, Refusal> {
        let root = repository.map(|repository| self.logbook_repository(&repository)).transpose()?;
        let all = self.logbook_read_in(root.as_deref()).await;
        Ok(self.logbooks().book(all, root.as_deref(), section, state).await)
    }

    async fn edit_logbook_entry(&self, entry_id: String, edit: EditLogbookEntry) -> Result<LogbookEntry, Refusal> {
        let entry = self.logbooks().edited(&entry_id, edit).await?;
        self.logbook_mirrored(&entry.repository).await;
        Ok(self.logbook_entry_wired(entry).await)
    }

    async fn lock_logbook_entry(&self, entry_id: String, lock: LockLogbookEntry) -> Result<LogbookEntry, Refusal> {
        let entry = self.logbooks().locked(&entry_id, lock).await?;
        self.logbook_mirrored(&entry.repository).await;
        Ok(self.logbook_entry_wired(entry).await)
    }

    async fn forget_logbook_entry(&self, entry_id: String) -> Result<ForgottenLogbookEntry, Refusal> {
        // The mods a teaching made from this entry go with it, and under the same lock.
        let mods = self.mods_dir();
        let (entry, taken) = self.logbooks().forgotten(&entry_id, || crate::teaching::forget_effects(&mods, &entry_id)).await?;
        if !taken.is_empty() {
            let _ = self.mods_announced().await;
        }
        self.logbook_mirrored(&entry.repository).await;
        Ok(ForgottenLogbookEntry { id: entry_id })
    }

    async fn tidy_logbook(self: Arc<Self>, tidy: TidyLogbook) -> Result<TidiedLogbook, Refusal> {
        self.logbook_tidy_started(tidy.repository).map_err(|why| self.logbooks().fault(why))?;
        Ok(TidiedLogbook { running: true })
    }

    async fn organize_logbook(self: Arc<Self>, organize: OrganizeLogbook) -> Result<OrganizingLogbook, Refusal> {
        // Stale asks no model, so a machine that cannot put the call together still finds it.
        let explaining = self.writing_retros().ok().map(Arc::new);
        if explaining.is_none() && organize.action != OrganizeAction::Stale {
            return Err(self.logbooks().fault("the call could not be put together on this machine"));
        }
        let sorts = explaining.is_some();
        self.logbook_organize_started_with(organize, sorts, move |question: String| {
            let explaining = explaining.clone();
            async move {
                match explaining {
                    Some(explaining) => ask_model(&explaining, &question).await,
                    None => Err("the call could not be put together on this machine".to_string()),
                }
            }
        })?;
        Ok(OrganizingLogbook { running: true })
    }

    async fn dismiss_organize_logbook(&self) -> Result<DismissedOrganizeLogbook, Refusal> {
        self.logbooks().organize_dismissed();
        Ok(DismissedOrganizeLogbook {})
    }

    async fn apply_organize_logbook(&self, apply: ApplyOrganizeLogbook) -> Result<AppliedOrganizeLogbook, Refusal> {
        let stands_at = usize::try_from(self.machine_settings().now().get(config::settings::LOGBOOK_STANDS_AT)).unwrap_or(0);
        let (applied, keys) = self.logbooks().organize_applied(apply, stands_at).await?;
        for key in keys {
            self.logbook_mirrored(&key).await;
        }
        Ok(applied)
    }

    async fn teach_logbook_entry(&self, teach: TeachLogbookEntry) -> Result<LogbookEntry, Refusal> {
        let text = self.logbooks().text(&teach.text)?;
        let section = section_in(teach.section);
        let root = match section {
            LogSection::Repo => {
                let named = teach.repository.ok_or_else(|| {
                    self.logbooks().refused(REPOSITORY_MISSING, "A repository entry needs the repository it is for.".to_string())
                })?;
                Some(self.logbook_repository(&named)?)
            }
            LogSection::Habits | LogSection::Machine | LogSection::Project => None,
        };
        // A project entry is kept under the project's id, where a repository's is under its key.
        let key = match section {
            LogSection::Project => {
                let named = teach.project.ok_or_else(|| {
                    self.logbooks().refused(PROJECT_MISSING, "A project entry needs the project it is for.".to_string())
                })?;
                self.logbook_project(&named).await?
            }
            _ => root.as_deref().map(key_of).unwrap_or_default(),
        };
        let entry = self.logbooks().taught(section, &key, teach.kind, &text, &teach.paths, teach.source).await?;
        self.logbook_mirrored(&key).await;
        Ok(self.logbook_entry_wired(entry).await)
    }
}
