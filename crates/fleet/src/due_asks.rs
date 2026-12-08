//! Four things Fleet finds due for the person: a red main nobody is on, a disk under the hold floor, a new pull request
//! his project offers review tools on, and a repository in no project, each with the press that answers it. [`crate::fleet_asks`] asks each in
//! To review. `.armada/documents/first-mate.html`, *What goes first*.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use adapters::leasing::disk::{drop_first, inventory, mark_landed};
use api::Projects;
use core_model::ScopeId;
use ipc::{EditProject, ManifestId, NewProject, ProjectMember, ReviewRunKind, StartReviewRun};

use crate::daemon::Fleet;
use crate::main_ci::{MainChange, MainChanged};
use crate::main_fix::brief_of;
use crate::projects::member_on_the_wire;
use crate::repositories::Served;
use crate::sweeping::Seen;

/// How many folders a short disk's words name, and a press drops.
const NAMED: usize = 3;
const GIB: u64 = 1024 * 1024 * 1024;

/// A red main nobody is on: its repository, the red commit, and the words that say it.
pub struct RedDue {
    pub manifest: String,
    pub commit: String,
    pub text: String,
}

/// A served repository's disk under the hold floor: the words that say it, and whether a pass has folders to drop.
pub struct DiskDue {
    pub manifest: String,
    pub text: String,
    pub droppable: bool,
}

/// A pull request new to Fleet, and the review tools its project names that the repository defines.
pub struct ReviewDue {
    pub manifest: String,
    pub number: u64,
    pub tools: Vec<String>,
}

/// A served repository's name, as the switcher says it: its folder's.
pub fn repository_named(served: &Served) -> String {
    Path::new(served.root()).file_name().map_or_else(|| served.root().to_string(), |name| name.to_string_lossy().to_string())
}

/// `folder` as the words say it: from the repository's root, and from `slot-N` for a slot's.
fn shortened(root: &Path, folder: &Path) -> String {
    let canonical = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let within = folder.strip_prefix(root).or_else(|_| folder.strip_prefix(&canonical)).unwrap_or(folder);
    within.strip_prefix(".armada/slots").unwrap_or(within).display().to_string()
}

impl Fleet {
    /// Of what main's CI just did, each red that is due: it went red or back to red, is not held, and no Job is on it.
    pub async fn reds_due(&self, changes: &[MainChanged]) -> Vec<RedDue> {
        let mut due = Vec::new();
        for changed in changes.iter().filter(|changed| matches!(changed.change, MainChange::WentRed | MainChange::BackToRed)) {
            let main = &changed.now;
            if main.held() || self.taking(main).await.is_some() {
                continue;
            }
            let Some(served) = self.repositories().served().into_iter().find(|served| served.root() == main.repository) else { continue };
            let commit = main.red_commit().to_string();
            let facts = brief_of(main).lines().next().unwrap_or_default().to_string();
            let text = format!("Main is red at {}. {facts}", commit.get(..7).unwrap_or(&commit)).trim().to_string();
            due.push(RedDue { manifest: served.manifest().id().as_str().to_string(), commit, text });
        }
        due
    }

    /// What a look left of one root's disk, against the hold floor in force: due while free is under it, and not once
    /// free is back over it.
    pub fn disk_due(&self, seen: &Seen) -> Option<DiskDue> {
        let free = seen.free?;
        let served = self.repositories().served().into_iter().find(|served| Path::new(served.root()) == seen.root)?;
        let hold = self.headroom().disk_floor().count();
        if free >= hold {
            return None;
        }
        let mut text = format!("Disk has {} GB free, under the {} GB hold. No new Jobs start.", free / GIB, hold / GIB);
        let named: Vec<String> = seen.next.iter().take(NAMED).map(|folder| shortened(&seen.root, folder)).collect();
        if !named.is_empty() {
            text.push_str(&format!(" Next to drop: {}.", named.join(", ")));
        }
        Some(DiskDue { manifest: served.manifest().id().as_str().to_string(), text, droppable: !seen.next.is_empty() })
    }

    /// Of what a look left open in `served`, each pull request not seen before that no Job holds, where a review tool the
    /// repository defines is offered on others' pull requests. **Every number is kept seen, due or not**, so each is due
    /// once, and the item that asks it later does not ask of the whole list.
    pub async fn reviews_due(&self, served: &Served, open: &[u64]) -> Vec<ReviewDue> {
        let manifest = served.manifest().id().as_str().to_string();
        let fresh = match self.store().lock().await.review_unseen(&manifest, open, &self.now()) {
            Ok(fresh) => fresh,
            Err(why) => {
                self.warned("the pull requests looked at were not kept", why);
                return Vec::new();
            }
        };
        let held = self.held_pulls(served).await;
        let fresh: Vec<u64> = fresh.into_iter().filter(|number| !held.contains(number)).collect();
        if fresh.is_empty() {
            return Vec::new();
        }
        let tools = self.review_tools_defined(served.root(), &self.review_tools_named(served.manifest().id()));
        if tools.is_empty() {
            return Vec::new();
        }
        fresh.into_iter().map(|number| ReviewDue { manifest: manifest.clone(), number, tools: tools.clone() }).collect()
    }

    /// The tools offered on others' pull requests in this repository, each once: each tool a rule that applies sets on
    /// `others` and has not switched off, then each the projects holding it still name in `review_on_new_pr`, the
    /// value the rule's `others` took the place of.
    fn review_tools_named(&self, manifest: &core_model::ManifestId) -> Vec<String> {
        let mut named: Vec<String> = Vec::new();
        let rules = self.rules_applying_to(manifest).ok();
        let picks = rules.iter().flat_map(|rules| rules.running()).flat_map(|rule| rule.does()).filter_map(|act| match act {
            core_model::rule::Act::RunReviewTools { tools, .. } => Some(tools),
            _ => None,
        });
        for pick in picks.flatten().filter(|pick| !pick.off && pick.on.contains(&core_model::rule::ReviewTrigger::Others)) {
            if !named.iter().any(|one| one == pick.id.as_str()) {
                named.push(pick.id.as_str().to_string());
            }
        }
        for project in self.projects_held().running().filter(|project| project.holds(manifest)) {
            for id in &project.values().review_on_new_pr {
                if !named.contains(id) {
                    named.push(id.clone());
                }
            }
        }
        named
    }

    /// Of `named`, the tools the repository defines now.
    fn review_tools_defined(&self, root: &str, named: &[String]) -> Vec<String> {
        let resolved = self.review_tools_resolved(root);
        named
            .iter()
            .filter(|id| resolved.get(id.as_str()).is_some_and(|def| def.kind == config::review_tools::ToolKind::Tool))
            .cloned()
            .collect()
    }

    /// The press that answers a red main: a Job on `commit`'s red at once, **with no plan step**. The Job's id, or why
    /// none was started.
    pub async fn red_fix_pressed(self: &Arc<Self>, manifest: &str, commit: &str) -> Result<String, String> {
        let (served, main) = self.red_still(manifest, commit).await.ok_or("main is no longer red there, or a Job is on it already")?;
        let how = "\n\nJust get the fix in and have a pull request ready. There is no plan step: do not write a plan or wait for one to be approved.";
        self.red_started(&served, &main, "Fleet", how, false).await.ok_or_else(|| "the Job did not start".to_string())
    }

    /// The press that answers a short disk: the first folders a pass would drop now, each as the pass would and behind the
    /// lock it takes, a folder a build holds left. Why nothing was dropped, where none was.
    pub async fn disk_dropped(self: &Arc<Self>, manifest: &str) -> Result<(), String> {
        let served = self.repositories().served().into_iter().find(|served| served.manifest().id().as_str() == manifest).ok_or("that repository is not served now")?;
        let root = PathBuf::from(served.root());
        let base = served.repository().manifest().and_then(|manifest| manifest.base()).unwrap_or("main").to_string();
        let policy = self.disk_policy();
        let dropped = tokio::task::spawn_blocking(move || {
            let mut folders = inventory(&root, &base, &[]);
            mark_landed(&mut folders, &base);
            drop_first(&folders, SystemTime::now(), &policy, NAMED)
        })
        .await
        .map_err(|_| "the drop did not finish")?;
        if dropped.is_empty() {
            return Err("No build folder was free to drop".to_string());
        }
        Ok(())
    }

    /// The press that answers a new pull request: one review run for each tool the repository still defines. Why nothing
    /// started, where none did.
    pub async fn review_run_pressed(self: &Arc<Self>, manifest: &str, number: u64) -> Result<(), String> {
        let served = self.repositories().served().into_iter().find(|served| served.manifest().id().as_str() == manifest).ok_or("that repository is not served now")?;
        let tools = self.review_tools_defined(served.root(), &self.review_tools_named(served.manifest().id()));
        if tools.is_empty() {
            return Err("No review tool is named for this project, or the repository no longer defines one".to_string());
        }
        let mut failed = Vec::new();
        for name in tools {
            let start = StartReviewRun { number, kind: ReviewRunKind::Tool, name: name.clone(), again: false, place: None, finding: None, since: None, harness: None, model: None };
            if let Err(refused) = Arc::clone(self).review_run_started(ManifestId::carried(manifest.to_string()), start).await {
                failed.push(format!("{name}: {}", refused.error().message));
            }
        }
        if failed.is_empty() { Ok(()) } else { Err(failed.join(". ")) }
    }

    /// Each served repository, and whether a project holds it: one of his own, or a copy of another Mac's, as the
    /// switcher reads it. None where the copies did not read, so nothing is asked on half the picture.
    pub async fn repositories_held(&self) -> Option<Vec<(Served, bool)>> {
        let held = self.projects_held_read().await;
        let copies = self.project_copies().await.ok()?;
        let seen = self.repositories().served().into_iter().map(|served| {
            let id = served.manifest().id();
            let in_copy = copies.iter().any(|copy| copy.members.iter().any(|member| member.manifest_id.as_str() == id.as_str()));
            let holds = in_copy || held.running().any(|project| project.holds(id));
            (served, holds)
        });
        Some(seen.collect())
    }

    /// His own projects whose file read, by id and name in his order: what `Add to` offers. None where the store did
    /// not read.
    pub async fn own_projects_named(&self) -> Option<Vec<(String, String)>> {
        let held = self.projects_held_read().await;
        let kept = self.store().lock().await.projects().map_err(|why| self.warned("his projects were not read", why)).ok()?;
        let named = kept.projects.into_iter().filter_map(|one| {
            let read = ScopeId::new(&one.id).ok().and_then(|scope| held.get(&scope))?;
            Some((one.id, read.name().as_str().to_string()))
        });
        Some(named.collect())
    }

    /// The press that answers `Add to <project>`: the repository a whole member of his project of that name, through
    /// his own edit. Why not, where it is not.
    pub async fn lone_added(&self, manifest: &str, project: &str) -> Result<(), String> {
        let named = self.own_projects_named().await.ok_or("his projects did not read")?;
        let (id, _) = named.into_iter().find(|(_, name)| name == project).ok_or_else(|| format!("{project} is not a project of yours now"))?;
        let held = ScopeId::new(&id).ok().and_then(|scope| self.projects_held().get(&scope).cloned()).ok_or_else(|| format!("{project} did not read"))?;
        let mut members: Vec<ProjectMember> = held.members().iter().map(member_on_the_wire).collect();
        members.push(ProjectMember { manifest_id: ManifestId::carried(manifest.to_string()), folder: None });
        let edit = EditProject { members: Some(members), ..Default::default() };
        Projects::edit_project(self, id, edit).await.map(drop).map_err(|refused| refused.error().message.clone())
    }

    /// The press that answers `New project`: a project named after the repository, with it as the only member, kept on
    /// this Mac.
    pub async fn lone_made(&self, manifest: &str) -> Result<(), String> {
        let served = self.repositories().served().into_iter().find(|served| served.manifest().id().as_str() == manifest).ok_or("that repository is not served now")?;
        let member = ProjectMember { manifest_id: ManifestId::carried(manifest.to_string()), folder: None };
        let new = NewProject { name: repository_named(&served), members: Some(vec![member]), place: None, values: None };
        Projects::add_project(self, new).await.map(drop).map_err(|refused| refused.error().message.clone())
    }
}
