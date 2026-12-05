//! A Job's kept looks set against its head commit. `crate::approved_looks`.
//!
//! **The Job's commit is built by the walk build queue** (an ask that writes no row, `walk_builds::Answer`)
//! and each walk is played with `--against` the folder he approved. The binary's `report.json` is read
//! with `ipc::decode`. Three answers: the screen is as he approved, it drifted, or it could not be compared.
//!
//! **Fleet only tells the Job.** A drift is the Job's to fix, or to show again for a new approval.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ipc::LookReport;
use store::KeptLook;

use crate::approved_looks::{played, root_of};
use crate::daemon::Fleet;
use crate::pull_owners::Owner;
use crate::repositories::Served;
use crate::walk_builds::Ask;

/// How long before its pull request opens a Job waits for its commit to build: the mod gives up on Fleet
/// at five minutes, and a build that goes on is found kept by the Job's next try.
pub const BUILD_WAIT: Duration = Duration::from_secs(150);

/// How long a push waits for the build of what was pushed: nobody is waiting on it.
const PUSH_BUILD_WAIT: Duration = Duration::from_secs(40 * 60);

/// The pull request notice key that a push was checked, once a commit and Job.
const CHECKED: &str = "look_checked";

/// Where a build's binary is sent, for an ask no row waits on: the path, or why there is none.
pub type Answer = Arc<tokio::sync::watch::Sender<Option<Result<PathBuf, String>>>>;

impl Ask {
    /// Whether this ask, waiting or running, is the one `newer` replaces: the same Job and address.
    /// **An ask no row waits on is never replaced and replaces none**: a look checked against the one he
    /// approved needs the binary of a commit and nothing else, and writes no row.
    pub fn replaced_by(&self, newer: &Ask) -> bool {
        self.answer.is_none() && newer.answer.is_none() && self.session == newer.session && self.url == newer.url
    }
}

/// What one kept look came to against the Job's commit.
#[derive(Debug, PartialEq, Eq)]
pub enum Compared {
    /// The screen is as he approved it.
    Same,
    /// It drifted: what the Job is told, with the paths of the two pictures of each step.
    Drifted(String),
    /// It could not be compared: why.
    Unrun(String),
}

/// Whether `look` is one to set against `branch` at `head`: approved on that branch, or **its walk named on
/// a line the branch adds to `base`**. A Job that holds several branches is never held on a walk approved on
/// one at the tip of another, where the walk need not exist (bug 01m8zkycz1003aredpbawdmpch).
fn belongs(slot: &Path, look: &KeptLook, branch: Option<&str>, head: &str, base: &str) -> bool {
    if branch.is_some() && look.branch.as_deref() == branch {
        return true;
    }
    let diff = |from: &str| crate::walk_builds::git(slot, &["diff", "--unified=0", "--no-color", &format!("{from}...{head}")]);
    let Ok(diff) = diff(&format!("origin/{base}")).or_else(|_| diff(base)) else { return false };
    diff.lines().filter(|line| line.starts_with('+') && !line.starts_with("+++")).any(|line| names(line, &look.walk))
}

/// Whether `line` holds `walk` as a whole name, not as part of a longer one.
fn names(line: &str, walk: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    line.match_indices(walk).any(|(at, _)| {
        !line[..at].chars().next_back().is_some_and(part) && !line[at + walk.len()..].chars().next().is_some_and(part)
    })
}

/// The commit of `approved` merged with `base`'s tip, made in `slot`'s own object store and on no branch.
/// `None` where the merge changes nothing, conflicts, or git could not make it.
fn merged_with_base(slot: &Path, approved: &str, base: &str) -> Option<String> {
    use crate::walk_builds::git;
    let tip = [format!("origin/{base}"), base.to_string()].into_iter().find(|tip| git(slot, &["rev-parse", "--verify", "--quiet", tip]).is_ok())?;
    let tree = git(slot, &["merge-tree", "--write-tree", approved, &tip]).ok()?.lines().next()?.trim().to_string();
    if git(slot, &["rev-parse", &format!("{approved}^{{tree}}")]).ok()? == tree {
        return None;
    }
    git(
        slot,
        &["-c", "user.name=Armada", "-c", "user.email=armada@localhost", "commit-tree", &tree, "-p", approved, "-p", &tip, "-m", "The look he approved, with main's changes"],
    )
    .ok()
}

fn short(commit: &str) -> &str {
    commit.get(..7).unwrap_or(commit)
}

/// A report's path as the Job can open it: one written relative to `--out` is made whole.
fn path_in(out: &Path, written: &str) -> String {
    let path = Path::new(written);
    if path.is_absolute() { written.to_string() } else { out.join(path).display().to_string() }
}

/// What the Job is told of a report that drifted.
fn drift_told(look: &KeptLook, commit: &str, report: &LookReport, out: &Path) -> String {
    let mut text = format!("{} drifted from the look he approved at {}, in the build of {}:", look.url, short(&look.commit), short(commit));
    for step in report.steps.iter().filter(|step| step.drifted || step.missing) {
        text.push_str(&format!("\n  step {} ({}): ", step.step, step.file));
        if step.missing {
            text.push_str("no picture to set against the one he approved");
        } else {
            text.push_str(&format!("{:.0}% of the picture differs, mean {:.3}", step.cells * 100.0, step.mean));
        }
        if let Some(both) = &step.side_by_side {
            text.push_str(&format!("\n    side by side: {}", path_in(out, both)));
        }
        if let Some(difference) = &step.difference {
            text.push_str(&format!("\n    difference: {}", path_in(out, difference)));
        }
    }
    text.push_str("\nFix the screen to look as he approved it, or show the walk again with show_window for a new approval.");
    text
}

impl Fleet {
    /// One ask to build: its row written as it ends, or, where nobody's row waits, its binary sent to
    /// whoever asked.
    pub async fn walk_driven(self: &Arc<Self>, ask: &Ask) {
        match &ask.answer {
            Some(answer) => {
                answer.send_replace(Some(self.walk_compiled(ask).await));
            }
            None => self.walk_built(ask).await,
        }
    }

    /// Every look the Job kept **that belongs to the branch**, against its commit: `at` names the branch and
    /// commit, else the branch and head of the slot holding its walk are read. **Nothing runs for a Job that kept none.**
    pub async fn looks_compared(&self, session: &str, at: Option<(&str, &str)>, wait: Duration) -> Vec<(KeptLook, Compared)> {
        let kept = self.store().lock().await.kept_looks(session).unwrap_or_default();
        if kept.is_empty() {
            return Vec::new();
        }
        let base = match self.session_and_hosting(session).await {
            Ok((_, hosting)) => self.repositories().serving(&hosting.manifest_id).map(|served| crate::clashing::base_of(&served)),
            Err(_) => None,
        }
        .unwrap_or_else(|| "main".to_string());
        let mut all = Vec::new();
        // Each look from the slot that holds its walk, as its walk is built.
        for look in kept {
            let (place, head) = match self.walk_place(session, std::slice::from_ref(&look.walk)).await {
                Ok(found) => found,
                Err(why) => {
                    all.push((look, Compared::Unrun(why)));
                    continue;
                }
            };
            let (branch, commit) = match at {
                Some((branch, commit)) => (Some(branch.to_string()), commit.to_string()),
                None => (None, head),
            };
            let (slot, read, base_read) = (place.slot.clone(), commit.clone(), base.clone());
            let Ok((look, belonging)) = tokio::task::spawn_blocking(move || {
                let branch = branch.or_else(|| crate::walk_builds::git(&slot, &["symbolic-ref", "--short", "-q", "HEAD"]).ok());
                let belonging = belongs(&slot, &look, branch.as_deref(), &read, &base_read);
                (look, belonging)
            })
            .await
            else {
                continue;
            };
            if belonging {
                let answer = self.look_compared(session, &look, &place, &commit, &base, wait).await;
                all.push((look, answer));
            }
        }
        all
    }

    /// One kept look against the Job's commit. **A drift that the approved look with `base`'s changes merged in
    /// does not have is main's, not the branch's**: the walk is played at that merge and the commit is set
    /// against those pictures, so only what the branch changed can drift (bug armada-9lv3).
    async fn look_compared(&self, session: &str, look: &KeptLook, place: &crate::walk_builds::Place, commit: &str, base: &str, wait: Duration) -> Compared {
        let first = self.look_set_against(session, look, place, commit, wait, &look.folder, "against").await;
        if !matches!(first, Compared::Drifted(_)) {
            return first;
        }
        let Some(folder) = self.look_with_base(session, look, place, base, wait).await else { return first };
        self.look_set_against(session, look, place, commit, wait, &folder, "against-main").await
    }

    /// The pictures of the walk at the commit he approved with `base`'s changes merged in, kept in a folder of
    /// their own. `None` where the merge is no different, conflicts, or the walk could not be played there.
    async fn look_with_base(&self, session: &str, look: &KeptLook, place: &crate::walk_builds::Place, base: &str, wait: Duration) -> Option<String> {
        let (slot, approved, base) = (place.slot.clone(), look.commit.clone(), base.to_string());
        let merged = tokio::task::spawn_blocking(move || merged_with_base(&slot, &approved, &base)).await.ok().flatten()?;
        let shots = place.walks.shots()?;
        let binary = self.look_built(session, look, place, &merged, wait).await.ok()?;
        let folder = root_of(&self.host().home, session).join(format!("{}.main", look.walk));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).ok()?;
        let words = crate::walk_builds::words_of(
            shots,
            &[("binary", &binary.display().to_string()), ("walk", &look.walk), ("shots", &folder.display().to_string())],
        )
        .ok()?;
        let played = played(&binary, &words).await.ok()?;
        (played.code == Some(0)).then(|| folder.display().to_string())
    }

    /// The binary of `commit`, built by the walk build queue for this look's walk.
    async fn look_built(&self, session: &str, look: &KeptLook, place: &crate::walk_builds::Place, commit: &str, wait: Duration) -> Result<PathBuf, String> {
        let (sender, mut receiver) = tokio::sync::watch::channel::<Option<Result<PathBuf, String>>>(None);
        self.walk_builds().asked(Ask {
            session: session.to_string(),
            url: look.url.clone(),
            commit: commit.to_string(),
            place: place.clone(),
            answer: Some(Arc::new(sender)),
        });
        let built = match tokio::time::timeout(wait, receiver.wait_for(Option::is_some)).await {
            Ok(Ok(built)) => built.clone().expect("waited for it"),
            Ok(Err(_)) => Err("the build was dropped".to_string()),
            Err(_) => Err(format!("the build of {} is still going: run it again once it has built", short(commit))),
        };
        built
    }

    /// The walk at `commit`, set against the pictures in `folder`; its report goes to `<walk>.<name>`.
    async fn look_set_against(&self, session: &str, look: &KeptLook, place: &crate::walk_builds::Place, commit: &str, wait: Duration, folder: &str, name: &str) -> Compared {
        // A look is kept only where the app plays headless, so this is a declaration changed since.
        let Some(against) = place.walks.against() else {
            return Compared::Unrun(format!("{} was not compared with the look he approved: this repository's app no longer has a headless play", look.url));
        };
        let binary = match self.look_built(session, look, place, commit, wait).await {
            Ok(binary) => binary,
            Err(why) => return Compared::Unrun(format!("{} was not compared with the look he approved: {why}", look.url)),
        };
        let out = root_of(&self.host().home, session).join(format!("{}.{name}", look.walk));
        let _ = std::fs::remove_dir_all(&out);
        if let Err(why) = std::fs::create_dir_all(&out) {
            return Compared::Unrun(format!("{} could not be made: {why}", out.display()));
        }
        let words = match crate::walk_builds::words_of(
            against,
            &[
                ("binary", &binary.display().to_string()),
                ("walk", &look.walk),
                ("shots", &out.join("shots").display().to_string()),
                ("against", folder),
                ("out", &out.display().to_string()),
            ],
        ) {
            Ok(words) => words,
            Err(why) => return Compared::Unrun(format!("{} was not compared with the look he approved: {why}", look.url)),
        };
        let played = match played(&binary, &words).await {
            Ok(played) => played,
            Err(why) => return Compared::Unrun(format!("{} was not compared with the look he approved: {why}", look.url)),
        };
        let code = match played.code {
            Some(code @ (0 | 1)) => code,
            code => {
                return Compared::Unrun(format!(
                    "the walk {} did not play at {} (exit {code:?}), so {} was not compared with the look he approved: {}\nFix it, or show the walk again for a new approval.",
                    look.walk,
                    short(commit),
                    look.url,
                    played.stderr
                ));
            }
        };
        let report = std::fs::read(out.join("report.json")).ok().and_then(|bytes| ipc::decode::<LookReport>("a look report", &bytes).ok());
        match (report, code) {
            (Some(report), _) if report.drifted => Compared::Drifted(drift_told(look, commit, &report, &out)),
            (Some(_), _) | (None, 0) => Compared::Same,
            (None, _) => Compared::Drifted(format!(
                "{} drifted from the look he approved at {}, and the walk wrote no report of where.\n\
                 Fix the screen to look as he approved it, or show the walk again with show_window for a new approval.",
                look.url,
                short(&look.commit)
            )),
        }
    }

    /// **A push to a pull request that is open**, read at its head: each look its owner kept is checked
    /// there, once a commit, and a drift, or a look that could not be compared, is told to the Job.
    /// Fleet writes nothing to the forge.
    pub async fn pull_looks_told(self: &Arc<Self>, served: &Served, number: u64, branch: &str, head: &str) {
        for Owner::Session(id) in self.owners_of(served, number, branch, false).await {
            let recipient = Owner::Session(id.clone()).key();
            let first = {
                let mut store = self.store().lock().await;
                if store.kept_looks(&id).map_or(true, |kept| kept.is_empty()) {
                    continue;
                }
                store.keep_pull_notice(served.root(), number, head, CHECKED, &recipient, &self.now()).unwrap_or(false)
            };
            if !first {
                continue;
            }
            let (fleet, branch, head) = (Arc::clone(self), branch.to_string(), head.to_string());
            tokio::spawn(async move { fleet.pushed_looks_told(&id, number, &branch, &head, PUSH_BUILD_WAIT).await });
        }
    }

    /// Each look the Job kept for `branch`, against what was pushed. **Silence never reads as a match**: a look that
    /// drifted and one that could not be compared (a build that failed or ran out of time, a walk that
    /// would not play) are both told to the Job, with why.
    pub async fn pushed_looks_told(self: &Arc<Self>, id: &str, number: u64, branch: &str, head: &str, wait: Duration) {
        for (_, answer) in self.looks_compared(id, Some((branch, head)), wait).await {
            if let Compared::Drifted(text) | Compared::Unrun(text) = answer {
                let text = format!("#{number} was pushed at {}. {text}", short(head));
                let _ = self.told_by_fleet(id, &text, ipc::Notice::WalkFailed).await;
            }
        }
    }
}
