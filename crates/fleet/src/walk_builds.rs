//! A native walk built from the Job's own commit, so the screen he is asked about is the one the
//! Job made. `docs/concepts/session/showing-a-window.md`, *A native walk*.
//!
//! **What a build runs is the repository's own `walks:`** (`config::Walks`), read from the Manifest
//! Fleet serves it under: the native Bridge is one declaration of it, and another repository's app
//! is built, listed, opened and pictured the same way.
//!
//! **One warm tree per Job**, a detached `git worktree` under Fleet's support folder checked out
//! at each of that Job's commits in turn, so a build compiles only what the Job changed since its
//! last. The folder `walks.seed` names is first cloned from the preview
//! checkout's so the first build compiles the Job's crates and not the world's. **One build at a time across
//! Fleet**, in a queue that keeps one ask for each Job and address: a newer commit replaces a queued
//! older one. The compilers carry the Job's `ARMADA_SESSION`, so a loaded machine holds them in the
//! turns `crate::build_turns` takes.
//!
//! **Each build's binary is copied out to `bins/<commit>`**, the last `limits.walkBuildsKept` of a repository, so a
//! walk that is running is never written over by the next build.
//!
//! **A build is played before it is Ready** (`crate::walk_plays`): every walk of the row, the one
//! shown and each take's, through the repository's `walks.shots`, under the build's env and turns. A
//! walk that does not play fails the row as a failed build does. An app that declares no `shots` is
//! not played, and its walks are Ready once built and listed.
//!
//! **The row carries where it stands** (`ipc::WalkBuild`). Building and Failed ask him nothing,
//! and a Failed one is told to the Job, never to him.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use adapters::leasing::Holder;
use config::settings as keys;
use config::Walks;
use ipc::{SessionRow, WalkBuild, WalkBuildState};

use crate::approved_looks::tail_of;
use crate::daemon::Fleet;
use crate::walk_plays::{after_plays, failed_told, Pictures, Play, Stopped};

/// Under Fleet's support folder: `<repository key>/trees/<job>` and `<repository key>/bins/<commit>`.
pub const DIR: &str = "walk-builds";

/// How many builds of a repository are kept, and how many Jobs' trees, as `limits.walkBuildsKept` ships
/// it. A test reads it here; Fleet reads the setting.
#[cfg(any(test, feature = "test-support"))]
const KEPT: usize = 3;

/// What a repository with no `walks:` is told: one sentence, naming the field.
pub const NO_WALKS: &str = "a native walk needs `walks:` in this repository's armada.yml, and it declares none";

/// Where one repository's walk builds are kept.
fn root_of(home: &str, key: &str) -> PathBuf {
    crate::runtime::support_dir(home).join(DIR).join(key)
}

/// The file name a build's program is kept under: the one `walks.binary` ends in.
fn kept_name(walks: &Walks) -> &str {
    Path::new(walks.binary()).file_name().and_then(|name| name.to_str()).unwrap_or("walk")
}

/// The binary of `commit`'s build, where it is kept.
pub fn binary_of(home: &str, key: &str, commit: &str, walks: &Walks) -> PathBuf {
    root_of(home, key).join("bins").join(commit).join(kept_name(walks))
}

/// A declared command as the words to run, **split first and filled after**, so a value holding a
/// space is still one word. Each `${name}` in `given` is replaced by its value.
pub fn words_of(command: &str, given: &[(&str, &str)]) -> Result<Vec<String>, String> {
    let (program, args) = checks_runner::split(command).ok_or_else(|| "a command in `walks:` of armada.yml is empty".to_string())?;
    let fill = |word: String| given.iter().fold(word, |word, (name, value)| word.replace(&format!("${{{name}}}"), value));
    Ok(std::iter::once(program).chain(args).map(fill).collect())
}

/// A repository's name for a folder: its Manifest's id, with anything a path would read as more kept out.
pub fn key_of(manifest: &str) -> String {
    manifest.chars().map(|one| if one.is_ascii_alphanumeric() || one == '-' || one == '_' { one } else { '_' }).collect()
}

/// Named apps keep their build trees, binaries and screenshots in their own cache.
fn target_key(manifest: &str, target: Option<&str>) -> String {
    let base = key_of(manifest);
    match target {
        Some(target) => format!("{base}/targets/{target}"),
        None => base,
    }
}

/// Where a Job's commit is, and where its repository's builds are kept.
#[derive(Clone, Debug)]
pub struct Place {
    pub key: String,
    /// The Job's slot: git runs there, so the tree is a worktree of the Job's own repository.
    pub slot: PathBuf,
    /// The checkout whose `walks.seed` folder seeds a new tree's.
    pub preview: PathBuf,
    /// How this repository's walks are built, as its Manifest declares them.
    pub walks: Walks,
}

/// One build asked for: the Job's walk at one commit.
#[derive(Clone, Debug)]
pub struct Ask {
    pub session: String,
    pub url: String,
    pub commit: String,
    pub place: Place,
    /// Set where no row waits on the build: `crate::approved_looks_checking`.
    pub answer: Option<crate::approved_looks_checking::Answer>,
}

#[derive(Default)]
struct Queue {
    waiting: Vec<Ask>,
    running: Option<Ask>,
    /// What a Job is owed telling, where it could not be told as it happened.
    owed: Vec<(String, String, ipc::Notice)>,
}

/// Every walk build Fleet owes and the one it is making. Never written down: **a Fleet that starts
/// asks again for every Building row of a live Job** on its first look, so a restart mid-build never
/// leaves a walk reading Building with nothing building it.
pub struct WalkBuilds {
    queue: Mutex<Queue>,
    resumed: std::sync::atomic::AtomicBool,
}

impl Default for WalkBuilds {
    fn default() -> WalkBuilds {
        WalkBuilds { queue: Mutex::default(), resumed: std::sync::atomic::AtomicBool::new(false) }
    }
}

impl WalkBuilds {
    /// Ask for a build. **A newer commit of the same Job and address replaces one waiting**, and the
    /// one running is left to end: its row is no longer the commit wanted, so its result is dropped.
    pub fn asked(&self, ask: Ask) {
        let mut queue = self.queue.lock().expect("not poisoned");
        queue.waiting.retain(|one| !one.replaced_by(&ask));
        let running = queue.running.as_ref().is_some_and(|one| one.replaced_by(&ask) && one.commit == ask.commit);
        if !running {
            queue.waiting.push(ask);
        }
    }

    /// The next to build, once none is.
    fn next(&self) -> Option<Ask> {
        let mut queue = self.queue.lock().expect("not poisoned");
        if queue.running.is_some() || queue.waiting.is_empty() {
            return None;
        }
        let ask = queue.waiting.remove(0);
        queue.running = Some(ask.clone());
        Some(ask)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn next_for_test(&self) -> Option<Ask> {
        self.next()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn done_for_test(&self) {
        self.done();
    }

    fn done(&self) {
        self.queue.lock().expect("not poisoned").running = None;
    }

    /// A Job to tell at the next look, for a failure found where Fleet holds no `Arc` of itself.
    pub fn owed(&self, session: &str, text: String, notice: ipc::Notice) {
        self.queue.lock().expect("not poisoned").owed.push((session.to_string(), text, notice));
    }

    fn owed_taken(&self) -> Vec<(String, String, ipc::Notice)> {
        std::mem::take(&mut self.queue.lock().expect("not poisoned").owed)
    }

    /// Whether this Job and address has a build waiting or running.
    #[cfg(any(test, feature = "test-support"))]
    pub fn busy(&self) -> bool {
        let queue = self.queue.lock().expect("not poisoned");
        queue.running.is_some() || !queue.waiting.is_empty()
    }
}

/// `git <args>` in `at`, at utility priority; its trimmed output, or what it said where it failed.
pub(crate) fn git(at: &Path, args: &[&str]) -> Result<String, String> {
    let done = checks_runner::Priority::Low
        .spawning("git")
        .args(args)
        .current_dir(at)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|why| format!("git could not run: {why}"))?;
    if done.status.success() {
        return Ok(String::from_utf8_lossy(&done.stdout).trim().to_string());
    }
    Err(format!("git {} said: {}", args.join(" "), String::from_utf8_lossy(&done.stderr).trim()))
}

/// The commit a slot stands on.
pub fn head_of(slot: &Path) -> Result<String, String> {
    git(slot, &["rev-parse", "HEAD"])
}

/// Whether `slot`'s HEAD names every one of `names`, as a quoted string where `quoted`, else as a word.
fn holds_all(slot: &Path, names: &[String], quoted: bool) -> bool {
    names.iter().all(|name| {
        let (mode, pattern) = if quoted { ("-F", format!("\"{name}\"")) } else { ("-w", name.clone()) };
        git(slot, &["grep", "-q", mode, "-F", "-e", &pattern, "HEAD"]).is_ok()
    })
}

/// When the files that name `names` in `slot`'s HEAD were last committed to, in seconds.
fn last_touched(slot: &Path, names: &[String]) -> u64 {
    let mut files: Vec<String> = Vec::new();
    for name in names {
        let found = git(slot, &["grep", "-l", "-w", "-F", "-e", name, "HEAD"]).unwrap_or_default();
        files.extend(found.lines().filter_map(|line| line.strip_prefix("HEAD:")).map(str::to_string));
    }
    if files.is_empty() {
        return 0;
    }
    files.sort();
    files.dedup();
    let mut args = vec!["log", "-1", "--format=%ct", "HEAD", "--"];
    args.extend(files.iter().map(String::as_str));
    git(slot, &args).ok().and_then(|said| said.trim().parse().ok()).unwrap_or(0)
}

/// Of the Job's `slots`, lease slot first, the one that holds the walk: **those naming every walk as a
/// quoted string, which is how a walk is registered**, else those naming it at all, as a comment or a
/// document does. Of those, the one whose files naming the walk were committed to last, the earlier slot
/// where they tie. A comment naming `native-job-doc` made the slot of another branch hold it on 5 Dec 2026,
/// and the walk was built from that branch; a walk in every slot was built from the Job's first slot after
/// a new step was committed in another.
fn newest_holder(slots: Vec<PathBuf>, names: &[String]) -> Option<PathBuf> {
    let mut holding: Vec<PathBuf> = slots.iter().filter(|slot| holds_all(slot, names, true)).cloned().collect();
    if holding.is_empty() {
        holding = slots.into_iter().filter(|slot| holds_all(slot, names, false)).collect();
    }
    let mut newest: Option<(u64, PathBuf)> = None;
    for slot in holding {
        let at = last_touched(&slot, names);
        if newest.as_ref().is_none_or(|(was, _)| at > *was) {
            newest = Some((at, slot));
        }
    }
    newest.map(|(_, slot)| slot)
}

/// The Job's own tree at `commit`, made as a worktree the first time. **One tree per Job**, the
/// `kept` used last: one tree shared by every Job compiled the whole difference between two Jobs'
/// branches, 25 minutes of CPU on 28 Nov 2026, where a Job's next commit in its own tree took 17
/// seconds to 6 minutes. **A new tree's `walks.seed` folder is an APFS clone of the preview
/// checkout's**, where it has one: a clone costs no copying, and what it holds is not built again.
/// It is never shared between trees: cargo fingerprints a workspace crate by its path within the
/// workspace and its files' times, so a target shared by two trees took one Job's crate as built
/// for the other's (measured 1 Dec 2026).
fn tree_at(root: &Path, place: &Place, job: &str, commit: &str, kept: usize, held: &HashSet<String>) -> Result<PathBuf, String> {
    let trees = root.join("trees");
    let tree = trees.join(key_of(job));
    if tree.join(".git").exists() {
        git(&tree, &["checkout", "--detach", "--force", "--quiet", commit])?;
        // Its age is when it was used last, which is what pruning reads.
        let _ = std::fs::File::open(&tree).and_then(|dir| dir.set_modified(std::time::SystemTime::now()));
        return Ok(tree);
    }
    std::fs::create_dir_all(&trees).map_err(|why| format!("{} could not be made: {why}", trees.display()))?;
    let _ = std::fs::remove_dir_all(&tree);
    // The tree every Job shared, before each had its own.
    let _ = std::fs::remove_dir_all(root.join("tree"));
    pruned(&trees, &key_of(job), kept, held);
    let made = tree.display().to_string();
    git(&place.slot, &["worktree", "prune"])?;
    git(&place.slot, &["worktree", "add", "--detach", "--force", &made, commit])?;
    let Some(folder) = place.walks.seed() else { return Ok(tree) };
    let seed = place.preview.join(folder);
    let into = tree.join(folder);
    if seed.is_dir() && !into.exists() {
        // A volume that cannot clone leaves the tree to build cold, which is slow and not wrong.
        let _ = std::fs::create_dir_all(into.parent().expect("inside the tree"));
        // macOS clones with `-c`; GNU cp, as on CI, clones where it can with `--reflink=auto`.
        let clone = if cfg!(target_os = "macos") { "-c" } else { "--reflink=auto" };
        let _ = checks_runner::Priority::Low.spawning("cp").args([clone, "-R"]).arg(&seed).arg(&into).status();
    }
    Ok(tree)
}

/// [`tree_at`] for a test of it.
#[cfg(any(test, feature = "test-support"))]
pub fn tree_at_for_test(root: &Path, place: &Place, job: &str, commit: &str) -> Result<PathBuf, String> {
    tree_at(root, place, job, commit, KEPT, &HashSet::new())
}

/// [`pruned`] for a test of it.
#[cfg(any(test, feature = "test-support"))]
pub fn pruned_for_test(bins: &Path, just: &str, held: &[&str]) {
    pruned(bins, just, KEPT, &held.iter().map(|one| one.to_string()).collect());
}

/// How many builds and trees are kept, and how long one build may take, as the settings say them:
/// `limits.walkBuildsKept` and `timeouts.walkBuildMinutes`.
pub fn limits(settings: &config::settings::Resolved) -> (usize, Duration) {
    let kept = usize::try_from(settings.get(keys::WALK_BUILDS_KEPT)).unwrap_or(1);
    let budget = Duration::from_secs(60 * u64::try_from(settings.get(keys::WALK_BUILD_MINUTES)).unwrap_or(0));
    (kept, budget)
}

/// Keep the newest `kept` builds or trees of a repository, and `just` and every one `held` names whatever its age.
/// **`held` is what an open walk still points at**: on 30 Nov 2026 three other Jobs' walks built after his and his
/// walk's build was deleted before he opened it, twice.
pub fn pruned(bins: &Path, just: &str, kept: usize, held: &HashSet<String>) {
    let Ok(read) = std::fs::read_dir(bins) else { return };
    let mut made: Vec<(std::time::SystemTime, PathBuf)> = read
        .filter_map(Result::ok)
        .filter(|one| one.file_name() != just && !held.contains(one.file_name().to_string_lossy().as_ref()))
        .filter_map(|one| Some((one.metadata().ok()?.modified().ok()?, one.path())))
        .collect();
    made.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in made.into_iter().skip(kept.saturating_sub(1)) {
        let _ = std::fs::remove_dir_all(path);
    }
}

/// The walks a row on `url` with `takes` plays: the walk shown, then each take's.
pub fn walk_names(url: &str, takes: &[ipc::WindowTake]) -> Vec<String> {
    std::iter::once(url).chain(takes.iter().map(|take| take.url.as_str())).filter_map(crate::native_walks::walk_name).map(str::to_string).collect()
}

/// Each take's name paired with its walk, as `native_walks` pairs them for the bar's takes dropdown.
fn takes_of(takes: &[ipc::WindowTake]) -> Vec<(String, String)> {
    takes.iter().filter_map(|take| crate::native_walks::walk_name(&take.url).map(|walk| (take.name.clone(), walk.to_string()))).collect()
}

impl Fleet {
    /// Where the Job's commit is and where its repository's builds are kept, or why it has none:
    /// **committed work only**, so a Job that holds no slot has no commit of its own. **The commit is
    /// of the slot that holds the walk**: of the Job's slots, the one whose HEAD registers every one of
    /// `names` and was last committed to where it does (`newest_holder`), else its first, whose build
    /// then says the walk is missing. A Job held two slots on 4 Dec 2026 and its walk was built twice
    /// from the one without it.
    pub async fn walk_place(&self, session: &str, names: &[String]) -> Result<(Place, String), String> {
        let (_, hosting) = self.session_and_hosting(session).await.map_err(|_| "Fleet hosts no such Job".to_string())?;
        let served = self
            .repositories()
            .serving(&hosting.manifest_id)
            .ok_or_else(|| "this Job's repository is not served, so there is nothing to build it from".to_string())?;
        // The pool's lease is the Job's slot where the ledger has not caught up: a Codex Job between
        // turns has no process for Fleet to adopt the slot through (armada-nbki, 7 Dec 2026).
        let Some(lease) = hosting.lease_slot.or_else(|| crate::slot_holders::slots_of(&served, session).into_iter().next()) else {
            return Err("this Job holds no slot, so it has no commit of its own to build: write and commit its change in a slot first".to_string());
        };
        let name = names.first().map_or("", String::as_str);
        let (target, walks) = served.manifest().walk_recipe(name).ok_or_else(|| NO_WALKS.to_string())?;
        let key = target_key(&hosting.manifest_id, target);
        let walks = walks.clone();
        let first = PathBuf::from(adapter_traits::slot_path(served.root(), lease));
        let others: Vec<PathBuf> = crate::slot_holders::slots_of(&served, session)
            .into_iter()
            .filter(|slot| *slot != lease)
            .map(|slot| PathBuf::from(adapter_traits::slot_path(served.root(), slot)))
            .collect();
        let names = names.to_vec();
        let (slot, commit) = tokio::task::spawn_blocking(move || {
            let slot = if others.is_empty() { first } else { newest_holder(std::iter::once(first.clone()).chain(others).collect(), &names).unwrap_or(first) };
            head_of(&slot).map(|commit| (slot, commit))
        })
        .await
        .map_err(|why| why.to_string())??;
        let preview = Path::new(served.root()).join(".armada/preview");
        Ok((Place { key, slot, preview, walks }, commit))
    }

    /// The selected recipe and its cache key. The default key preserves existing builds.
    pub fn walks_declared(&self, manifest_id: &str, name: &str) -> Option<(String, Walks)> {
        let served = self.repositories().serving(manifest_id)?;
        let (target, walks) = served.manifest().walk_recipe(name)?;
        Some((target_key(manifest_id, target), walks.clone()))
    }

    pub async fn walks_refused(&self, session: &str, names: &[String], takes: bool) -> Option<&'static str> {
        let (_, hosting) = self.session_and_hosting(session).await.ok()?;
        let served = self.repositories().serving(&hosting.manifest_id)?;
        let manifest = served.manifest();
        let (target, walks) = match names.first().and_then(|name| manifest.walk_recipe(name)) {
            Some(recipe) => recipe,
            None => return Some(NO_WALKS),
        };
        if names.iter().skip(1).any(|name| manifest.walk_recipe(name).map(|(other, _)| other) != Some(target)) {
            return Some("all takes of a native walk must use the same app");
        }
        if takes && walks.take().is_none() {
            return Some("this app's recipe declares no walks.take, so its native walks have no takes");
        }
        None
    }

    /// The build to write on a walk's row now, and the ask that makes it, **to queue once the row
    /// is out**: a build that ends before its row exists finds no walk wanting it.
    pub async fn walk_build_wanted(&self, session: &str, url: &str, names: &[String]) -> (WalkBuild, Option<Ask>) {
        match self.walk_place(session, names).await {
            Ok((place, commit)) => {
                // His build is linked in as the build of `commit`, so the ask builds nothing and only plays the walk.
                let his = self.walk_in_his_build(&place, &commit, url).await;
                if his && place.walks.shots().is_none() {
                    return (WalkBuild { state: WalkBuildState::Ready, commit, at: self.instant(), why: None, shots: Vec::new(), take_shots: Vec::new(), noted: None }, None);
                }
                let build = WalkBuild { state: WalkBuildState::Building, commit: commit.clone(), at: self.instant(), why: None, shots: Vec::new(), take_shots: Vec::new(), noted: None };
                (build, Some(Ask { session: session.to_string(), url: url.to_string(), commit, place, answer: None }))
            }
            Err(why) => {
                let text = format!("Your native walk {url} cannot be built: {why}. The person is not asked about it until it builds.");
                self.walk_builds().owed(session, text, ipc::Notice::WalkFailed);
                (WalkBuild { state: WalkBuildState::Failed, commit: String::new(), at: self.instant(), why: Some(why), shots: Vec::new(), take_shots: Vec::new(), noted: None }, None)
            }
        }
    }

    /// **Nothing to build where the build he runs already holds `commit` and plays the walk**: its
    /// binary is linked in as the build of `commit`, so the ask finds it kept and only plays the walk
    /// before it is Ready. Only Armada's own commits are under his build, so another repository's walk
    /// is always built.
    async fn walk_in_his_build(&self, place: &Place, commit: &str, url: &str) -> bool {
        let Some(name) = crate::native_walks::walk_name(url) else { return false };
        // The running build's retained walk binary belongs to the default recipe.
        if place.key.contains('/') {
            return false;
        }
        if !self.build_holds(self.preview_build().as_ref(), "", commit) {
            return false;
        }
        let home = self.host().home.clone();
        let his = crate::native_walks::running_build(&home).join(crate::native_walks::APP);
        if !crate::native_walks::walks_listed(&place.walks, &his).await.is_ok_and(|known| known.iter().any(|one| one == name)) {
            return false;
        }
        let kept = binary_of(&home, &place.key, commit, &place.walks);
        if kept.is_file() {
            return true;
        }
        let linked = kept.parent().map(std::fs::create_dir_all).transpose().and_then(|_| std::fs::hard_link(&his, &kept).or_else(|_| std::fs::copy(&his, &kept).map(|_| ())));
        linked.is_ok()
    }

    /// The newest open native walk row on `url`, with the build it carries.
    pub async fn walk_row_of(&self, session: &str, url: &str) -> Option<(SessionRow, Vec<String>)> {
        let rows = self.rows_of(session).await.ok()?;
        let row = rows.into_iter().rev().find(|row| matches!(row, SessionRow::Window { url: shown, ended_at: None, build: Some(_), .. } if shown == url))?;
        let names = match &row {
            SessionRow::Window { url, variations, .. } => walk_names(url, variations),
            _ => Vec::new(),
        };
        Some((row, names))
    }

    /// Set the build on the open row of `url`, **where it is still the build of `commit`**: a row that
    /// moved on to a newer commit is not written over by an older one's end.
    async fn walk_build_set(&self, session: &str, url: &str, was: Option<&str>, build: WalkBuild) -> bool {
        let Some((SessionRow::Window { id, at, title, url, variations, steps, origins, brief, group, build: held, ended_at }, _)) =
            self.walk_row_of(session, url).await
        else {
            return false;
        };
        if was.is_some_and(|commit| held.as_ref().map(|one| one.commit.as_str()) != Some(commit)) {
            return false;
        }
        // His notes stay on the walk through its builds; only `walk_notes_reached` and a turn's end change them.
        let mut build = build;
        if build.noted.is_none() {
            build.noted = held.and_then(|held| held.noted);
        }
        let row = SessionRow::Window { id, at, title, url, variations, steps, origins, brief, group, build: Some(build), ended_at };
        self.row_put(session, row).await;
        let _ = self.published_hosted(session).await;
        true
    }

    /// Every open native walk of the Job whose build is not of the commit the slot holding it stands on now is
    /// Building at that one, and asked for. **Run where its turn ends and where each build ends**, so
    /// no Job has to ask for a walk to be built again after it commits. **Only the newest row of each
    /// address**: a walk shown again leaves its first row open, and withdrawing it ends only the newest.
    ///
    /// **Where `turn_ended`, his notes on each walk stop reading as being changed**: the Job has done
    /// what it will with them, and a walk it did not change asks him again as it was. **Only a turn that began
    /// after his notes reached the Job ends them** (`began`, where the turn's start is known): the turn that was
    /// already running when they were sent ends first, and the Job has not yet taken them up.
    pub async fn walk_builds_moved(&self, session: &str, turn_ended: bool, began: Option<&str>) {
        let Ok(rows) = self.rows_of(session).await else { return };
        let mut seen = std::collections::HashSet::new();
        let mut open: Vec<String> = Vec::new();
        for row in rows.iter().rev() {
            let SessionRow::Window { url, ended_at, build, .. } = row else { continue };
            if !seen.insert(url.as_str()) {
                continue;
            }
            if let (None, Some(build)) = (ended_at, build) {
                if !build.commit.is_empty() {
                    open.push(url.clone());
                }
            }
        }
        if open.is_empty() {
            return;
        }
        for url in open {
            let Some((SessionRow::Window { build: Some(held), .. }, names)) = self.walk_row_of(session, &url).await else { continue };
            let Ok((place, head)) = self.walk_place(session, &names).await else { continue };
            let settled = held.noted.clone().filter(|noted| turn_ended && noted.changing && began.is_none_or(|began| began >= noted.at.as_str())).map(|noted| ipc::WalkNoted { changing: false, ..noted });
            if held.commit == head {
                if settled.is_some() {
                    let same = WalkBuild { noted: settled, ..held.clone() };
                    self.walk_build_set(session, &url, Some(&held.commit), same).await;
                }
                // Building at this commit with nothing building it, as after a restart: asked again,
                // and `asked` leaves one already waiting or running alone.
                if held.state == WalkBuildState::Building {
                    self.walk_builds().asked(Ask { session: session.to_string(), url, commit: head.clone(), place: place.clone(), answer: None });
                }
                continue;
            }
            let building = WalkBuild { state: WalkBuildState::Building, commit: head.clone(), at: self.instant(), why: None, shots: Vec::new(), take_shots: Vec::new(), noted: settled };
            if self.walk_build_set(session, &url, None, building).await {
                self.walk_builds().asked(Ask { session: session.to_string(), url, commit: head.clone(), place: place.clone(), answer: None });
            }
        }
    }

    /// His notes on the walk at `url` reached the Job: the walk reads as being changed until the Job's turn ends.
    pub async fn walk_notes_reached(&self, session: &str, url: &str) {
        let Some((SessionRow::Window { build: Some(held), .. }, _)) = self.walk_row_of(session, url).await else { return };
        let noted = ipc::WalkNoted { at: self.instant(), on: held.commit.clone(), changing: true };
        let commit = held.commit.clone();
        self.walk_build_set(session, url, Some(&commit), WalkBuild { noted: Some(noted), ..held }).await;
    }

    /// The walk's build is asked for again at the commit its slot stands on: its kept binary was pruned.
    pub async fn walk_rebuild_asked(&self, session: &str, url: &str) {
        let names = self.walk_row_of(session, url).await.map(|(_, names)| names).unwrap_or_default();
        let (build, ask) = self.walk_build_wanted(session, url, &names).await;
        if self.walk_build_set(session, url, None, build).await {
            if let Some(ask) = ask {
                self.walk_builds().asked(ask);
            }
        }
    }

    /// One look of the notice loop: tell what is owed, and start the next build once none is going.
    pub async fn walk_builds_driven(self: &Arc<Self>) {
        if !self.walk_builds().resumed.swap(true, std::sync::atomic::Ordering::SeqCst) {
            Box::pin(self.walk_builds_resumed()).await;
        }
        for (session, text, notice) in self.walk_builds().owed_taken() {
            // A build under way asks nothing; a failed one does.
            let _ = match notice {
                ipc::Notice::WalkBuilding => self.told_informing_by_fleet(&session, &text, notice).await,
                _ => self.told_by_fleet(&session, &text, notice).await,
            };
        }
        let Some(ask) = self.walk_builds().next() else { return };
        let fleet = Arc::clone(self);
        tokio::spawn(async move {
            fleet.walk_driven(&ask).await;
            // Before the turn is given up, so what moved while it built is asked for as this one ends.
            fleet.walk_builds_moved(&ask.session, false, None).await;
            fleet.walk_builds().done();
        });
    }

    /// Fleet started: every live Job's walks read again, and each still Building asked for again.
    pub async fn walk_builds_resumed(&self) {
        let live: Vec<String> = {
            let store = self.store().lock().await;
            store
                .find_sessions(&store::SessionSearch { state: Some(store::SessionState::Live), ..Default::default() })
                .unwrap_or_default()
                .into_iter()
                .map(|session| session.id.to_string())
                .collect()
        };
        for session in live {
            self.walk_builds_moved(&session, false, None).await;
        }
    }

    /// Build one ask, play each of the row's walks headless, and write how it went on the walk's row.
    /// A walk that has gone, or moved to a newer commit, since it was asked for is not built. **A walk
    /// that does not play is Failed, never Ready**, and the Job is told which and where it stopped.
    pub async fn walk_built(self: &Arc<Self>, ask: &Ask) {
        let Some((SessionRow::Window { build: Some(held), variations, .. }, names)) = self.walk_row_of(&ask.session, &ask.url).await else { return };
        if held.commit != ask.commit || held.state != WalkBuildState::Building {
            return;
        }
        let short = ask.commit.get(..7).unwrap_or(&ask.commit).to_string();
        let result = match self.walk_compiled(ask).await {
            Ok(binary) => match crate::native_walks::walks_listed(&ask.place.walks, &binary).await {
                Ok(known) => match names.iter().find(|name| !known.contains(name)) {
                    Some(name) => Err(format!("the build of {short} has no walk named {name}: add the walk to the app and commit it")),
                    None => Ok(binary),
                },
                Err(why) => Err(why),
            },
            Err(why) => Err(why),
        };
        let played = match result {
            Ok(binary) => {
                let mut plays: Vec<(String, Play)> = Vec::new();
                for name in &names {
                    // A take may be the walk shown: one play of each walk is enough.
                    if plays.iter().any(|(played, _)| played == name) {
                        continue;
                    }
                    let play = self.walk_played(ask, &binary, name).await;
                    let failed = play.is_err();
                    plays.push((name.clone(), play));
                    if failed {
                        break;
                    }
                }
                after_plays(plays, &takes_of(&variations)).map_err(|why| (why, Stopped::Play))
            }
            Err(why) => Err((why, Stopped::Build)),
        };
        let (state, why, Pictures { shots, take_shots }) = match &played {
            Ok(pictures) => (WalkBuildState::Ready, None, pictures.clone()),
            Err((why, _)) => (WalkBuildState::Failed, Some(why.clone()), Pictures::default()),
        };
        let build = WalkBuild { state, commit: ask.commit.clone(), at: self.instant(), why, shots, take_shots, noted: None };
        if !self.walk_build_set(&ask.session, &ask.url, Some(&ask.commit), build).await {
            return;
        }
        if let Err((why, stopped)) = played {
            let _ = self.told_by_fleet(&ask.session, &failed_told(&ask.url, &short, &why, stopped), ipc::Notice::WalkFailed).await;
        }
    }

    /// What a walk's build and its headless plays run with.
    pub(crate) fn walk_env(&self, session: &str) -> Vec<(String, String)> {
        vec![
            ("PATH".to_string(), self.host().path.clone()),
            ("HOME".to_string(), self.host().home.clone()),
            // What a loaded machine reads to hold this Job's compilers in their turn.
            (Holder::SESSION_ENV.to_string(), session.to_string()),
            // ...and keeps the Job from being told of it: Fleet started it, not the Job.
            (crate::build_turns::FLEETS_OWN_ENV.to_string(), "1".to_string()),
        ]
    }

    /// The binary of the ask's commit: kept already, or built in the repository's tree and copied out.
    pub async fn walk_compiled(&self, ask: &Ask) -> Result<PathBuf, String> {
        let home = self.host().home.clone();
        let walks = &ask.place.walks;
        let binary = binary_of(&home, &ask.place.key, &ask.commit, walks);
        if binary.is_file() {
            return Ok(binary);
        }
        let root = root_of(&home, &ask.place.key);
        let (kept, budget) = limits(&self.machine_settings().now());
        let (commits, jobs) = self.walk_builds_held().await;
        let (place, job, commit) = (ask.place.clone(), ask.session.clone(), ask.commit.clone());
        let tree = tokio::task::spawn_blocking({
            let root = root.clone();
            move || tree_at(&root, &place, &job, &commit, kept, &jobs)
        })
        .await
        .map_err(|why| why.to_string())??;
        let mut words = words_of(walks.build(), &[])?.into_iter();
        let program = words.next().expect("a command has a program");
        let env = self.walk_env(&ask.session);
        let attempt = checks_runner::run_words(
            program,
            words.collect(),
            &tree,
            budget,
            checks_runner::Writing::Nowhere,
            &env,
            std::future::pending::<checks_runner::Stop>(),
            checks_runner::Priority::Low,
            checks_runner::GRACE,
        )
        .await;
        if attempt.exit != verification::Exit::Code(0) {
            return Err(format!("the build failed ({:?}): {}", attempt.exit, tail_of(&attempt.output.stderr, &attempt.output.stdout)));
        }
        let made = tree.join(walks.binary());
        let bins = root.join("bins");
        let held = bins.join(&ask.commit);
        std::fs::create_dir_all(&held).map_err(|why| format!("{} could not be made: {why}", held.display()))?;
        // Written under another name and moved in, so a binary is never seen half copied.
        let partial = held.join(format!("{}.partial", kept_name(walks)));
        std::fs::copy(&made, &partial).map_err(|why| format!("the build left no program at {}: {why}", made.display()))?;
        std::fs::rename(&partial, &binary).map_err(|why| format!("{} could not be kept: {why}", binary.display()))?;
        pruned(&bins, &ask.commit, kept, &commits);
        Ok(binary)
    }

    /// What an open walk of a live Job still points at, so pruning leaves it: the commits of their builds, and the
    /// Jobs' trees by [`key_of`].
    pub async fn walk_builds_held(&self) -> (HashSet<String>, HashSet<String>) {
        let live: Vec<String> = {
            let store = self.store().lock().await;
            store
                .find_sessions(&store::SessionSearch { state: Some(store::SessionState::Live), ..Default::default() })
                .unwrap_or_default()
                .into_iter()
                .map(|session| session.id.to_string())
                .collect()
        };
        let (mut commits, mut jobs) = (HashSet::new(), HashSet::new());
        for session in live {
            let Ok(rows) = self.rows_of(&session).await else { continue };
            for row in rows {
                if let SessionRow::Window { ended_at: None, build: Some(build), .. } = row {
                    if !build.commit.is_empty() {
                        commits.insert(build.commit);
                        jobs.insert(key_of(&session));
                    }
                }
            }
        }
        (commits, jobs)
    }
}

/// The pictures `walk` left in `into`, in step order by name, each with its line from `<walk>-steps.txt` where the
/// build wrote one. Any app's `shots` names its pictures its own way; the Armada app writes `<walk>-01.png` on.
pub fn shots_in(into: &Path, walk: &str) -> Vec<ipc::WalkShot> {
    let lines: Vec<String> = std::fs::read_to_string(into.join(format!("{walk}-steps.txt"))).unwrap_or_default().lines().map(str::to_string).collect();
    let mut pictures: Vec<PathBuf> = std::fs::read_dir(into)
        .map(|read| read.filter_map(Result::ok).map(|one| one.path()).filter(|path| path.extension().is_some_and(|ext| ext == "png")).collect())
        .unwrap_or_default();
    pictures.sort();
    pictures.into_iter().enumerate().map(|(n, picture)| ipc::WalkShot { say: lines.get(n).cloned().unwrap_or_default(), picture: picture.display().to_string() }).collect()
}

