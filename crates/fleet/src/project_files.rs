//! His projects as files, kept where he chose for each: this Mac, a synced folder or the cloud, and
//! **never a repository**. A project's members and name are the file's, and the store keeps only his
//! order and the last name it saw, shown when the place cannot be read.
//!
//! | place | the file |
//! |---|---|
//! | `this_mac` | `projects/<id>.yml` under Kit's folder |
//! | `synced` | the same under the folder he named |
//! | `cloud`, a bucket | `<prefix>/projects/<id>.yml` |
//! | `cloud`, Armada's store | the same as `this_mac`, as a repository's runs fall back |
//!
//! **Fleet reads every project at start and after every write of one, and holds them**
//! ([`Fleet::projects_held`]), so a lifecycle read never waits on a bucket. A place that cannot be
//! read leaves that project's file out with the reason and stops nothing: Fleet runs without it.

internal! {
mod built_in;
mod migrating;
}

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

use api::Refusal;
use config::{parse_project, project_text, ProjectLeftOut, ProjectPlace, ProjectWritten, Projects};
use core_model::{Folder, ManifestId as Repository, Member, Project, ScopeId, Title, Ulid};
use ipc::{ProjectMember, RunCloud, RunPlace};
use store::KeptPlace;

use crate::daemon::Fleet;
use crate::piece_places::files_in;
use crate::run_memory::{cloud, place_word, places};

/// A project's file could not be written, or removed, a 500; or it would not read, so it is not
/// written over, a 422.
pub const UNWRITABLE: &str = "fleet.project_unwritable";
/// A Job was started for a project that does not hold its repository. A 422.
pub const NOT_MEMBER: &str = "fleet.project_not_member";
/// A Job was started for a project whose file did not read, so Fleet cannot say what it holds. A 422.
pub const UNREADABLE: &str = "fleet.project_unreadable";
/// The members given do not make a project: a folder that is not a path inside its repository, a member
/// listed twice, a whole repository beside a folder of it, or anything else that would leave a file that does not
/// read, such as a member with no repository. A 422, and nothing is written.
pub const MALFORMED: &str = "fleet.project_malformed";
/// The place chosen for a project cannot be used. A 422.
pub const PLACE_REFUSED: &str = "fleet.project_place_refused";
pub use crate::projects::NO_SUCH_PROJECT as NO_SUCH;

/// The projects as last read, and whether a read has finished. A `std` lock, never held across an `.await`.
#[derive(Default)]
pub struct Held(RwLock<Arc<Projects>>, AtomicBool);

/// Whether `id` may name a file: no separator, and not a dot-file.
pub fn file_safe(id: &str) -> bool {
    !id.is_empty() && !id.starts_with('.') && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn place_of_file(place: RunPlace) -> ProjectPlace {
    match place {
        RunPlace::Synced => ProjectPlace::Synced,
        RunPlace::Cloud => ProjectPlace::Cloud,
        RunPlace::ThisMac | RunPlace::Repository => ProjectPlace::ThisMac,
    }
}

impl Fleet {
    pub fn kit_folder(&self) -> PathBuf {
        PathBuf::from(&self.host().kit_home)
    }

    /// The projects as Fleet last read them. **Empty until the first read**, which `reconcile` makes.
    pub fn projects_held(&self) -> Arc<Projects> {
        Arc::clone(&self.project_files().0.read().unwrap_or_else(std::sync::PoisonError::into_inner))
    }

    /// [`Fleet::projects_held`], read first where no read has finished, so an ask that comes before
    /// `reconcile` reads them is not answered with every project unread.
    pub async fn projects_held_read(&self) -> Arc<Projects> {
        if self.project_files().1.load(Ordering::Acquire) {
            return self.projects_held();
        }
        self.projects_read().await.0
    }

    fn project_unwritable(&self, named: &str, why: impl std::fmt::Display) -> Refusal {
        Refusal::Fault(self.project_refusal(UNWRITABLE, format!("{named} could not be written: {why}")))
    }

    /// Where the file of project `id` is, from the place chosen for it.
    pub async fn project_kept(&self, id: &str) -> Result<(ProjectPlace, places::Where), Refusal> {
        let held = self.store().lock().await.project_place(id).map_err(|why| self.ledger_fault(why))?;
        let (place, at) = places::where_kept(&self.kit_folder(), held.as_ref());
        Ok((place_of_file(place), at))
    }

    /// Every project Fleet can see, read again and held: one for each row of his order, from the
    /// place chosen for it, and the files in Kit's folder that no row names. **Never refuses**:
    /// a file that will not read is set aside with the reason. The names the store last saw are
    /// brought level with the files'. Where what is held moved, published as `projects.changed`, so a
    /// Bridge that was answered before the read is told.
    pub async fn projects_reload(&self) -> Arc<Projects> {
        let (projects, moved) = self.projects_read().await;
        if moved {
            self.projects_published().await;
        }
        projects
    }

    /// [`Fleet::projects_reload`] told to nobody, and whether what is held moved. **For a caller that
    /// publishes itself**, and for the wire answer, which `projects_reload` would otherwise call back into.
    pub async fn projects_read(&self) -> (Arc<Projects>, bool) {
        let (projects, moved) = self.projects_read_once().await;
        // **A store named before a project picked a login takes the profile enrolled at it**, and what was written
        // is read once more. Once, so a place that reads back what it was not given cannot loop.
        if self.store_logins_carried(&projects).await {
            return (self.projects_read_once().await.0, true);
        }
        (projects, moved)
    }

    async fn projects_read_once(&self) -> (Arc<Projects>, bool) {
        let rows: Vec<(String, String, Option<KeptPlace>)> = {
            let store = self.store().lock().await;
            let kept = store.projects().map(|kept| kept.projects).unwrap_or_default();
            kept.into_iter()
                .map(|one| {
                    let place = store.project_place(&one.id).ok().flatten();
                    (one.id, one.name, place)
                })
                .collect()
        };
        let kit = self.kit_folder();
        let (mut written, mut unread) = (Vec::new(), Vec::new());
        for (id, _, held) in &rows {
            let (place, at) = places::where_kept(&kit, held.as_ref());
            let place = place_of_file(place);
            if !file_safe(id) {
                unread.push(ProjectLeftOut::new(place, PathBuf::from(id), String::from("its id cannot name a file")));
                continue;
            }
            match at {
                places::Where::Folder(base) => {
                    let path = places::project_file(&base, id);
                    match tokio::fs::read_to_string(&path).await {
                        Ok(text) => written.push(ProjectWritten::new(place, path, text)),
                        Err(why) if why.kind() == std::io::ErrorKind::NotFound => {
                            unread.push(ProjectLeftOut::new(place, path, String::from("the file is not there")))
                        }
                        Err(why) => unread.push(ProjectLeftOut::new(place, path.clone(), format!("{} could not be read: {why}", path.display()))),
                    }
                }
                places::Where::Bucket(address, _) => {
                    let object = places::project_object(id);
                    let (reaching, at) = (Arc::clone(self.reaching()), object.clone());
                    match cloud::blocking(move || reaching.bucket(&address)?.get(&at)).await {
                        Ok(Some(bytes)) => match String::from_utf8(bytes) {
                            Ok(text) => written.push(ProjectWritten::new(place, PathBuf::from(object), text)),
                            Err(_) => unread.push(ProjectLeftOut::new(place, PathBuf::from(object), String::from("is not text"))),
                        },
                        Ok(None) => unread.push(ProjectLeftOut::new(place, PathBuf::from(object), String::from("the object is not there"))),
                        Err(fault) => unread.push(ProjectLeftOut::new(place, PathBuf::from(object), fault.said().to_string())),
                    }
                }
                places::Where::Nowhere(why) => unread.push(ProjectLeftOut::new(place, PathBuf::from(places::project_object(id)), why)),
            }
        }
        let named = |path: &std::path::Path| path.file_stem().and_then(|stem| stem.to_str()).map(str::to_string);
        for file in files_in(&kit.join(places::PROJECTS), config::PieceWritten::in_kit) {
            if named(file.path()).is_some_and(|stem| rows.iter().all(|(id, _, _)| id != &stem)) {
                written.push(ProjectWritten::new(ProjectPlace::ThisMac, file.path().to_path_buf(), file.text().to_string()));
            }
        }
        let projects = Arc::new(Projects::of(written, unread));
        {
            let mut store = self.store().lock().await;
            for (id, name, _) in &rows {
                let read = ScopeId::new(id).ok().and_then(|scope| projects.get(&scope).map(|one| one.name().as_str().to_string()));
                if let Some(read) = read.filter(|read| read != name) {
                    let _ = store.rename_project(id, &read);
                }
            }
        }
        let before = self.projects_held();
        *self.project_files().0.write().unwrap_or_else(std::sync::PoisonError::into_inner) = Arc::clone(&projects);
        self.project_files().1.store(true, Ordering::Release);
        let moved = before.files() != projects.files() || before.left_out() != projects.left_out();
        // A repository whose projects changed runs a different set of workflows: the copies each project keeps are
        // read for the projects that hold it. **Only those whose projects moved**, so a read that moved nothing
        // does not read every repository's folders again.
        for served in self.repositories().served() {
            let held_by = |held: &Projects| -> Vec<ScopeId> { held.holding(served.manifest().id()).into_iter().map(|one| one.id().clone()).collect() };
            if held_by(&before) != held_by(&projects) {
                self.project_copies_read_again(&served);
            }
        }
        (projects, moved)
    }

    /// Write `project` as the file its place keeps. **The staged write**, over a temporary file.
    pub async fn project_stored(&self, project: &Project) -> Result<(), Refusal> {
        let held = self.store().lock().await.project_place(project.id().as_str()).map_err(|why| self.ledger_fault(why))?;
        self.project_stored_at(project, held.as_ref()).await
    }

    /// Write `project` as the file the place `held` keeps, which is chosen and not yet recorded.
    pub async fn project_stored_at(&self, project: &Project, held: Option<&KeptPlace>) -> Result<(), Refusal> {
        let id = project.id().as_str().to_string();
        if !file_safe(&id) {
            return Err(self.project_unwritable(&id, "its id cannot name a file"));
        }
        let text = project_text(project).map_err(|why| self.project_unwritable(&id, why))?;
        // **A file that would not read is never written**: the text is read back by the rules a load reads it by, so
        // no caller can leave a project Fleet then drops, as an empty member once did.
        if let Err(why) = parse_project(std::path::Path::new(&format!("{id}.yml")), &text) {
            return Err(Refusal::Unacceptable(self.project_refusal(MALFORMED, format!("The project {id} was not written, since its file would not read: {why}"))));
        }
        match places::where_kept(&self.kit_folder(), held).1 {
            places::Where::Folder(base) => {
                let path = places::project_file(&base, &id);
                let named = path.display().to_string();
                tokio::task::spawn_blocking(move || crate::piece_saving::write_over(&path, &text))
                    .await
                    .map_err(|why| self.project_unwritable(&named, why))?
                    .map_err(|why| self.project_unwritable(&named, why))
            }
            places::Where::Bucket(address, _) => {
                let object = places::project_object(&id);
                let (reaching, at) = (Arc::clone(self.reaching()), object.clone());
                cloud::blocking(move || reaching.bucket(&address)?.put(&at, text.as_bytes()))
                    .await
                    .map_err(|fault| Refusal::Unacceptable(self.project_refusal(fault.code(), fault.said().to_string())))
            }
            places::Where::Nowhere(why) => Err(self.project_unwritable(&format!("The project {id}"), why)),
        }
    }

    /// Take the file of project `id` away wherever it is kept: Kit's, a synced folder and a bucket. `Some` names a
    /// bucket's file that stayed because the bucket refused the delete, which does not stop the act.
    pub async fn project_file_removed_everywhere(&self, id: &str) -> Result<Option<ipc::ProjectLeftOut>, Refusal> {
        self.project_file_taken_away(id).await
    }

    async fn project_file_taken_away(&self, id: &str) -> Result<Option<ipc::ProjectLeftOut>, Refusal> {
        let (_, at) = self.project_kept(id).await?;
        let base = match at {
            places::Where::Folder(base) => base,
            places::Where::Bucket(address, _) => return Ok(self.bucket_file_removed(&address, id).await),
            places::Where::Nowhere(_) => return Ok(None),
        };
        if !file_safe(id) {
            return Ok(None);
        }
        let path = places::project_file(&base, id);
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(None),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(why) => Err(self.project_unwritable(&path.display().to_string(), why)),
        }
    }

    /// Delete project `id`'s object from the bucket at `address`. **A bucket that refuses does not stop the act**: the
    /// object stays, and what is returned says so with the bucket's words.
    async fn bucket_file_removed(&self, address: &adapters::BucketAddress, id: &str) -> Option<ipc::ProjectLeftOut> {
        let (reaching, address, object) = (Arc::clone(self.reaching()), address.clone(), places::project_object(id));
        let at = object.clone();
        match cloud::blocking(move || reaching.bucket(&address)?.delete(&at)).await {
            Ok(()) => None,
            Err(fault) => Some(ipc::ProjectLeftOut { place: RunPlace::Cloud, path: object, why: fault.said().to_string() }),
        }
    }

    /// The project `id` a Job in `repository` is started for, or a refusal before anything is made: a 404
    /// `fleet.no_such_project` where he has none by that id, a 422 `fleet.project_not_member` where it does not
    /// hold the repository, and a 422 `fleet.project_unreadable` where its file did not read and Fleet cannot say.
    /// **A copy of another Mac's project takes it where the copy lists the repository**, and is otherwise a 422
    /// `fleet.project_copy_not_member`.
    pub async fn project_started_for(&self, id: &str, repository: &str) -> Result<String, Refusal> {
        let named = ScopeId::new(id).ok();
        let read = named.as_ref().and_then(|scope| self.projects_held().get(scope).cloned());
        let kept = self.store().lock().await.projects().map_err(|why| self.ledger_fault(why))?;
        if read.is_none() && !kept.projects.iter().any(|one| one.id == id) {
            // A copy of another Mac's project takes a Job as a move into it does, in a repository it lists as shown.
            if let Some(copy) = self.project_copies().await?.into_iter().find(|one| one.id == id) {
                return match copy.members.iter().any(|one| one.manifest_id.as_str() == repository) {
                    true => Ok(id.to_string()),
                    false => Err(self.copy_not_member(repository)),
                };
            }
            return Err(Refusal::NotFound(self.project_refusal(NO_SUCH, format!("Fleet holds no project {id}"))));
        }
        let not_member = |said: String| Refusal::Unacceptable(self.project_refusal(NOT_MEMBER, said));
        match read {
            Some(project) if project.holds(&Repository::carried(Ulid::carried(repository))) => Ok(id.to_string()),
            Some(project) => Err(not_member(format!(
                "`{}` is not a member of the project {}, so a Job in it cannot be for it",
                repository,
                project.name().as_str()
            ))),
            None => Err(Refusal::Unacceptable(self.project_refusal(
                UNREADABLE,
                format!("The file of project {id} did not read, so Fleet cannot say that `{repository}` is a member"),
            ))),
        }
    }

    /// `start`, with the one project that holds its repository where it names none, is not rooted and has a
    /// repository. A fork, a handoff and a Job an agent starts keep their own rules and do not come here.
    pub async fn start_in_its_only_project(&self, mut start: ipc::StartSession) -> ipc::StartSession {
        let named = start.project.as_deref().is_some_and(|one| !one.trim().is_empty());
        if !named && start.root.is_none() && start.fork.is_none() {
            if let Ok(served) = self.served_named(Some(&start.manifest_id)) {
                start.project = self.only_project_holding(served.manifest().id().as_str()).await;
            }
        }
        start
    }

    /// The project a Job in `repository` is in when its start names none: the one project that holds it, his own
    /// or a copy of another Mac's that lists it, or `None` where none does or more than one. Copies that do not
    /// read count as none.
    pub async fn only_project_holding(&self, repository: &str) -> Option<String> {
        let held = self.projects_held();
        let mut holders: Vec<String> =
            held.holding(&Repository::carried(Ulid::carried(repository))).iter().map(|one| one.id().as_str().to_string()).collect();
        let copies = self.project_copies().await.unwrap_or_default();
        for copy in copies.into_iter().filter(|copy| copy.members.iter().any(|one| one.manifest_id.as_str() == repository)) {
            if !holders.contains(&copy.id) {
                holders.push(copy.id);
            }
        }
        match holders.as_slice() {
            [only] => Some(only.clone()),
            _ => None,
        }
    }

    /// The repositories project `id` holds, or a copy of another Mac's lists, a folder member counting as its repository: a 404
    /// `fleet.no_such_project` where he has none by that id, and a 422 `fleet.project_unreadable`
    /// where its file did not read and Fleet cannot say.
    pub async fn project_repositories(&self, id: &str) -> Result<Vec<Repository>, Refusal> {
        let named = ScopeId::new(id).ok();
        if let Some(project) = named.as_ref().and_then(|scope| self.projects_held().get(scope).cloned()) {
            return Ok(project.repositories().into_iter().cloned().collect());
        }
        let kept = self.store().lock().await.projects().map_err(|why| self.ledger_fault(why))?;
        if kept.projects.iter().any(|one| one.id == id) {
            Err(Refusal::Unacceptable(
                self.project_refusal(UNREADABLE, format!("The file of project {id} did not read, so Fleet cannot say what it holds")),
            ))
        } else if let Some(copy) = self.copy_read(id).await {
            Ok(copy.repositories().into_iter().cloned().collect())
        } else {
            Err(Refusal::NotFound(self.project_refusal(NO_SUCH, format!("Fleet holds no project {id}"))))
        }
    }

    /// The members a person wrote, or the first thing wrong with them: a 422 `fleet.project_malformed`.
    pub fn members_read(&self, written: &[ProjectMember]) -> Result<Vec<Member>, Refusal> {
        let malformed = |said: String| Refusal::Unacceptable(self.project_refusal(MALFORMED, said));
        written
            .iter()
            .map(|member| {
                let repository = Repository::carried(Ulid::carried(member.manifest_id.as_str().trim()));
                match member.folder.as_deref() {
                    None => Ok(Member::whole(repository)),
                    Some(folder) => Folder::new(folder)
                        .map(|folder| Member::folder(repository, folder))
                        .map_err(|why| malformed(format!("the folder `{folder}` of `{}`: {why}", member.manifest_id.as_str()))),
                }
            })
            .collect()
    }

    /// The project `id` named `name` with `members`: a 422 `fleet.project_blank` for a blank name and
    /// `fleet.project_malformed` for members that do not make a project.
    pub fn project_declared(&self, id: &str, name: &str, members: Vec<Member>) -> Result<Project, Refusal> {
        let blank = || Refusal::Unacceptable(self.project_refusal(crate::projects::BLANK, "a project needs a name"));
        let (scope, title) = (ScopeId::new(id).map_err(|_| blank())?, Title::new(name).map_err(|_| blank())?);
        Project::declared(scope, title, members)
            .map_err(|why| Refusal::Unacceptable(self.project_refusal(MALFORMED, why.to_string())))
    }

    /// The project `id` as its file reads, or a 422 where the file would not read: **a file that will not
    /// read is not written over**, so the project keeps what it had.
    pub fn project_read(&self, id: &str) -> Result<Project, Refusal> {
        ScopeId::new(id).ok().and_then(|scope| self.projects_held().get(&scope).cloned()).ok_or_else(|| {
            Refusal::Unacceptable(self.project_refusal(
                UNWRITABLE,
                format!("The file of project {id} did not read, so it is not written over and nothing of it changes"),
            ))
        })
    }

    /// `place` as chosen for a project, or why it cannot be: **`repository` is refused**, a folder that is not
    /// there, a cloud with no address, a bucket that cannot be reached. Nothing is written.
    pub async fn project_place_chosen(
        &self,
        id: &str,
        place: RunPlace,
        synced_folder: Option<String>,
        cloud: Option<RunCloud>,
    ) -> Result<KeptPlace, Refusal> {
        let refused = |said: String| Refusal::Unacceptable(self.project_refusal(PLACE_REFUSED, said));
        if place == RunPlace::Repository {
            return Err(refused(String::from("a project is not kept in a repository: choose this Mac, a synced folder or the cloud")));
        }
        let picked = places::place_chosen(place, synced_folder.as_deref(), cloud.as_ref()).map_err(refused)?;
        let chosen = KeptPlace {
            place: place_word(place).to_string(),
            synced_folder: picked.folder.clone(),
            cloud: picked.cloud.as_ref().map(cloud::Target::text),
        };
        if let places::Where::Bucket(address, _) = places::where_kept(&self.kit_folder(), Some(&chosen)).1 {
            let (reaching, at) = (Arc::clone(self.reaching()), places::project_object(id));
            cloud::blocking(move || reaching.bucket(&address)?.get(&at))
                .await
                .map_err(|fault| Refusal::Unacceptable(self.project_refusal(fault.code(), fault.said().to_string())))?;
        }
        Ok(chosen)
    }

    /// Write `project` at the place `chosen` and record the choice. **The old place's file is taken away**, Kit's, a
    /// synced folder's and a bucket's, unless the new place keeps it at the same path. `Some` names a file that stayed:
    /// the bucket refused the delete, or the folder would not let it go. Neither stops the move.
    pub async fn project_relocated(&self, project: &Project, chosen: &KeptPlace) -> Result<Option<ipc::ProjectLeftOut>, Refusal> {
        let id = project.id().as_str();
        let (was_place, was) = self.project_kept(id).await?;
        // The old place stays unless the new one takes the file.
        self.project_stored_at(project, Some(chosen)).await?;
        self.store()
            .lock()
            .await
            .set_project_place(id, &chosen.place, chosen.synced_folder.as_deref(), chosen.cloud.as_deref())
            .map_err(|why| self.ledger_fault(why))?;
        let (_, now) = self.project_kept(id).await?;
        Ok(match (was, now) {
            (places::Where::Folder(old), now) => {
                let old = places::project_file(&old, id);
                if matches!(now, places::Where::Folder(now) if places::project_file(&now, id) == old) {
                    return Ok(None);
                }
                match std::fs::remove_file(&old) {
                    Err(why) if why.kind() != std::io::ErrorKind::NotFound => {
                        let place = if was_place == ProjectPlace::ThisMac { RunPlace::ThisMac } else { RunPlace::Synced };
                        Some(ipc::ProjectLeftOut { place, path: old.display().to_string(), why: why.to_string() })
                    }
                    _ => None,
                }
            }
            (places::Where::Bucket(address, _), now) => {
                if matches!(&now, places::Where::Bucket(now, _) if *now == address) {
                    return Ok(None);
                }
                self.bucket_file_removed(&address, id).await
            }
            (places::Where::Nowhere(_), _) => None,
        })
    }

    /// Choose where project `id`'s file is kept, write it there, and read every project again.
    /// **`repository` is refused**: a project is not kept in one. `Some` names the old file that stayed.
    pub async fn project_place_set(
        &self,
        id: &str,
        place: RunPlace,
        synced_folder: Option<String>,
        cloud: Option<RunCloud>,
    ) -> Result<Option<ipc::ProjectLeftOut>, Refusal> {
        let chosen = self.project_place_chosen(id, place, synced_folder, cloud).await?;
        let project = ScopeId::new(id).ok().and_then(|scope| self.projects_held().get(&scope).cloned()).ok_or_else(|| {
            Refusal::NotFound(self.project_refusal(NO_SUCH, format!("Fleet holds no project {id} that reads, so it is not moved")))
        })?;
        let left = self.project_relocated(&project, &chosen).await?;
        self.projects_reload().await;
        Ok(left)
    }
}
