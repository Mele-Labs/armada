//! The models the harness offers, as Fleet last asked for them.
//!
//! **Asked after Fleet is serving, never before.** The answer comes from a process the
//! adapter starts, so nothing waits on it: until it has come, and wherever it cannot, the
//! built-in names ship and the answer says it did not read them, and why. A read moves
//! what ships as `models.roster` to the names it found, so a roster nobody saved is every
//! model the harness offers; a roster somebody saved still wins.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use config::settings::{self as keys, Key};
use adapters::{HarnessModel, HostedHarness};
use ipc::{Event, HarnessChoice, ModelChoices, ModelsRead, OfferedModel};
use tokio::task::JoinHandle;

use crate::daemon::Fleet;

/// What asks the harness for its models. **A seam so Fleet names no vendor**, and a test
/// can plant an answer. Blocking: Fleet runs it off the async threads.
pub trait ModelReader: Send + Sync + 'static {
    /// The models offered by an alias, each with `on` unset; or the reason it could not.
    fn read(&self) -> Result<Vec<OfferedModel>, String>;

    /// Which install of the harness would answer now, as words that change when it is updated.
    /// **Starts no process**, since it is looked at on a timer. `None` where it cannot be told.
    fn install(&self) -> Option<String> {
        None
    }
}

/// How often Fleet looks for an update of the harness.
pub const EVERY: Duration = Duration::from_secs(60);

/// The last answer, and who gives the next.
#[derive(Default)]
pub struct ModelsHeld {
    reader: OnceLock<Arc<dyn ModelReader>>,
    answer: Mutex<Option<Result<Vec<OfferedModel>, String>>>,
    /// The install that gave `answer`.
    asked_of: Mutex<Option<String>>,
    /// What Codex last listed, and the Codex it was asked of. **Held because `models_now` is read
    /// on every settings read and asking starts a process.**
    codex: Mutex<Option<(String, Result<Vec<HarnessModel>, String>)>>,
    /// One ask at a time, so a press of fresh during the start's ask waits and reads the same answer.
    asking: tokio::sync::Mutex<()>,
}

impl ModelsHeld {
    fn codex(&self) -> std::sync::MutexGuard<'_, Option<(String, Result<Vec<HarnessModel>, String>)>> {
        self.codex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn answer(&self) -> std::sync::MutexGuard<'_, Option<Result<Vec<OfferedModel>, String>>> {
        self.answer.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn asked_of(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        self.asked_of.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Why nothing has been read, said when nothing has asked or nothing can.
const NOT_ASKED: &str = "The agent has not been asked for its models yet.";
const NO_READER: &str = "Nothing here can ask the agent for its models.";
const CODEX_NOT_ASKED: &str = "Codex has not been asked for its models yet.";

impl Fleet {
    /// What asks the harness, handed in by the composition root once Fleet is built.
    pub fn reading_models_with(&self, reader: Arc<dyn ModelReader>) {
        let _ = self.models_held().reader.set(reader);
    }

    /// Ask the harness and hold the answer, moving what ships as the roster to what it found.
    /// **Blocks only this task**: the process runs on a blocking thread. Says so on the
    /// stream when the answer is not the one held, so Bridge reads the models again.
    pub async fn models_asked(&self) {
        let held = self.models_held();
        let _one = held.asking.lock().await;
        let answer = match held.reader.get() {
            None => Err(NO_READER.to_string()),
            Some(reader) => {
                let reader = Arc::clone(reader);
                // The install is told before it is asked, so an update during the read is still seen as one.
                let (install, answer) = tokio::task::spawn_blocking(move || (reader.install(), reader.read()))
                    .await
                    .unwrap_or_else(|_| (None, Err(String::from("The question to the agent was cut short."))));
                *held.asked_of() = install;
                answer
            }
        };
        if let Ok(rows) = &answer {
            let names: Vec<String> = rows.iter().map(|row| row.name.clone()).collect();
            self.machine_settings().offering(&names);
        }
        let changed = held.answer().replace(answer.clone()) != Some(answer);
        let codex_changed = self.codex_models_asked().await;
        if changed || codex_changed {
            self.publish(Event::SettingsChanged(self.machine_settings().listed()));
        }
    }

    /// Ask again where the harness was updated since it last answered: an alias then names a newer
    /// model. **An install that cannot be told, as in the middle of an update, is not a new one.**
    pub async fn models_asked_after_an_update(&self) {
        let held = self.models_held();
        let Some(reader) = held.reader.get().map(Arc::clone) else { return };
        let Ok(Some(now)) = tokio::task::spawn_blocking(move || reader.install()).await else { return };
        let updated = held.asked_of().as_ref().is_some_and(|was| *was != now);
        if updated {
            self.models_asked().await;
        }
    }

    /// Ask Codex for the models its account offers and hold them, where it is installed. **Blocks
    /// only this task.** Answers whether what is held changed, for the caller to say on the stream.
    pub(crate) async fn codex_models_asked(&self) -> bool {
        self.codex_probed();
        let Some(codex) = self.hosts().processes().codex_path() else { return false };
        let asked_of = codex.clone();
        let asked = tokio::task::spawn_blocking(move || adapters::ask_codex_models(&asked_of))
            .await
            .unwrap_or_else(|_| Err(String::from("The question to Codex was cut short.")));
        let was = self.models_held().codex().replace((codex, asked.clone()));
        was.map(|(_, answer)| answer) != Some(asked)
    }

    /// Codex's models as last asked, or the built-in names with why not: [`adapters::codex_models`]
    /// over what [`Self::codex_models_asked`] holds, so nothing here starts a process.
    pub(crate) fn codex_models_held(&self, codex: Option<&str>) -> (Vec<HarnessModel>, Option<String>) {
        adapters::codex_models(codex, |at| match &*self.models_held().codex() {
            Some((asked_of, answer)) if asked_of == at => answer.clone(),
            _ => Err(CODEX_NOT_ASKED.to_string()),
        })
    }

    /// The models as served: the rows with their switches, the ones switched on, and whether
    /// the harness was read. `default` and `session` are the settings' as they stand.
    pub fn models_now(&self) -> ModelChoices {
        let now = self.machine_settings().now();
        let on = now.models();
        let (rows, read) = match self.models_held().answer().clone() {
            Some(Ok(rows)) => {
                let rows: Vec<OfferedModel> = rows
                    .into_iter()
                    .map(|row| OfferedModel { on: on.contains(&row.name), ..row })
                    .collect();
                (rows, ModelsRead::Read)
            }
            asked => {
                let why = match asked {
                    Some(Err(why)) => why,
                    _ => NOT_ASKED.to_string(),
                };
                (self.built_in_rows(&on), ModelsRead::NotRead { why })
            }
        };
        let (default, session) = (self.default_model(), self.session_model());
        let mut models: Vec<String> = match read {
            // A roster that names a model the harness no longer offers is not a list of models to pick from.
            ModelsRead::Read => rows.iter().filter(|row| row.on).map(|row| row.name.clone()).collect(),
            ModelsRead::NotRead { .. } => on,
        };
        for named in [&default, &session] {
            if !models.contains(named) {
                models.push(named.clone());
            }
        }
        let runs_on = self.harnesses_now(&rows, &read);
        ModelChoices { models, default, session, offered: rows, read, runs_on, ..self.models().clone() }
    }

    /// Every harness a Job may run on, each with the models it takes: the agent CLI's as
    /// `offered` has them, and Codex's as its proxy listed them or [`adapters::codex_models`] reads them.
    fn harnesses_now(&self, offered: &[OfferedModel], read: &ModelsRead) -> Vec<HarnessChoice> {
        self.codex_probed();
        let processes = self.hosts().processes();
        let default = processes.default_harness();
        HostedHarness::ALL
            .into_iter()
            .map(|harness| {
                let (models, read) = match harness {
                    HostedHarness::AgentCli => (offered.to_vec(), read.clone()),
                    HostedHarness::Codex => {
                        let codex = processes.codex_path().filter(|_| processes.installed(harness));
                        // Signed in through a proxy, the models are the ones it listed: `crate::harness_setup`.
                        let (models, why) = match self.harness_setup().proxy_models() {
                            Some(listed) if codex.is_some() => (listed.into_iter().map(|name| HarnessModel { name, display: String::new(), version: String::new(), description: String::new(), efforts: Vec::new() }).collect(), None),
                            _ => self.codex_models_held(codex.as_deref()),
                        };
                        let models = models
                            .into_iter()
                            .map(|model| OfferedModel {
                                name: model.name,
                                display: model.display,
                                version: model.version,
                                description: model.description,
                                efforts: model.efforts,
                                on: true,
                            })
                            .collect();
                        (models, why.map_or(ModelsRead::Read, |why| ModelsRead::NotRead { why }))
                    }
                };
                HarnessChoice { name: harness.name().to_string(), installed: processes.installed(harness), default: harness == default, models, read }
            })
            .collect()
    }

    /// The built-in names, bare, each switched on or off by the roster in force.
    fn built_in_rows(&self, on: &[String]) -> Vec<OfferedModel> {
        let now = self.machine_settings().now();
        let shipped = config::settings::entry(keys::MODELS_ROSTER.name())
            .map(|found| keys::List::read(&now.default_of(found)))
            .unwrap_or_default();
        let mut names = shipped;
        for named in on {
            if !names.contains(named) {
                names.push(named.clone());
            }
        }
        names
            .into_iter()
            .map(|name| OfferedModel {
                on: on.contains(&name),
                name,
                display: String::new(),
                version: String::new(),
                description: String::new(),
                efforts: Vec::new(),
            })
            .collect()
    }

    /// The names a Job, a definition or a proposal may name: those switched on.
    pub fn models_on(&self) -> Vec<String> {
        self.models_now().models
    }
}

/// Look for an update of the harness each `every`, and read its models again after one.
pub fn keep_reading_models(fleet: Arc<Fleet>, every: Duration) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(every);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            fleet.models_asked_after_an_update().await;
        }
    })
}

/// The models the proposer may pick: `held` kept to the ones `allowed` names. A narrowing that
/// leaves nothing is no narrowing, so the proposer is never left with no model to name.
pub fn proposer_choices(held: Vec<String>, allowed: &[String]) -> Vec<String> {
    let narrowed: Vec<String> = held.iter().filter(|name| allowed.contains(name)).cloned().collect();
    if narrowed.is_empty() { held } else { narrowed }
}
