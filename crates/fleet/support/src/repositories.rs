//! One Fleet serving several repositories: adding one by folder, every
//! Manifest listed, a Job created in each against its own Checks, and a restart
//! that reconciles both.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use axum::http::StatusCode;
use ipc::{ManifestSummary, RepositoryList, RepositoryScan, RunId, WireError};
use testkit::{FakeHarness, FakeWorkProduct};

use fleet::daemon::Fleet;
use fleet::repositories::{
    Catalogued, Located, Locating, NotLocated, SavedWorkflow, SetUp, WorkflowNotRemoved, WorkflowNotSaved,
};
use crate::daemon::fitted_with;
use crate::daemon::manifest;
use crate::daemon::one;
use crate::http::call;
use fleet::test_support::tmp::TempDir;

pub type Fixture = Fleet;

/// The id the second repository's `armada.yml` declares.
pub const SECOND: &str = "01SECONDMANIFEST";
/// The id the fixture's own `armada.yml` declares.
pub const FIRST: &str = "01FIXTUREMANIFEST";

/// Folders a case planted, read the way the composition root would read them.
#[derive(Default)]
pub struct Planted {
    pub folders: Mutex<BTreeMap<PathBuf, Located>>,
    pub served: Mutex<Vec<String>>,
    /// What the next save answers, and every save asked for.
    pub saving: Mutex<Option<Result<SavedWorkflow, WorkflowNotSaved>>>,
    pub saves: Mutex<Vec<ipc::SaveWorkflow>>,
    /// What each check answers in turn, `Ok` once they run out, and every check asked for.
    pub checking: Mutex<std::collections::VecDeque<Result<(), WorkflowNotSaved>>>,
    pub checks: Mutex<Vec<ipc::SaveWorkflow>>,
    /// What the next removal answers, and every removal asked for: the scope and the id.
    pub removing: Mutex<Option<Result<String, WorkflowNotRemoved>>>,
    pub removals: Mutex<Vec<(ipc::WorkflowScope, String)>>,
    /// What the folders read as when Fleet reads them again, and the projects each read was handed.
    pub reading: Mutex<Option<Catalogued>>,
    /// What each read after that answers, in turn, once `reading` is taken: a publish reads before its stale check and again after the save.
    pub reading_next: Mutex<std::collections::VecDeque<Catalogued>>,
    pub read_for: Mutex<Vec<Vec<String>>>,
    /// Folders in no git repository, until one is started there.
    pub in_none: Mutex<Vec<PathBuf>>,
    /// Every folder Fleet asked the composition root to start a repository in.
    pub started: Mutex<Vec<PathBuf>>,
    /// The watch recipe files every repository reads as holding.
    pub recipes: Mutex<Vec<config::WatchRecipeWritten>>,
    /// Where this machine's own recipes are written, where a test gives one.
    pub machine_watches: Mutex<Option<PathBuf>>,
    /// Every `owner/name` Fleet asked the composition root to make a link stub for.
    pub linking: Mutex<Vec<String>>,
}

impl Planted {
    pub fn nothing() -> Planted {
        Planted::default()
    }

    pub fn with(self, folder: impl Into<PathBuf>, located: Located) -> Planted {
        self.plant(folder, located);
        self
    }

    /// A folder in no git repository, which Fleet may start one in.
    pub fn in_no_repository(&self, folder: impl Into<PathBuf>) {
        self.in_none
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(folder.into());
    }

    /// Every folder a repository was started in, in order.
    pub fn started(&self) -> Vec<PathBuf> {
        self.started
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// What a folder reads as from now on — an `armada.yml` Write just put down.
    pub fn plant(&self, folder: impl Into<PathBuf>, located: Located) {
        self.folders
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(folder.into(), located);
    }

    /// What the next save answers. Nothing is written: what a save checks and
    /// writes is the composition root's, tested there against real files.
    pub fn will_save(&self, answer: Result<SavedWorkflow, WorkflowNotSaved>) {
        *self.saving.lock().unwrap_or_else(PoisonError::into_inner) = Some(answer);
    }

    /// What the next removal answers. Nothing is deleted: what a removal deletes is the composition
    /// root's, tested there against real files.
    pub fn will_remove(&self, answer: Result<String, WorkflowNotRemoved>) {
        *self.removing.lock().unwrap_or_else(PoisonError::into_inner) = Some(answer);
    }

    /// Every removal Fleet asked the composition root to make.
    pub fn removals(&self) -> Vec<(ipc::WorkflowScope, String)> {
        self.removals.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// What the next checks answer, one each.
    pub fn will_check(&self, answers: Vec<Result<(), WorkflowNotSaved>>) {
        *self.checking.lock().unwrap_or_else(PoisonError::into_inner) = answers.into();
    }

    /// Every check Fleet asked the composition root to make.
    pub fn checks(&self) -> Vec<ipc::SaveWorkflow> {
        self.checks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The watch recipe files every repository reads as holding from now on.
    pub fn will_offer_recipes(&self, recipes: Vec<config::WatchRecipeWritten>) {
        *self.recipes.lock().unwrap_or_else(PoisonError::into_inner) = recipes;
    }

    /// This machine's recipes are kept in `folder` from now on, and read from it with the ones
    /// offered.
    pub fn keeps_machine_recipes_in(&self, folder: PathBuf) {
        *self.machine_watches.lock().unwrap_or_else(PoisonError::into_inner) = Some(folder);
    }

    /// What the folders read as from now on.
    pub fn will_read(&self, read: Catalogued) {
        *self.reading.lock().unwrap_or_else(PoisonError::into_inner) = Some(read);
    }

    /// What the read after the next one answers, and each after that in turn. A read that has been given nothing answers nothing.
    pub fn will_read_next(&self, read: Catalogued) {
        self.reading_next.lock().unwrap_or_else(PoisonError::into_inner).push_back(read);
    }

    /// The projects each read of the folders was handed, in order: those that hold the repository read.
    pub fn read_for(&self) -> Vec<Vec<String>> {
        self.read_for.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Every save Fleet asked the composition root to make.
    pub fn saves(&self) -> Vec<ipc::SaveWorkflow> {
        self.saves
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Every root Fleet said it now serves, in order.
    pub fn served(&self) -> Vec<String> {
        self.served
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl Locating for Planted {
    fn linked(&self, owner: &str, name: &str) -> Result<Located, NotLocated> {
        self.linking.lock().unwrap_or_else(PoisonError::into_inner).push(format!("{owner}/{name}"));
        Ok(Located {
            root: format!("/linked/{owner}/{name}"),
            records_root: format!("/linked-records/{owner}/{name}"),
            set_up: None,
        })
    }

    fn watch_recipes(&self, _root: &Path, _base: Option<&str>) -> Vec<config::WatchRecipeWritten> {
        self.machine_watch_recipes()
    }

    fn machine_watch_recipes(&self) -> Vec<config::WatchRecipeWritten> {
        let mut written = self.recipes.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some(folder) = self.machine_watch_folder() {
            let mut files: Vec<PathBuf> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
            files.sort();
            for path in files.into_iter().filter(|path| path.extension().is_some_and(|ext| ext == "yml")) {
                if let Ok(text) = std::fs::read_to_string(&path) {
                    written.push(config::WatchRecipeWritten::on_machine(path, text));
                }
            }
        }
        written
    }

    fn machine_watch_folder(&self) -> Option<PathBuf> {
        self.machine_watches.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn started(&self, folder: &Path) -> Result<(), NotLocated> {
        self.started
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(folder.to_path_buf());
        let root = folder.to_string_lossy().to_string();
        self.plant(
            folder,
            Located {
                records_root: format!("{root}-records"),
                root,
                set_up: None,
            },
        );
        Ok(())
    }

    fn located(&self, folder: &Path) -> Result<Located, NotLocated> {
        let in_none = self.in_none.lock().unwrap_or_else(PoisonError::into_inner);
        if in_none.iter().any(|one| one == folder) && self.started().iter().all(|one| one != folder) {
            return Err(NotLocated::InNoRepository {
                folder: folder.display().to_string(),
            });
        }
        drop(in_none);
        let folders = self.folders.lock().unwrap_or_else(PoisonError::into_inner);
        folders
            .get(folder)
            .cloned()
            .ok_or_else(|| NotLocated::NotARepository {
                folder: folder.display().to_string(),
                why: String::from("nothing is planted there"),
            })
    }

    fn save_workflow(
        &self,
        _root: &Path,
        _manifest: &config::Manifest,
        asked: &ipc::SaveWorkflow,
    ) -> Result<SavedWorkflow, WorkflowNotSaved> {
        self.saves
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(asked.clone());
        self.saving
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .expect("a case that saves says what the save answers")
    }

    fn remove_workflow(
        &self,
        _root: &Path,
        scope: &ipc::WorkflowScope,
        id: &str,
    ) -> Result<String, WorkflowNotRemoved> {
        self.removals.lock().unwrap_or_else(PoisonError::into_inner).push((scope.clone(), id.to_string()));
        self.removing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .expect("a case that removes says what the removal answers")
    }

    fn remove_workflow_file(
        &self,
        _root: &Path,
        scope: &ipc::WorkflowScope,
        file: &Path,
    ) -> Result<String, WorkflowNotRemoved> {
        self.removals.lock().unwrap_or_else(PoisonError::into_inner).push((scope.clone(), file.display().to_string()));
        self.removing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .expect("a case that removes says what the removal answers")
    }

    fn check_workflow(
        &self,
        _root: &Path,
        _manifest: &config::Manifest,
        asked: &ipc::SaveWorkflow,
    ) -> Result<(), WorkflowNotSaved> {
        self.checks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(asked.clone());
        self.checking
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front()
            .unwrap_or(Ok(()))
    }

    fn workflows(
        &self,
        _root: &Path,
        _manifest: &config::Manifest,
        _workspaces: &[config::Manifest],
        projects: &[core_model::ScopeId],
    ) -> Catalogued {
        self.read_for
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(projects.iter().map(|project| project.as_str().to_string()).collect());
        let next = self.reading.lock().unwrap_or_else(PoisonError::into_inner).take();
        next.or_else(|| self.reading_next.lock().unwrap_or_else(PoisonError::into_inner).pop_front()).unwrap_or_default()
    }

    fn serving(&self, root: &str) {
        self.served
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(root.to_string());
    }
}

/// A second checkout under `home`, whose Manifest declares a Check the fixture's
/// does not, and whose own `fixture-workflow` gates on every Check it declares.
pub fn second_repository(home: &TempDir) -> Located {
    let root = home.path().join("second");
    std::fs::create_dir_all(&root).expect("a second checkout");
    let text = format!("version: 1\nid: {SECOND}\nchecks:\n  deliver:\n    run: go test ./...\n");
    let manifest = config::Manifest::parse(&root.join("armada.yml"), &text)
        .expect("the second Manifest loads");
    let def = config::WorkflowDef::parse(
        Path::new("second.yml"),
        "version: 1\nworkflow_id: fixture-workflow\nname: fixture\nsteps:\n  \
         - id: implement\n    label: \"Implement\"\n    evidence: {submitted: {type: diff}}\n    \
         mechanical_checks:\n      - type: every_manifest_check\n    delivers: false\n    \
         advance_gate: auto\n",
        &config::Roster::offering_nothing(),
    )
    .expect("the second workflow parses");
    let workflow = config::ResolvedWorkflow::resolve(&def, &manifest).expect("and resolves there");
    let left = ipc::LeftOutWorkflow {
        id: None,
        source: String::from("kit"),
        file: String::from("/kit/workflows/broken.yml"),
        said: String::from("a Kit definition that does not resolve here"),
        instead: None,
        ..Default::default()
    };
    let set_up = SetUp::of(manifest, one(workflow)).leaving_out(vec![left]);
    folder_at(home, "second", Some(set_up))
}

pub fn folder_at(home: &TempDir, name: &str, set_up: Option<SetUp>) -> Located {
    Located {
        root: home.path().join(name).to_string_lossy().to_string(),
        records_root: home
            .path()
            .join(format!("{name}-records"))
            .to_string_lossy()
            .to_string(),
        set_up,
    }
}

pub fn a_fleet_reading(home: &TempDir, planted: &Arc<Planted>) -> Fixture {
    let mut fittings = fitted_with(
        home,
        FakeWorkProduct::untouched(),
        FakeHarness::that_listens(),
    );
    fittings.locating = Arc::clone(planted) as Arc<dyn Locating>;
    Fleet::assembled(fittings)
}

pub fn served(fleet: &Arc<Fixture>) -> axum::Router {
    api::router(api::Served::sharing(
        Arc::clone(fleet),
        RunId::carried("01RUN"),
        fleet.events(),
    ))
}

pub fn body_of(path: &str) -> String {
    format!(r#"{{"path":"{path}"}}"#)
}

pub fn code(body: &[u8]) -> String {
    let refused: WireError = ipc::decode("a refusal", body).expect("a WireError");
    refused.code
}

pub fn link_body(owner: &str, name: &str) -> String {
    format!(r#"{{"owner":"{owner}","name":"{name}"}}"#)
}
