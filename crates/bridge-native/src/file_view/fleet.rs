//! Fleet's answer to the finder and the viewer in the live app. Each operation is one call on loopback, made on the
//! thread that asks, which the trait keeps off the main one. `docs/practices/protocol/a-file-in-any-copy-read-and-saved.md`.

use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use base64::Engine as _;
use gpui::{App, Entity, SharedString};

use super::files::{self, Body, Copy, CopyChoice, Files, Place, Read, Repository, Root, Saved};
use crate::fleet::FleetConnection;
use crate::link::percent_encoded;
use crate::log::Note;
use crate::refusal::Refusal;

/// The code Fleet refuses a save with where the disk moved since the read.
const CHANGED: &str = "fleet.file_changed";

pub struct FleetFiles {
    /// Fleet's port while it is connected; 0 while it is not.
    port: AtomicU32,
    /// Fleet's version of each read and save, by the stamp the viewer holds: the trait's stamp is a number, and a save
    /// sends Fleet's hash back whole.
    versions: Mutex<HashMap<u64, String>>,
}

/// Answer the finder and the viewer from `fleet`, following its port as it connects and drops.
pub fn install(fleet: &Entity<FleetConnection>, cx: &mut App) {
    let files = Arc::new(FleetFiles { port: AtomicU32::new(0), versions: Mutex::default() });
    files.follow(fleet.read(cx).held().port());
    let followed = files.clone();
    cx.observe(fleet, move |fleet, cx| followed.follow(fleet.read(cx).held().port())).detach();
    cx.set_global(files::Source(files));
}

/// Why a call came to nothing.
#[derive(Debug)]
enum Failed {
    Refused(Refusal),
    Unreached(String),
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Failed::Refused(refusal) => refusal.fmt(f),
            Failed::Unreached(why) => f.write_str(why),
        }
    }
}

impl FleetFiles {
    fn follow(&self, port: Option<u16>) {
        self.port.store(port.map_or(0, u32::from), Ordering::Relaxed);
    }

    /// GET `route`, or POST `body` to it; the answer's bytes where Fleet took it.
    fn call(&self, route: &str, body: Option<String>) -> Result<Vec<u8>, Failed> {
        let port = u16::try_from(self.port.load(Ordering::Relaxed)).ok().filter(|port| *port != 0).ok_or_else(|| Failed::Unreached("no Fleet is connected".into()))?;
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| Failed::Unreached(why.to_string()))?;
        let (method, answer) = match body {
            Some(body) => ("POST", runtime.block_on(crate::transport::post(port, route, body))),
            None => ("GET", runtime.block_on(crate::transport::get(port, route))),
        };
        let (status, bytes) = answer.map_err(Failed::Unreached)?;
        if !(200..300).contains(&status) {
            return Err(Failed::Refused(Refusal::read(method, route, status, &bytes)));
        }
        Ok(bytes)
    }

    fn read_as<T: serde::de::DeserializeOwned>(&self, route: &str, expected: &'static str) -> Result<T, Failed> {
        let bytes = self.call(route, None)?;
        ipc::decode::<T>(expected, &bytes).map_err(|why| Failed::Unreached(why.to_string()))
    }

    fn keep(&self, version: &str) -> u64 {
        let stamp = stamp_of(version);
        if let Ok(mut versions) = self.versions.lock() {
            versions.insert(stamp, version.to_string());
        }
        stamp
    }
}

impl Files for FleetFiles {
    fn repositories(&self, project: Option<&str>, lone: Option<&str>) -> Vec<Repository> {
        let served = match self.read_as::<ipc::RepositoryList>("/repositories", "repository list") {
            Ok(list) => list.repositories,
            Err(why) => {
                Note::warn("the finder could not read the repositories").field("why", why.to_string()).emit();
                return Vec::new();
            }
        };
        let members = project.and_then(|project| match self.read_as::<ipc::Projects>("/projects", "projects") {
            Ok(projects) => projects.projects.into_iter().find(|one| one.id == project).map(|one| one.members.into_iter().map(|member| member.manifest_id.as_str().to_string()).collect()),
            Err(why) => {
                Note::warn("the finder could not read the projects").field("why", why.to_string()).emit();
                None
            }
        });
        chosen(&served, members, lone)
    }

    // Fleet keeps the checkout's listing, and ranks and cuts it to the best 50 for what was typed.
    fn find(&self, repository: &str, query: &str) -> Vec<String> {
        let route = format!("/manifest/files?q={}&manifest_id={}", percent_encoded(query), percent_encoded(repository));
        match self.read_as::<ipc::FilesFound>(&route, "FilesFound") {
            Ok(found) => found.paths,
            Err(why) => {
                Note::warn("the finder could not search a repository's files").field("repository", repository).field("why", why.to_string()).emit();
                Vec::new()
            }
        }
    }

    fn copies(&self, repository: &str) -> Vec<CopyChoice> {
        let route = format!("/worktrees?manifest_id={}", percent_encoded(repository));
        match self.read_as::<ipc::WorktreesHeld>(&route, "WorktreesHeld") {
            Ok(held) => copies_of(&held.slots, repository),
            Err(why) => {
                Note::warn("the viewer could not read the Jobs' copies").field("repository", repository).field("why", why.to_string()).emit();
                copies_of(&[], repository)
            }
        }
    }

    fn read(&self, place: &Place, copy: &Copy) -> Option<Read> {
        let route = format!("/files/read?{}path={}", copy_query(place, copy), percent_encoded(&place.path));
        let answer = match self.read_as::<ipc::FileRead>(&route, "FileRead") {
            Ok(answer) => answer,
            Err(why) => {
                Note::warn("the viewer could not read a file").field("path", place.path.as_str()).field("why", why.to_string()).emit();
                return refused_of(&why);
            }
        };
        let read = read_of(&answer)?;
        self.keep(&answer.version);
        Some(read)
    }

    fn save(&self, place: &Place, copy: &Copy, text: &str, stamp: u64) -> Saved {
        // A stamp this answerer never handed out names no version Fleet could compare.
        let Some(version) = self.versions.lock().ok().and_then(|versions| versions.get(&stamp).cloned()) else { return Saved::Stale };
        let (manifest_id, session_id) = ids_of(place, copy);
        let body = ipc::SaveFile { manifest_id, session_id, path: place.path.clone(), text: text.to_string(), version };
        let answer = serde_json::to_string(&body)
            .map_err(|why| Failed::Unreached(why.to_string()))
            .and_then(|body| self.call("/files/save", Some(body)))
            .and_then(|bytes| ipc::decode::<ipc::FileSaved>("FileSaved", &bytes).map_err(|why| Failed::Unreached(why.to_string())));
        if let Ok(saved) = &answer {
            self.keep(&saved.version);
        }
        saved_of(answer)
    }

    fn start_job(&self, place: &Place) -> Result<SharedString, String> {
        let Root::Repository(repository) = &place.root else { return Err("a file on this Mac is in no repository".into()) };
        let body = ipc::StartJobWithEdit { manifest_id: ipc::ManifestId::carried(repository.clone()), path: place.path.clone() };
        let body = serde_json::to_string(&body).map_err(|why| why.to_string())?;
        let bytes = self.call("/files/start_job", Some(body)).map_err(|why| why.to_string())?;
        let started = ipc::decode::<ipc::JobWithEdit>("JobWithEdit", &bytes).map_err(|why| why.to_string())?;
        // Fleet names the Job; its title is read back rather than made up here.
        let title = self.read_as::<ipc::SessionList>("/sessions", "job list").ok().and_then(|list| list.sessions.into_iter().find(|one| one.id == started.session_id).and_then(|one| one.title));
        Ok(title.unwrap_or_else(|| "a new Job".to_string()).into())
    }
}

/// The stamp the viewer holds for Fleet's version of a file.
fn stamp_of(version: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    version.hash(&mut hasher);
    hasher.finish()
}

/// His checkout names the repository, a Job's copy names the Job, and a file of this Mac names neither.
fn ids_of(place: &Place, copy: &Copy) -> (Option<ipc::ManifestId>, Option<ipc::SessionId>) {
    match (&place.root, copy) {
        (Root::Mac, _) => (None, None),
        (Root::Repository(repository), Copy::Checkout) => (Some(ipc::ManifestId::carried(repository.clone())), None),
        (Root::Repository(_), Copy::Job(job)) => (None, Some(ipc::SessionId::carried(job.clone()))),
    }
}

/// The query's words naming the copy, each ending in `&`; none for a file of this Mac.
fn copy_query(place: &Place, copy: &Copy) -> String {
    match ids_of(place, copy) {
        (Some(manifest), _) => format!("manifest_id={}&", percent_encoded(manifest.as_str())),
        (_, Some(session)) => format!("session_id={}&", percent_encoded(session.as_str())),
        (None, None) => String::new(),
    }
}

/// A file Fleet read, as the viewer shows it; none for a picture whose bytes do not read.
fn read_of(answer: &ipc::FileRead) -> Option<Read> {
    let body = match &answer.file {
        ipc::RepositoryFile::Text { text, .. } => Body::Text(text.clone()),
        ipc::RepositoryFile::Picture { bytes, .. } => {
            let format = files::picture_format(&answer.path)?;
            let bytes = base64::engine::general_purpose::STANDARD.decode(bytes).ok()?;
            Body::Picture(Arc::new(gpui::Image::from_bytes(format, bytes)))
        }
    };
    Some(Read { body, stamp: stamp_of(&answer.version) })
}

/// A file Fleet found but would not show, with why, for the viewer to say; none for a path with no file in the copy.
fn refused_of(why: &Failed) -> Option<Read> {
    let Failed::Refused(refusal) = why else { return None };
    let said = files::refused_for(refusal.code.as_deref()?.strip_prefix("fleet.repository_file_")?)?;
    Some(Read { body: Body::Refused(said), stamp: 0 })
}

/// What a save came to: Fleet's refusal of a file that moved is stale, any other is a failure in Fleet's words.
fn saved_of(answer: Result<ipc::FileSaved, Failed>) -> Saved {
    match answer {
        Ok(saved) => Saved::Kept { stamp: stamp_of(&saved.version), told: saved.told },
        Err(Failed::Refused(refusal)) if refusal.code.as_deref() == Some(CHANGED) => Saved::Stale,
        Err(why) => Saved::Failed(why.to_string()),
    }
}

/// His checkout, then the copy of each Job Fleet hosts in a slot of `repository`'s pool. Fleet serves no branch for
/// his checkout, so its branch is empty.
fn copies_of(slots: &[ipc::WorktreeSlot], repository: &str) -> Vec<CopyChoice> {
    let mut copies = vec![CopyChoice { copy: Copy::Checkout, branch: SharedString::default(), job: None }];
    for slot in slots.iter().filter(|slot| slot.manifest_id.as_str() == repository) {
        // A hosted Job holds its slot under its own id, so its `session_id` reads that slot. A subagent's bay names
        // the Job it began from, whose `session_id` reads another place, and a terminal's names none.
        let ipc::SlotHolding::HostedSession { session_id, session_title } = &slot.held else { continue };
        let Some(branch) = &slot.branch else { continue };
        let copy = Copy::Job(session_id.clone());
        if copies.iter().any(|one| one.copy == copy) {
            continue;
        }
        let title = session_title.clone().unwrap_or_else(|| session_id.clone());
        copies.push(CopyChoice { copy, branch: branch.clone().into(), job: Some(title.into()) });
    }
    copies
}

/// The project's repositories where it names some, else the lone one, else every one served; each named as the title
/// bar's picker names it.
fn chosen(served: &[ipc::RepositorySummary], members: Option<Vec<String>>, lone: Option<&str>) -> Vec<Repository> {
    let named: Vec<Repository> = crate::titlebar::repositories_of(served, &[]).into_iter().filter_map(|one| Some(Repository { id: one.id?.to_string(), name: one.name })).collect();
    let one = |id: &str| named.iter().find(|one| one.id == id).cloned().unwrap_or_else(|| Repository { id: id.to_string(), name: id.to_string().into() });
    if let Some(members) = members {
        let mut ids: Vec<String> = Vec::new();
        for id in members {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        return ids.iter().map(|id| one(id)).collect();
    }
    match lone {
        Some(lone) => vec![one(lone)],
        None => named,
    }
}

#[cfg(test)]
mod tests {
    use super::{chosen, copies_of, read_of, refused_of, saved_of, stamp_of, Failed};
    use crate::file_view::files::{Body, Copy, Saved};
    use crate::refusal::Refusal;

    fn refused(status: u16, code: &str, said: &str) -> Failed {
        Failed::Refused(Refusal { method: "POST", route: "/files/save".into(), status, said: Some(said.into()), code: Some(code.into()), body: None, sent: None, pictures: None })
    }

    #[test]
    fn file_view_fleet_read_maps_text_and_pictures_with_their_stamp() {
        let text: ipc::FileRead = ipc::decode("FileRead", br#"{"path":"/r/src/cart.rs","version":"ab12","file":{"kind":"text","text":"fn main() {}","type":"text/plain"}}"#).unwrap();
        let read = read_of(&text).expect("text reads");
        assert!(matches!(&read.body, Body::Text(body) if body == "fn main() {}"));
        assert_eq!(read.stamp, stamp_of("ab12"));
        // One pixel of PNG, as base64.
        let picture: ipc::FileRead = ipc::decode("FileRead", br#"{"path":"/r/hero.png","version":"cd34","file":{"kind":"picture","bytes":"iVBORw0KGgo=","type":"image/png"}}"#).unwrap();
        assert!(matches!(read_of(&picture).expect("a picture reads").body, Body::Picture(_)));
        let broken: ipc::FileRead = ipc::decode("FileRead", br#"{"path":"/r/hero.png","version":"cd34","file":{"kind":"picture","bytes":"not base64!","type":"image/png"}}"#).unwrap();
        assert!(read_of(&broken).is_none(), "bytes that do not read are no picture");
        assert_ne!(stamp_of("ab12"), stamp_of("cd34"));
    }

    #[test]
    fn file_view_fleet_read_says_why_fleet_would_not_show_a_file() {
        let said = |why: Failed| refused_of(&why).map(|read| match read.body {
            Body::Refused(said) => said,
            _ => "not a refusal",
        });
        assert_eq!(said(refused(422, "fleet.repository_file_too_big", "that file is over 8 MiB")), Some("Too big to open"));
        assert_eq!(said(refused(422, "fleet.repository_file_binary", "that file is not text and not a picture")), Some("Not a text file"));
        assert_eq!(said(refused(500, "fleet.repository_file_unreadable", "permission denied")), Some("Could not be read"));
        assert_eq!(said(refused(422, "fleet.file_not_addressable", "that path is not a file inside the copy named")), None, "no file there is no refusal");
        assert_eq!(said(Failed::Unreached("no Fleet is connected".into())), None);
    }

    #[test]
    fn file_view_fleet_save_maps_kept_stale_and_failed() {
        let kept = ipc::FileSaved { path: "/r/src/cart.rs".into(), version: "ef56".into(), told: true };
        assert_eq!(saved_of(Ok(kept)), Saved::Kept { stamp: stamp_of("ef56"), told: true });
        assert_eq!(saved_of(Err(refused(409, "fleet.file_changed", "The file changed since it was read"))), Saved::Stale);
        assert_eq!(saved_of(Err(refused(422, "fleet.repository_file_too_big", "The file is over 8 MiB"))), Saved::Failed("The file is over 8 MiB".into()));
        assert_eq!(saved_of(Err(Failed::Unreached("no Fleet is connected".into()))), Saved::Failed("no Fleet is connected".into()));
    }

    #[test]
    fn file_view_fleet_copies_are_the_checkout_then_each_hosted_job_of_the_repository() {
        let held: ipc::WorktreesHeld = ipc::decode(
            "WorktreesHeld",
            br#"{"slots":[
                {"manifest_id":"web","slot":1,"path":"/s/1","held":{"state":"hosted_session","session_id":"s-1","session_title":"Checkout page loads twice"},"base":"main","branch":"armada/checkout","warm":true,"closed":false},
                {"manifest_id":"web","slot":2,"path":"/s/2","held":{"state":"free"},"base":"main","warm":true,"closed":false},
                {"manifest_id":"web","slot":3,"path":"/s/3","held":{"state":"session","holder":"zsh (pid 1)","session_id":"s-1"},"base":"main","branch":"armada/sub","warm":true,"closed":false},
                {"manifest_id":"api","slot":1,"path":"/a/1","held":{"state":"hosted_session","session_id":"s-2"},"base":"main","branch":"armada/api","warm":true,"closed":false},
                {"manifest_id":"web","slot":4,"path":"/s/4","held":{"state":"hosted_session","session_id":"s-3"},"base":"main","branch":"armada/s-3","warm":true,"closed":false}
            ]}"#,
        )
        .unwrap();
        let copies = copies_of(&held.slots, "web");
        let seen: Vec<(Copy, &str, Option<&str>)> = copies.iter().map(|one| (one.copy.clone(), one.branch.as_ref(), one.job.as_ref().map(|job| job.as_ref()))).collect();
        assert_eq!(
            seen,
            vec![
                (Copy::Checkout, "", None),
                (Copy::Job("s-1".into()), "armada/checkout", Some("Checkout page loads twice")),
                (Copy::Job("s-3".into()), "armada/s-3", Some("s-3")),
            ]
        );
    }

    #[test]
    fn file_view_fleet_repositories_follow_the_project_then_the_lone_one() {
        let served: ipc::RepositoryList = ipc::decode(
            "RepositoryList",
            br#"{"repositories":[{"root":"/d/sample-web","records_root":"/r","implicit_id":"web"},{"root":"/d/sample-api","records_root":"/r","implicit_id":"api"}]}"#,
        )
        .unwrap();
        let ids = |found: Vec<crate::file_view::files::Repository>| found.into_iter().map(|one| (one.id, one.name.to_string())).collect::<Vec<_>>();
        assert_eq!(ids(chosen(&served.repositories, Some(vec!["api".into(), "api".into()]), Some("web"))), vec![("api".into(), "sample-api".into())]);
        assert_eq!(ids(chosen(&served.repositories, None, Some("web"))), vec![("web".into(), "sample-web".into())]);
        assert_eq!(ids(chosen(&served.repositories, None, None)), vec![("web".into(), "sample-web".into()), ("api".into(), "sample-api".into())]);
    }
}
