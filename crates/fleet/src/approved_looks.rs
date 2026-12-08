//! The look he approved on a native walk, kept and checked. `docs/concepts/session/showing-a-window.md`,
//! *The look he approved*.
//!
//! **His Ship it or Approve plays the walk he approved from the build that was Ready**, headless, and
//! keeps one picture a step under `approved-looks/<job>/<walk>`. It runs off the send, which never waits
//! on it. A newer approval of the same walk replaces the older pictures, and where none could be taken
//! nothing is kept and the Job is told.
//!
//! **Before the Job's pull request opens, and on a push to one that is open**, each look the Job kept for
//! that branch is set against its head commit (`crate::approved_looks_checking`). A drift goes to the Job,
//! never to him.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use ipc::{SessionRow, WalkBuildState};

use crate::daemon::Fleet;

/// Under Fleet's support folder: `<job>/<walk>`, one folder a kept look.
pub const DIR: &str = "approved-looks";

/// What playing a walk headless may take, picture by picture.
pub const PLAY_BUDGET: Duration = Duration::from_secs(150);

/// Where one Job's kept looks are.
pub fn root_of(home: &str, session: &str) -> PathBuf {
    crate::runtime::support_dir(home).join(DIR).join(session)
}

/// How a played walk ended: its exit code, and the last of what it printed on stderr.
pub struct Played {
    pub code: Option<i32>,
    pub stderr: String,
}

/// Play a walk as `words` say, in the folder the binary is kept in.
pub async fn played(binary: &Path, words: &[String]) -> Result<Played, String> {
    played_with(binary, words, &[], checks_runner::Priority::Normal).await
}

/// [`played`] with `env` added and at `priority`. **The play after a build carries the build's env at utility
/// priority** (`walk_builds`), so a loaded machine holds it in the turns it holds the build in.
pub async fn played_with(binary: &Path, words: &[String], env: &[(String, String)], priority: checks_runner::Priority) -> Result<Played, String> {
    let run = priority
        .spawning_async(&words[0])
        .args(&words[1..])
        .envs(env.iter().map(|(name, value)| (name.as_str(), value.as_str())))
        .current_dir(binary.parent().unwrap_or(Path::new("/")))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true)
        .output();
    match tokio::time::timeout(PLAY_BUDGET, run).await {
        Ok(Ok(out)) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let lines: Vec<&str> = stderr.lines().collect();
            Ok(Played { code: out.status.code(), stderr: lines[lines.len().saturating_sub(10)..].join("\n") })
        }
        Ok(Err(why)) => Err(format!("the app could not be started: {why}")),
        Err(_) => Err(format!("the walk did not finish within {} seconds", PLAY_BUDGET.as_secs())),
    }
}

/// How many of a build's last lines the Job is given.
const TAIL: usize = 20;

/// The last [`TAIL`] lines of what a failed build printed: cargo prints on stderr.
pub fn tail_of(stderr: &str, stdout: &str) -> String {
    let text = if stderr.trim().is_empty() { stdout } else { stderr };
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(TAIL)..].join("\n")
}

/// How many pictures a folder holds.
fn pictures_in(folder: &Path) -> usize {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|one| one.path().extension().is_some_and(|ext| ext == "png"))
        .count()
}

/// **One capture of a look at a time**, by the folder it is kept in. Two presses close together each take the
/// pictures, and two at once would share the staging folder: one moves it in while the other loses its files
/// and says nothing was kept (bug armada-krqc). The second waits, then replaces the first.
static TAKING: LazyLock<Mutex<HashMap<PathBuf, Arc<tokio::sync::Mutex<()>>>>> = LazyLock::new(Mutex::default);

fn taking_of(folder: &Path) -> Arc<tokio::sync::Mutex<()>> {
    let mut held = TAKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    Arc::clone(held.entry(folder.to_path_buf()).or_default())
}

/// One walk to take the pictures of: what his press named and the build it was Ready at.
struct Taking {
    session: String,
    walk: String,
    url: String,
    commit: String,
    binary: PathBuf,
    walks: config::Walks,
    /// The Job's slot, where the branch the look was approved on is read.
    slot: Option<PathBuf>,
}

/// The branch of `slot` that holds `commit`: the one it stands on where that holds it, else the one
/// branch that does. **`None` where none or several do**: such a look is compared by its walk alone.
pub fn branch_of(slot: &Path, commit: &str) -> Option<String> {
    use crate::walk_builds::git;
    if let Ok(current) = git(slot, &["symbolic-ref", "--short", "-q", "HEAD"]) {
        if git(slot, &["merge-base", "--is-ancestor", commit, "HEAD"]).is_ok() {
            return Some(current);
        }
    }
    let holding = git(slot, &["branch", "--format=%(refname:short)", "--contains", commit]).ok()?;
    let mut branches = holding.lines().filter(|line| !line.trim().is_empty());
    match (branches.next(), branches.next()) {
        (Some(one), None) => Some(one.trim().to_string()),
        _ => None,
    }
}

impl Fleet {
    /// His press on `text`, **read before the walk's row is ended**: where it is a native walk whose build
    /// is Ready, the pictures of the walk he approved are taken from that build. A press that names a take
    /// keeps that take's walk. Returns at once: the pictures are taken in a task of their own.
    pub async fn look_kept(self: &Arc<Self>, session: &str, text: &str) {
        use crate::session_host::walking::{take_pressed, walk_pressed};
        let Some((_, address)) = walk_pressed(text) else { return };
        let Some(page) = crate::native_walks::walk_name(address) else { return };
        let Some((SessionRow::Window { variations, build: Some(build), .. }, _)) = self.walk_row_of(session, address).await else { return };
        if build.state != WalkBuildState::Ready {
            return;
        }
        let walk = match take_pressed(text) {
            Some((letter, name)) => variations
                .iter()
                .find(|take| take.name == name)
                .or_else(|| variations.get((letter as usize).wrapping_sub('A' as usize)))
                .and_then(|take| crate::native_walks::walk_name(&take.url))
                .unwrap_or(page),
            None => page,
        }
        .to_string();
        let Ok((_, hosting)) = self.session_and_hosting(session).await else { return };
        // An app with no headless play has no look to keep, and so none to check.
        let Some(walks) = self.walks_declared(&hosting.manifest_id).filter(|walks| walks.shots().is_some()) else { return };
        let home = self.host().home.clone();
        let binary = crate::walk_builds::binary_of(&home, &crate::walk_builds::key_of(&hosting.manifest_id), &build.commit, &walks);
        let slot = self
            .repositories()
            .serving(&hosting.manifest_id)
            .filter(|_| hosting.lease_slot.is_some())
            .map(|served| PathBuf::from(Self::directory_of(&served, &hosting)));
        let taking = Taking { session: session.to_string(), walk, url: address.to_string(), commit: build.commit, binary, walks, slot };
        let fleet = Arc::clone(self);
        tokio::spawn(async move { fleet.look_taken(taking).await });
    }

    /// Take the pictures into a folder of their own and move it in once it is whole, so the older look is
    /// never half replaced. A failure keeps nothing and is told to the Job.
    async fn look_taken(self: Arc<Self>, taking: Taking) {
        let short = taking.commit.get(..7).unwrap_or(&taking.commit).to_string();
        let home = self.host().home.clone();
        let folder = root_of(&home, &taking.session).join(&taking.walk);
        let staging = root_of(&home, &taking.session).join(format!("{}.taking", taking.walk));
        let one_at_a_time = taking_of(&folder);
        let _held = one_at_a_time.lock().await;
        let made = self.look_played(&taking, &staging, &short).await;
        let made = made.and_then(|()| {
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::rename(&staging, &folder).map_err(|why| format!("{} could not be kept: {why}", folder.display()))
        });
        match made {
            Ok(()) => {
                let branch = match taking.slot.clone() {
                    Some(slot) => {
                        let commit = taking.commit.clone();
                        tokio::task::spawn_blocking(move || branch_of(&slot, &commit)).await.ok().flatten()
                    }
                    None => None,
                };
                let look = store::KeptLook {
                    session_id: taking.session.clone(),
                    walk: taking.walk.clone(),
                    url: taking.url.clone(),
                    commit: taking.commit.clone(),
                    branch,
                    at: self.now().as_str().to_string(),
                    folder: folder.display().to_string(),
                };
                let _ = self.store().lock().await.keep_look(&look);
            }
            Err(why) => {
                let _ = std::fs::remove_dir_all(&staging);
                let text = format!(
                    "The look he approved on {} could not be kept from the build of {short}: {why}. Nothing is kept, so the screen that lands is not checked against it. \
                     Show the walk again for a new approval.",
                    taking.url
                );
                let _ = self.told_by_fleet(&taking.session, &text, ipc::Notice::WalkFailed).await;
            }
        }
    }

    async fn look_played(&self, taking: &Taking, into: &Path, short: &str) -> Result<(), String> {
        if !taking.binary.is_file() {
            return Err(format!("the build of {short} is no longer kept"));
        }
        let _ = std::fs::remove_dir_all(into);
        std::fs::create_dir_all(into).map_err(|why| format!("{} could not be made: {why}", into.display()))?;
        let shots = taking.walks.shots().ok_or("this repository's app has no headless play, so no picture of it can be taken")?;
        let words = crate::walk_builds::words_of(
            shots,
            &[("binary", &taking.binary.display().to_string()), ("walk", &taking.walk), ("shots", &into.display().to_string())],
        )?;
        let played = played(&taking.binary, &words).await?;
        if played.code != Some(0) {
            return Err(format!("the walk {} did not play (exit {:?}): {}", taking.walk, played.code, played.stderr));
        }
        if pictures_in(into) == 0 {
            return Err(format!("the walk {} made no pictures", taking.walk));
        }
        Ok(())
    }
}
