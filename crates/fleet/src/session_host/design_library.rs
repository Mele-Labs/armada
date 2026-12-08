//! The Design place's library: a project's components, read off `.armada/catalogue/components.toml` on the main
//! checkout of its first served repository, the ones its Jobs proposed with `propose_component`, and his answer to one
//! with `answer_component`. `get_design_library` reads them with the merged pull requests that changed each.
//! `docs/concepts/design-library.md`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use api::Refusal;
use ipc::{
    AnswerComponent, ComponentChange, ComponentEntry, ComponentStanding, ComponentVerdict, DesignComponent, DesignLibrary, Instant, ManifestId,
    ProposeComponent, SendSessionMessage, SessionId, SessionRecord, WaitingAct, WaitingActKind, WaitingItem, WaitingSource, WireError,
};
use store::KeptComponentProposal;

use super::styling::catalogue::catalogue_of;
use crate::daemon::Fleet;

/// The id of a proposal's item, `component:<project>/<name>`.
pub const ITEM_PREFIX: &str = "component:";
/// Most merged pull requests a component lists.
pub const CHANGES_AT_MOST: usize = 5;

const COMPONENT_UNNAMED: &str = "fleet.component_unnamed";
const COMPONENT_UNPLACED: &str = "fleet.component_unplaced";
const COMPONENT_IN_LIBRARY: &str = "fleet.component_in_library";
const COMPONENT_PROPOSED_ELSEWHERE: &str = "fleet.component_proposed_elsewhere";
const COMPONENT_NOT_PROPOSED: &str = "fleet.component_not_proposed";
const COMPONENT_ANSWER_EMPTY: &str = "fleet.component_answer_empty";
const COMPONENT_LIBRARY_UNREADABLE: &str = "fleet.component_library_unreadable";
const LIBRARY_UNFINISHED: &str = "fleet.component_library_unfinished";

pub fn item_id(project: &str, name: &str) -> String {
    format!("{ITEM_PREFIX}{project}/{name}")
}

/// The Needs you item of each proposal a Job made that he has not approved. **Answered on the component's page**, by
/// `answer_component`, which its `component` act opens.
pub fn component_items(proposals: &[KeptComponentProposal]) -> Vec<WaitingItem> {
    proposals
        .iter()
        .filter(|one| one.approved_at.is_none() && !one.changes_asked)
        .map(|one| WaitingItem {
            order: 0,
            why: String::new(),
            approves: false,
            id: item_id(&one.project, &one.name),
            text: format!("Approve the {} component?", one.name),
            since: Instant::carried(&one.proposed_at),
            source: WaitingSource::Component,
            act: Some(WaitingAct { kind: WaitingActKind::Component, target: format!("{}/{}", one.project, one.name), on: None }),
            options: Vec::new(),
            steps: Vec::new(),
            place: None,
            confirmed: false,
            holders: Vec::new(),
            creating_since: None,
            create_refused: None,
            artifact: None,
            goal_met: None,
            done: None,
            quiz: None,
            check_leftovers: None,
            check_ask: None,
            read: None,
            about_jobs: Vec::new(),
            area: None,
            first_mate: None,
        })
        .collect()
}

/// What the proposing Job is told on his Approve.
pub fn approved(name: &str) -> String {
    format!(
        "Approved component: {name}\n\nAdd it as an entry to `{}` on your branch, as you proposed it, and land it with your change.",
        ipc::COMPONENTS_FILE
    )
}

/// What the proposing Job is told when he asks for changes.
pub fn changes_asked(name: &str, words: &str) -> String {
    format!("Changes asked on component: {name}\n\n{words}\n\nPropose it again with `propose_component` under the same name.")
}

/// One merged pull request, read off its merge commit on main.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged {
    pub number: u64,
    pub branch: String,
    pub title: String,
    /// RFC3339, UTC.
    pub at: String,
}

/// The newest `most` merge commits on the first-parent line of the checkout at `root` that touched any of `paths`,
/// newest first. **Only the forge's merge-button commits read**: a subject `Merge pull request #<n> from <owner>/<branch>`, its body's
/// first line the title. Anything else, or a checkout git cannot read, is left out.
pub fn merges_touching(root: &Path, paths: &[String], most: usize) -> Vec<Merged> {
    if paths.is_empty() {
        return Vec::new();
    }
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .env("TZ", "UTC")
        .args(["--no-optional-locks", "log", "--first-parent", "--merges", "--date=format-local:%Y-%m-%dT%H:%M:%S.000Z"])
        .arg("--format=%cd%x1f%s%x1f%b%x1e")
        .arg("HEAD")
        .arg("--")
        .args(paths)
        .output();
    let Ok(out) = out else { return Vec::new() };
    if !out.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&out.stdout).split('\u{1e}').filter_map(merged_of).take(most).collect()
}

fn merged_of(record: &str) -> Option<Merged> {
    let mut fields = record.trim_start_matches('\n').splitn(3, '\u{1f}');
    let at = fields.next()?.trim().to_string();
    let subject = fields.next()?.trim();
    let body = fields.next().unwrap_or_default();
    let rest = subject.strip_prefix("Merge pull request #")?;
    let (number, from) = rest.split_once(" from ")?;
    let number = number.trim().parse().ok()?;
    let branch = from.trim().split_once('/').map_or(from.trim(), |(_, branch)| branch).to_string();
    let title = body.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or(branch.as_str()).to_string();
    Some(Merged { number, branch, title, at })
}

impl Fleet {
    /// The project's library repository, `(manifest id, root)`: its first served one.
    fn library_repository(&self, project: &str) -> Option<(String, PathBuf)> {
        self.project_served(project)?.into_iter().next()
    }

    /// The library file's entries on the main checkout at `root`, kept as the design catalogue is.
    async fn library_entries(&self, root: PathBuf) -> Result<Vec<ComponentEntry>, Refusal> {
        let read = tokio::task::spawn_blocking(move || {
            let root = std::fs::canonicalize(&root).ok().filter(|root| root.is_dir())?;
            let whole = catalogue_of(&root);
            Some((whole.library.clone(), whole.library_unread.clone()))
        })
        .await
        .map_err(|why| self.hosted_fault(LIBRARY_UNFINISHED, &format!("reading the design library did not finish: {why}")))?;
        match read {
            None => Ok(Vec::new()),
            Some((_, Some(why))) => Err(self.hosted_refusal(
                COMPONENT_LIBRARY_UNREADABLE,
                &format!("{} on main does not read: {why}", ipc::COMPONENTS_FILE),
            )),
            Some((entries, None)) => Ok(entries),
        }
    }

    /// `propose_component`: kept for the Job's project, replacing the Job's last of that name, and put on its Needs you.
    pub async fn component_proposed(&self, caller: Option<api::Caller>, proposed: ProposeComponent) -> Result<SessionRecord, Refusal> {
        let job = caller
            .and_then(|caller| self.session_holding(&caller))
            .or_else(|| proposed.session_id.as_ref().map(|named| named.as_str().trim().to_string()))
            .filter(|id| !id.is_empty())
            .ok_or_else(|| self.hosted_refusal(COMPONENT_UNPLACED, "a component is proposed by a Job, and this call names none"))?;
        let mut entry = proposed.component;
        entry.name = entry.name.trim().to_string();
        if entry.name.is_empty() {
            return Err(self.hosted_refusal(COMPONENT_UNNAMED, "a component needs a name, as the person would say it"));
        }
        let project = self
            .project_of_job(&job)
            .await
            .ok_or_else(|| self.hosted_refusal(COMPONENT_UNPLACED, "a design library is a project's, and this Job is in no project"))?;
        if let Some((_, root)) = self.library_repository(&project) {
            if self.library_entries(root).await?.iter().any(|one| one.name == entry.name) {
                return Err(Refusal::IllegalMove(WireError::raised(
                    COMPONENT_IN_LIBRARY,
                    format!("{} is in the library already: change its entry in {} on your branch", entry.name, ipc::COMPONENTS_FILE),
                    self.run_id(),
                )));
            }
        }
        let body = ipc::encode(&entry).map_err(|why| self.hosted_fault(LIBRARY_UNFINISHED, &why.to_string()))?;
        let at = self.instant();
        {
            let mut store = self.store().lock().await;
            let held = store.component_proposals_of(&project).map_err(|why| self.ledger_fault(why))?;
            if let Some(other) = held.iter().find(|one| one.name == entry.name && one.session_id != job) {
                let title = store.session(&other.session_id).ok().flatten().and_then(|kept| kept.title).unwrap_or_else(|| other.session_id.clone());
                return Err(Refusal::IllegalMove(WireError::raised(
                    COMPONENT_PROPOSED_ELSEWHERE,
                    format!("\"{title}\" proposed {} already, and one name waits on one Job", entry.name),
                    self.run_id(),
                )));
            }
            store.keep_component_proposal(&project, &entry.name, &job, &body, at.as_str()).map_err(|why| self.ledger_fault(why))?;
            // Proposed again after a dismissal, it asks again.
            store.restore_waiting(&job, &item_id(&project, &entry.name)).map_err(|why| self.ledger_fault(why))?;
        }
        self.published_hosted(&job).await
    }

    /// `answer_component`: Approve or Ask for changes, told to the proposing Job as his message. **Settled only once
    /// the message is sent.**
    pub async fn component_answered(self: Arc<Self>, answer: AnswerComponent) -> Result<(), Refusal> {
        let held = {
            let store = self.store().lock().await;
            store.component_proposals_of(&answer.project).map_err(|why| self.ledger_fault(why))?
        };
        let proposal = held
            .into_iter()
            .find(|one| one.name == answer.name.trim() && one.approved_at.is_none())
            .ok_or_else(|| self.hosted_refusal(COMPONENT_NOT_PROPOSED, &format!("no component {} waits on an answer in this project", answer.name.trim())))?;
        let (text, changes) = match &answer.verdict {
            ComponentVerdict::Approve => (approved(&proposal.name), false),
            ComponentVerdict::Changes { words } if words.trim().is_empty() => {
                return Err(self.hosted_refusal(COMPONENT_ANSWER_EMPTY, "asking for changes needs his words"));
            }
            ComponentVerdict::Changes { words } => (changes_asked(&proposal.name, words.trim()), true),
        };
        let job = proposal.session_id.clone();
        let terminal = self.terminal_session(&job).await?;
        let message = SendSessionMessage {
            session_id: SessionId::carried(&job),
            text,
            attachments: Vec::new(),
            mentions: Vec::new(),
            sketches: Vec::new(),
        };
        Arc::clone(&self).send_known(terminal, message).await?;
        let approved_at = (!changes).then(|| self.instant());
        {
            let mut store = self.store().lock().await;
            store
                .settle_component_proposal(&proposal.project, &proposal.name, changes, approved_at.as_ref().map(Instant::as_str))
                .map_err(|why| self.ledger_fault(why))?;
        }
        self.published_hosted(&job).await.map(drop)
    }

    /// `get_design_library`: the library file's entries, then the open proposals, each with the merged pull requests
    /// that changed its files. A proposal whose name the file holds is dropped.
    pub async fn design_library_read(&self, project: &str) -> Result<DesignLibrary, Refusal> {
        let Some((manifest, root)) = self.library_repository(project) else { return Ok(DesignLibrary::default()) };
        let entries = self.library_entries(root.clone()).await?;
        let proposals = {
            let mut store = self.store().lock().await;
            let held = store.component_proposals_of(project).map_err(|why| self.ledger_fault(why))?;
            let (landed, open): (Vec<_>, Vec<_>) = held.into_iter().partition(|one| entries.iter().any(|entry| entry.name == one.name));
            for one in landed {
                store.drop_component_proposal(project, &one.name).map_err(|why| self.ledger_fault(why))?;
            }
            let mut proposals = Vec::new();
            for one in open {
                let Ok(entry) = ipc::decode::<ComponentEntry>("a proposed component", one.entry.as_bytes()) else { continue };
                let title = store.session(&one.session_id).ok().flatten().and_then(|kept| kept.title).unwrap_or_else(|| one.session_id.clone());
                let standing = match one.approved_at {
                    Some(_) => ComponentStanding::Library,
                    None => ComponentStanding::Proposed {
                        by_job_id: SessionId::carried(&one.session_id),
                        by_title: title,
                        at: Instant::carried(&one.proposed_at),
                        changes_asked: one.changes_asked,
                    },
                };
                proposals.push((entry, standing));
            }
            proposals
        };
        let listed: Vec<(ComponentEntry, ComponentStanding)> =
            entries.into_iter().map(|entry| (entry, ComponentStanding::Library)).chain(proposals).collect();
        let paths: Vec<Vec<String>> = listed.iter().map(|(entry, _)| entry.files.iter().map(|file| file.path.clone()).collect()).collect();
        let git_root = root.clone();
        let merges = tokio::task::spawn_blocking(move || paths.iter().map(|paths| merges_touching(&git_root, paths, CHANGES_AT_MOST)).collect::<Vec<_>>())
            .await
            .map_err(|why| self.hosted_fault(LIBRARY_UNFINISHED, &format!("reading the design library's changes did not finish: {why}")))?;
        let repository = self.check_repository_named(&manifest).await;
        let root_said = root.to_string_lossy().to_string();
        let store = self.store().lock().await;
        let components = listed
            .into_iter()
            .zip(merges)
            .map(|((component, standing), merges)| {
                let changes = merges
                    .into_iter()
                    .map(|merged| {
                        let job = crate::slot_holders::sessions_on_pull(&store, &manifest, &root_said, merged.number, &merged.branch, true)
                            .into_iter()
                            .find_map(|id| store.session(&id).ok().flatten().and_then(|kept| kept.title))
                            .unwrap_or_else(|| merged.branch.clone());
                        ComponentChange {
                            number: merged.number,
                            title: merged.title,
                            merged_at: Instant::carried(merged.at),
                            job,
                            repository: repository.clone(),
                            manifest: ManifestId::carried(&manifest),
                        }
                    })
                    .collect();
                DesignComponent { component, standing, changes }
            })
            .collect();
        Ok(DesignLibrary { components })
    }
}
