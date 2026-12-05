//! A project's pages: an idea's, a note he adds, a sub project's. `docs/practices/protocol/projects.md`, *Pages*.
//!
//! **A page is a block document**, checked as `write_document` checks one and kept as the text of the document Fleet validated,
//! which the store holds and reads none of. A save names the revision it was made on (`base`), and a save on an older one
//! overwrites nothing. A page on a project another Mac holds is that Mac's: a write goes to it as an act, and a read is refused.

use api::Refusal;
use ipc::blocks::{read_kept, BlockDocument, DocumentTheme};
use ipc::{Instant, NewProjectNote, ProjectAct, ProjectPage, ProjectPageKind, ProjectPageRef, Projects, WriteDocument, WriteProjectPage};
use store::{Edited, KeptPage, KeptPageKind, KeptPageRef, KeptPageWrite, KeptProjects, KeptRowItem, Store};

use crate::daemon::Fleet;
use crate::project_copies::PROJECT_HELD;

/// The project has no page by that id. A 404.
pub const NO_SUCH_PAGE: &str = "fleet.no_such_page";
/// An idea's page goes with its row, so only `remove_project_row` takes it off. A 422.
pub const PAGE_OF_AN_IDEA: &str = "fleet.page_of_an_idea";
/// The save was made on an older revision than the page is at. A 409.
pub const PAGE_MOVED_ON: &str = "fleet.page_moved_on";
/// The write is empty, or its document breaks a rule of a block document. A 422.
pub const PAGE_REFUSED: &str = "fleet.page_document_refused";
/// A sub project's page is titled by the sub project. A 422.
pub const PAGE_TITLE_NOT_SETTABLE: &str = "fleet.page_title_not_settable";
/// A page kept here whose document does not read back. A 500.
const PAGE_UNREAD: &str = "fleet.page_unread";

fn kind_on_the_wire(kind: KeptPageKind) -> ProjectPageKind {
    match kind {
        KeptPageKind::Idea => ProjectPageKind::Idea,
        KeptPageKind::Note => ProjectPageKind::Note,
        KeptPageKind::SubProject => ProjectPageKind::SubProject,
    }
}

pub fn page_ref_on_the_wire(kept: KeptPageRef) -> ProjectPageRef {
    let named = |one: String| Some(one).filter(|one| !one.is_empty());
    ProjectPageRef {
        id: kept.id,
        kind: kind_on_the_wire(kept.kind),
        title: kept.title,
        row: named(kept.row),
        sub_project: named(kept.sub_project),
        revision: kept.revision,
        edited_at: Instant::carried(kept.edited_at),
        release: kept.release,
    }
}

/// The pages of `project` on the wire. A store that cannot be read lists none, as the rest of a project's list does.
pub fn pages_on_the_wire(store: &Store, project: &str) -> Vec<ProjectPageRef> {
    store.project_pages(project).unwrap_or_default().into_iter().map(page_ref_on_the_wire).collect()
}

/// The page `page` of `project` in what `answered` says, a copy's.
fn page_in(answered: &Projects, project: &str, page: &str) -> Option<ProjectPageRef> {
    answered.projects.iter().find(|one| one.id == project)?.pages.iter().find(|one| one.id == page).cloned()
}

/// What a write or a read of a page is about.
struct Target {
    kind: KeptPageKind,
    row: String,
    sub_project: String,
    /// The title a page not written yet takes.
    default_title: String,
    existing: Option<KeptPage>,
}

impl Fleet {
    pub fn copy_read_refused(&self, mac: &str, what: &str) -> Refusal {
        Refusal::IllegalMove(self.project_refusal(PROJECT_HELD, format!("Only Mac {mac} keeps {what}.")))
    }

    fn no_such_page(&self, page: &str) -> Refusal {
        Refusal::NotFound(self.project_refusal(NO_SUCH_PAGE, format!("there is no page {page}")))
    }

    fn page_fault(&self, said: &str) -> Refusal {
        Refusal::Fault(self.project_refusal(PAGE_UNREAD, said))
    }

    /// The page `page` of `project`: the one kept, or what a first write of it makes, which is an idea's by its row's id and a
    /// sub project's by its id.
    fn page_target(&self, store: &Store, kept: &KeptProjects, project: &str, page: &str) -> Result<Target, Refusal> {
        let held = self.project_in(kept, project)?;
        if let Some(found) = store.project_page(page).map_err(|why| self.ledger_fault(why))? {
            if found.page.project != project {
                return Err(self.no_such_page(page));
            }
            return Ok(Target { kind: found.page.kind, row: found.page.row.clone(), sub_project: found.page.sub_project.clone(), default_title: found.page.title.clone(), existing: Some(found) });
        }
        if let Some(KeptRowItem::Task { title, .. }) = held.rows.iter().find(|one| one.id == page).map(|one| &one.item) {
            return Ok(Target { kind: KeptPageKind::Idea, row: page.to_string(), sub_project: String::new(), default_title: title.clone(), existing: None });
        }
        match store.sub_project(page).map_err(|why| self.ledger_fault(why))? {
            Some(sub) if sub.project == project => {
                Ok(Target { kind: KeptPageKind::SubProject, row: String::new(), sub_project: sub.id, default_title: sub.name, existing: None })
            }
            _ => Err(self.no_such_page(page)),
        }
    }

    /// The document a write makes, as the JSON to keep: checked as `write_document` checks one, against the newest revision
    /// for a patch.
    fn page_document(&self, write: &WriteProjectPage, existing: Option<&KeptPage>) -> Result<String, Refusal> {
        let newest = match existing.filter(|found| !found.document.is_empty()) {
            Some(found) => Some(read_kept(found.document.as_bytes()).map_err(|why| self.page_fault(&format!("the page's newest revision does not read: {why}")))?),
            None => None,
        };
        let asked = WriteDocument { name: String::from("page"), document: write.document.clone(), patch: write.patch.clone(), changes: Vec::new(), review: false, session_id: None };
        let document = asked.written(newest.as_ref()).map_err(|problems| {
            Refusal::Unacceptable(self.project_refusal(PAGE_REFUSED, format!("the page was not kept: {}", problems.0.join("; "))))
        })?;
        ipc::encode(&document).map_err(|why| self.page_fault(&why.to_string()))
    }

    /// `write` against `store`, the page `page` of `project` as it is kept now.
    fn page_put(&self, store: &mut Store, kept: &KeptProjects, project: &str, page: &str, write: &WriteProjectPage, edited: Edited) -> Result<ProjectPageRef, Refusal> {
        let target = self.page_target(store, kept, project, page)?;
        if target.kind == KeptPageKind::SubProject && write.title.is_some() {
            return Err(Refusal::Unacceptable(self.project_refusal(PAGE_TITLE_NOT_SETTABLE, "a sub project's page is titled by the sub project")));
        }
        let title = match write.title.as_deref().map(str::trim) {
            Some("") => return Err(self.blank("a page needs a title")),
            other => other.map(str::to_string),
        };
        if let (Some(base), Some(found)) = (write.base, &target.existing) {
            if base < found.page.revision {
                return Err(Refusal::IllegalMove(self.project_refusal(
                    PAGE_MOVED_ON,
                    format!("the page is at revision {} and the save was made on {base}", found.page.revision),
                )));
            }
        }
        let document = match (&write.document, &write.patch) {
            (None, None) => None,
            _ => Some(self.page_document(write, target.existing.as_ref())?),
        };
        if title.is_none() && document.is_none() {
            return Err(Refusal::Unacceptable(self.project_refusal(PAGE_REFUSED, "a write names a title, a document or a patch")));
        }
        let title = title.or_else(|| target.existing.is_none().then(|| target.default_title.clone()));
        let at = self.now().as_str().to_string();
        let put = KeptPageWrite { id: page.to_string(), project: project.to_string(), kind: target.kind, title, row: target.row, sub_project: target.sub_project, document, at };
        store.put_project_page(&put, edited).map(page_ref_on_the_wire).map_err(|why| self.ledger_fault(why))
    }

    /// `write_project_page` run here, the page stamped `edited`: his projects as they are, and the page.
    pub async fn project_page_put(&self, project: String, page: String, write: WriteProjectPage, edited: Edited) -> Result<(Projects, ProjectPageRef), Refusal> {
        let mut put = None;
        let projects = self
            .projects_written(|store, kept| {
                put = Some(self.page_put(store, kept, &project, &page, &write, edited)?);
                Ok(())
            })
            .await?;
        put.map(|one| (projects, one)).ok_or_else(|| self.page_fault("the page was not kept"))
    }

    /// `write_project_page`: run here, or sent to the Mac that holds the project.
    pub async fn project_page_written(&self, project: String, page: String, write: WriteProjectPage) -> Result<ProjectPageRef, Refusal> {
        let Some(mac) = self.copy_of_project(Some(&project)).await? else {
            return self.project_page_put(project, page, write, self.edited_now()).await.map(|(_, one)| one);
        };
        let answered = self.act_on_copy(&mac, ProjectAct::WriteProjectPage { project: project.clone(), page: page.clone(), write }).await?;
        Ok(page_in(&answered, &project, &page).unwrap_or_else(|| self.page_queued(&answered, &project, &page, "")))
    }

    /// What a page whose write waits for its Mac is, before the Mac says: the row's idea page, else a note.
    fn page_queued(&self, answered: &Projects, project: &str, page: &str, title: &str) -> ProjectPageRef {
        let idea = answered.projects.iter().find(|one| one.id == project).is_some_and(|one| one.rows.iter().any(|row| matches!(row, ipc::ProjectRow::Task { id, .. } if id == page)));
        ProjectPageRef {
            id: page.to_string(),
            kind: if idea { ProjectPageKind::Idea } else { ProjectPageKind::Note },
            title: title.to_string(),
            row: idea.then(|| page.to_string()),
            sub_project: None,
            revision: 1,
            edited_at: Instant::carried(self.now().as_str()),
            release: None,
        }
    }

    /// `get_project_page`: the page and its newest revision. A page not written yet is none; a note starts with no blocks.
    pub async fn project_page_read(&self, project: String, page: String) -> Result<ProjectPage, Refusal> {
        if let Some(mac) = self.copy_of_project(Some(&project)).await? {
            return Err(self.copy_read_refused(&mac, "this project's pages"));
        }
        let store = self.store().lock().await;
        let kept = store.projects().map_err(|why| self.ledger_fault(why))?;
        self.project_in(&kept, &project)?;
        let found = store
            .project_page(&page)
            .map_err(|why| self.ledger_fault(why))?
            .filter(|found| found.page.project == project)
            .ok_or_else(|| self.no_such_page(&page))?;
        let document = match found.document.is_empty() {
            true => BlockDocument { title: found.page.title.clone(), kind: String::from("note"), theme: DocumentTheme::default(), changes: Vec::new(), blocks: Vec::new() },
            false => read_kept(found.document.as_bytes()).map_err(|why| self.page_fault(&format!("the page's newest revision does not read: {why}")))?,
        };
        Ok(ProjectPage { page: page_ref_on_the_wire(found.page), document })
    }

    /// `add_project_note` run here under `given`, the id the Mac that made the act minted, or a new one. Where a page is kept
    /// under it already the act was applied before, and that page is answered.
    pub async fn project_note_put(&self, note: NewProjectNote, given: Option<String>, edited: Edited) -> Result<(Projects, ProjectPageRef), Refusal> {
        let title = note.title.trim().to_string();
        if title.is_empty() {
            return Err(self.blank("a note needs a title"));
        }
        let id = match given {
            Some(id) => self.page_id_readable(id)?,
            None => self.minted(),
        };
        let mut put = None;
        let projects = self
            .projects_written(|store, kept| {
                self.project_in(kept, &note.project)?;
                if let Some(found) = store.project_page(&id).map_err(|why| self.ledger_fault(why))? {
                    put = Some(page_ref_on_the_wire(found.page));
                    return Ok(());
                }
                let at = self.now().as_str().to_string();
                let write = KeptPageWrite { id: id.clone(), project: note.project.clone(), kind: KeptPageKind::Note, title: Some(title.clone()), row: String::new(), sub_project: String::new(), document: None, at };
                put = Some(store.put_project_page(&write, edited).map(page_ref_on_the_wire).map_err(|why| self.ledger_fault(why))?);
                Ok(())
            })
            .await?;
        put.map(|one| (projects, one)).ok_or_else(|| self.page_fault("the note was not kept"))
    }

    /// `add_project_note`: run here, or sent to the Mac that holds the project.
    pub async fn project_note_added(&self, note: NewProjectNote) -> Result<ProjectPageRef, Refusal> {
        let Some(mac) = self.copy_of_project(Some(&note.project)).await? else {
            return self.project_note_put(note, None, self.edited_now()).await.map(|(_, one)| one);
        };
        let (id, title, project) = (self.minted(), note.title.trim().to_string(), note.project.clone());
        let answered = self.act_on_copy(&mac, ProjectAct::AddProjectNote { note, id: Some(id.clone()) }).await?;
        Ok(page_in(&answered, &project, &id).unwrap_or_else(|| self.page_queued(&answered, &project, &id, &title)))
    }

    fn page_id_readable(&self, id: String) -> Result<String, Refusal> {
        match !id.is_empty() && id.len() <= 64 && id.chars().all(|one| one.is_ascii_alphanumeric() || one == '-' || one == '_') {
            true => Ok(id),
            false => Err(Refusal::Unacceptable(self.project_refusal(crate::project_copies::ROW_ID_UNREADABLE, "a page id is letters, digits, - and _"))),
        }
    }

    /// `remove_project_page` run here: a note's or a sub project's, and never an idea's, which goes with its row.
    pub async fn project_page_removed_here(&self, project: String, page: String) -> Result<Projects, Refusal> {
        self.projects_written(|store, kept| {
            self.project_in(kept, &project)?;
            let found = store
                .project_page(&page)
                .map_err(|why| self.ledger_fault(why))?
                .filter(|found| found.page.project == project)
                .ok_or_else(|| self.no_such_page(&page))?;
            if found.page.kind == KeptPageKind::Idea {
                return Err(Refusal::Unacceptable(self.project_refusal(PAGE_OF_AN_IDEA, "an idea's page goes with its row: remove the row")));
            }
            store.remove_project_page(&page).map(drop).map_err(|why| self.ledger_fault(why))
        })
        .await
    }

    /// `remove_project_page`: run here, or sent to the Mac that holds the project.
    pub async fn project_page_removed(&self, project: String, page: String) -> Result<Projects, Refusal> {
        match self.copy_of_project(Some(&project)).await? {
            Some(mac) => self.act_on_copy(&mac, ProjectAct::RemoveProjectPage { project, page }).await,
            None => self.project_page_removed_here(project, page).await,
        }
    }
}
