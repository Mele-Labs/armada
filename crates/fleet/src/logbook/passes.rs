//! The Logbook's passes off the turn, as Fleet starts them: a Session's distil, the one pass over
//! the open lessons, the tidies and the sorts. `docs/concepts/logbook.md`.
//!
//! **Fleet's half.** Each finds the repository a Session worked in, what it ran, the prompts and
//! the model in force, and the settings, and hands them to `fleet_logbook`, whose passes keep the
//! answer. Every one is quiet: a failed call keeps nothing, and the next tick asks again.

use std::collections::BTreeMap;
use std::future::Future;
use std::sync::Arc;

use adapters::session_runs::Record;
use core_model::Timestamp;
use fleet_logbook::answer::Ran;
use fleet_logbook::curating::Rules;
use fleet_logbook::distilling::Gathered;
use fleet_logbook::tidying::ask_model;

use crate::daemon::Fleet;
use crate::run_memory::places::key_of;
use crate::retro::record::cut;

/// The most commands a record carries, the newest.
const MOST_RAN: usize = 80;
/// The most of a command, or of what it printed.
const COMMAND: usize = 300;
const PRINTED: usize = 200;

/// The commands a Session ran after `since`, each with how it came back, newest [`MOST_RAN`].
pub fn ran_since(records: &[Record], since: u64) -> Vec<Ran> {
    let mut out: Vec<Ran> = Vec::new();
    let mut calls: Vec<(String, String)> = Vec::new();
    for record in records {
        match record {
            Record::Call { id, command, at_ms, .. } if *at_ms > since => calls.push((id.clone(), command.clone())),
            Record::Call { .. } => {}
            Record::Done { id, failed, exit, said } => {
                if let Some(at) = calls.iter().position(|(call, _)| call == id) {
                    let (_, command) = calls.remove(at);
                    out.push(Ran { cite: String::new(), command: cut(&command, COMMAND), failed: *failed, exit: *exit, said: cut(said.trim(), PRINTED) });
                }
            }
        }
    }
    let over = out.len().saturating_sub(MOST_RAN);
    out.drain(..over);
    for (n, one) in out.iter_mut().enumerate() {
        one.cite = format!("ran:{}", n + 1);
    }
    out
}

fn millis(at: &str) -> u64 {
    Timestamp::from_rfc3339(at).epoch_millis().unwrap_or(0).max(0) as u64
}

impl Fleet {
    /// Start the next distil on a task of its own, where none is running. Called on the notice
    /// loop's tick, so a Session's end never waits on it.
    pub fn logbook_distils_run(self: &Arc<Self>) {
        let Some(session) = self.logbooks().next_distil() else { return };
        let fleet = Arc::clone(self);
        tokio::spawn(async move {
            // Quiet, as run memory is: nothing was kept, so the Session's next distil reads it again.
            let _ = fleet.logbook_distilled(&session).await;
            fleet.logbooks().distil_ended();
        });
    }

    /// Distil one Session and curate what it says. `Err` is why nothing was kept.
    pub async fn logbook_distilled(self: &Arc<Self>, id: &str) -> Result<(), String> {
        let (session, since) = {
            let store = self.store().lock().await;
            let session = store.session(id).map_err(|why| why.to_string())?.ok_or("no such job")?;
            (session, store.logbook_last_distil(id).map_err(|why| why.to_string())?)
        };
        let manifest = session.manifest_id.clone().ok_or("the job names no repository")?;
        let served = self.served_named(Some(&ipc::ManifestId::carried(&manifest))).map_err(|_| "its repository is not served")?;
        let root = served.root().to_string();
        let key = key_of(&root);
        let until = self.now().as_str().to_string();
        let gathered = self.session_sources(&session, since.as_deref(), &until, None).await.map_err(|why| why.error().message.clone())?;
        if !crate::retro::has_news(&gathered.thread, since.as_deref(), &until) {
            return Ok(());
        }
        let ran = ran_since(self.hosts().of(id).state().runs.records(), since.as_deref().map_or(0, millis));
        let held = self.logbook_read(&root).await;
        let explaining = self.writing_retros().map_err(|_| "the call could not be put together on this machine")?;
        let distil = Gathered { session: id, key: &key, until: &until, record: &gathered.record, ran: &ran };
        let rules = Rules::now(&self.machine_settings().now());
        self.logbooks().distilled(distil, held, &self.prompts(), &explaining, rules).await?;
        self.logbook_written(&root).await;
        // This task is the distil's own, so the sort never holds up a noting.
        self.logbook_sorted(&root, true).await;
        Ok(())
    }

    /// Start the pass over the open lessons on a task of its own, once in this process. Called on
    /// the notice loop's tick, so it never holds up a turn.
    pub fn logbook_backlog_run(self: &Arc<Self>) {
        if !self.logbooks().backlog_claimed() {
            return;
        }
        let fleet = Arc::clone(self);
        tokio::spawn(async move {
            // Quiet, as a distil is: a failed batch leaves its lessons open and the next start asks again.
            let _ = fleet.logbook_backlog_moved().await;
        });
    }

    async fn logbook_backlog_moved(self: &Arc<Self>) -> Result<(), String> {
        let Some(open) = self.logbooks().backlog_open().await? else { return Ok(()) };
        let mut keys = BTreeMap::new();
        for lesson in &open {
            if !keys.contains_key(&lesson.session_id) {
                keys.insert(lesson.session_id.clone(), self.repository_key_of(&lesson.session_id).await);
            }
        }
        let explaining = self.writing_retros().map_err(|_| "the call could not be put together on this machine")?;
        self.logbooks().backlog_moved(open, &keys, &explaining, Rules::now(&self.machine_settings().now())).await
    }

    /// The key of the repository a Job worked in. Empty where the Job names none or it is not served.
    async fn repository_key_of(&self, session: &str) -> String {
        let manifest = self.store().lock().await.session(session).ok().flatten().and_then(|one| one.manifest_id);
        let Some(manifest) = manifest else { return String::new() };
        match self.served_named(Some(&ipc::ManifestId::carried(&manifest))) {
            Ok(served) => key_of(served.root()),
            Err(_) => String::new(),
        }
    }

    /// Sort one served repository by its root, asking the retro model. **Quiet**: a failed call
    /// places nothing and the next pass asks again. Never called where a noting waits on it.
    pub async fn logbook_sorted(&self, root: &str, shared: bool) {
        let Ok(explaining) = self.writing_retros() else { return };
        self.logbooks().sorted(&key_of(root), shared, &explaining).await;
    }

    /// Start tidying the repositories that are due, on a task of its own, one pass at a time.
    /// Called on the notice loop's tick, so it never holds up a turn.
    pub fn logbook_tidy_run(self: &Arc<Self>) {
        if !self.logbooks().tidy_claimed() {
            return;
        }
        let fleet = Arc::clone(self);
        tokio::spawn(async move {
            fleet.logbook_tidy_due().await;
            fleet.logbooks().tidy_ended();
        });
    }

    /// Start a tidy on a task of its own, and return at once. Where a pass is already running
    /// (this one's or the tick's) nothing starts: the one going will fold what is there.
    pub fn logbook_tidy_started_with<F, Fut>(self: &Arc<Self>, repository: Option<String>, ask: F)
    where
        F: Fn(String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<String, String>> + Send,
    {
        if !self.logbooks().tidy_claimed() {
            return;
        }
        let fleet = Arc::clone(self);
        tokio::spawn(async move {
            // Quiet: a failed pass changes nothing and leaves the last result as it was.
            let _ = fleet.logbook_tidied_asking(repository.as_deref(), ask).await;
            fleet.logbooks().tidy_ended();
        });
    }

    /// [`Self::logbook_tidy_started_with`] asking the retro model.
    pub fn logbook_tidy_started(self: &Arc<Self>, repository: Option<String>) -> Result<(), String> {
        let explaining = Arc::new(self.writing_retros().map_err(|_| "the call could not be put together on this machine")?);
        self.logbook_tidy_started_with(repository, move |question: String| {
            let explaining = Arc::clone(&explaining);
            async move { ask_model(&explaining, &question).await }
        });
        Ok(())
    }

    async fn logbook_tidy_due(self: &Arc<Self>) {
        for served in self.repositories().served() {
            let root = served.root().to_string();
            if !self.logbooks().tidy_due(&key_of(&root)).await {
                continue;
            }
            // Quiet, as a distil is: a failed call changes nothing and the tick asks again after a day.
            let _ = self.logbook_tidied(Some(&root)).await;
        }
    }

    /// Tidy one served repository by its root, or every one, now. The count is the entries folded
    /// into another. `Err` is the last repository whose call failed; the others were tidied.
    pub async fn logbook_tidied(&self, repository: Option<&str>) -> Result<usize, String> {
        let explaining = self.writing_retros().map_err(|_| "the call could not be put together on this machine")?;
        self.logbook_tidied_asking(repository, |question: String| {
            let explaining = &explaining;
            async move { ask_model(explaining, &question).await }
        })
        .await
    }

    /// [`Self::logbook_tidied`] with the model's answer from `ask`.
    pub async fn logbook_tidied_asking<F, Fut>(&self, repository: Option<&str>, ask: F) -> Result<usize, String>
    where
        F: Fn(String) -> Fut,
        Fut: Future<Output = Result<String, String>>,
    {
        let roots: Vec<String> = match repository {
            Some(root) => vec![root.to_string()],
            None => self.repositories().served().iter().map(|served| served.root().to_string()).collect(),
        };
        let stands_at = usize::try_from(self.machine_settings().now().get(config::settings::LOGBOOK_STANDS_AT)).unwrap_or(0);
        let (mut folded, mut failed) = (0, None);
        for root in roots {
            match self.logbooks().tidy_pass(&key_of(&root), &ask, stands_at).await {
                Ok(count) => {
                    folded += count;
                    if count > 0 {
                        self.logbook_written(&root).await;
                    }
                }
                Err(why) => failed = Some(why),
            }
        }
        self.logbooks().tidy_finished(folded, failed.is_some());
        failed.map_or(Ok(folded), Err)
    }
}
