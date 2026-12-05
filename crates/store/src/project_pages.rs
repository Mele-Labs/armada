//! A project's pages: one for each idea written in, the notes he adds, and one for each sub project. `docs/practices/protocol/projects.md`,
//! *Pages*.
//!
//! **A page is kept at its newest revision**, with a count of how many times it was written, and its document as the JSON Fleet
//! validated: the store holds the text and reads none of it. An idea's page is kept by the row's id and lists under the project the row
//! is in now, so moving the row moves the page; a sub project's by the sub project's id, titled by the sub project.

use rusqlite::{params, OptionalExtension};

use crate::error::WriteError;
use crate::open::Store;
use crate::projects::{database, Edited};

/// What a page is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptPageKind {
    Idea,
    Note,
    SubProject,
}

impl KeptPageKind {
    fn as_str(self) -> &'static str {
        match self {
            KeptPageKind::Idea => "idea",
            KeptPageKind::Note => "note",
            KeptPageKind::SubProject => "sub_project",
        }
    }

    fn read(written: &str) -> Option<KeptPageKind> {
        match written {
            "idea" => Some(KeptPageKind::Idea),
            "note" => Some(KeptPageKind::Note),
            "sub_project" => Some(KeptPageKind::SubProject),
            _ => None,
        }
    }
}

/// A page without its document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptPageRef {
    pub id: String,
    /// The project it lists under: the row's for an idea's page.
    pub project: String,
    pub kind: KeptPageKind,
    pub title: String,
    /// The idea's row id, for an `idea` page, else empty.
    pub row: String,
    /// The sub project's id, for a `sub_project` page, else empty.
    pub sub_project: String,
    pub revision: u32,
    pub edited_at: String,
    /// The date a `sub_project` page's sub project is meant to release, else none.
    pub release: Option<String>,
}

/// A page and its document, as the JSON it was kept as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptPage {
    pub page: KeptPageRef,
    pub document: String,
}

/// One write of a page. A page not kept yet is made from it, and then `document` and `title` are both needed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptPageWrite {
    pub id: String,
    /// The project it lists under, for a note or a sub project's page. An idea's follows its row.
    pub project: String,
    pub kind: KeptPageKind,
    /// The title to keep, `None` leaving the one it has. A new page without one is untitled.
    pub title: Option<String>,
    pub row: String,
    pub sub_project: String,
    /// The document as JSON, `None` leaving the one it has.
    pub document: Option<String>,
    /// When, as the rest of the store keeps an instant.
    pub at: String,
}

const REF_COLUMNS: &str = "p.id, CASE p.kind WHEN 'idea' THEN COALESCE(r.project_id, '') ELSE p.project END, p.kind,
    CASE p.kind WHEN 'sub_project' THEN COALESCE((SELECT s.name FROM sub_projects s WHERE s.id = p.sub_project), p.title) ELSE p.title END,
    p.row_id, p.sub_project, p.revision, p.edited_at,
    CASE p.kind WHEN 'sub_project' THEN (SELECT s.release FROM sub_projects s WHERE s.id = p.sub_project) END";
const REF_FROM: &str = "project_pages p LEFT JOIN project_rows r ON p.kind = 'idea' AND r.id = p.row_id";

fn read_ref(row: &rusqlite::Row<'_>) -> rusqlite::Result<Option<KeptPageRef>> {
    let kind = KeptPageKind::read(&row.get::<_, String>(2)?);
    Ok(kind.map(|kind| KeptPageRef {
        id: row.get(0).unwrap_or_default(),
        project: row.get(1).unwrap_or_default(),
        kind,
        title: row.get(3).unwrap_or_default(),
        row: row.get(4).unwrap_or_default(),
        sub_project: row.get(5).unwrap_or_default(),
        revision: row.get::<_, i64>(6).unwrap_or(1) as u32,
        edited_at: row.get(7).unwrap_or_default(),
        release: row.get(8).unwrap_or_default(),
    }))
}

impl Store {
    /// The pages of `project`, in the order they were first written.
    pub fn project_pages(&self, project: &str) -> Result<Vec<KeptPageRef>, WriteError> {
        let doing = "reading a project's pages";
        let mut statement = self
            .conn
            .prepare(&format!(
                "SELECT {REF_COLUMNS} FROM {REF_FROM}
                 WHERE (p.kind = 'idea' AND r.project_id = ?1) OR (p.kind != 'idea' AND p.project = ?1) ORDER BY p.rowid"
            ))
            .map_err(database(doing))?;
        let pages = statement
            .query_map(params![project], read_ref)
            .and_then(|rows| rows.collect::<Result<Vec<_>, _>>())
            .map_err(database(doing))?;
        Ok(pages.into_iter().flatten().collect())
    }

    /// The page `id` and its document, `None` where none is kept under it.
    pub fn project_page(&self, id: &str) -> Result<Option<KeptPage>, WriteError> {
        let doing = "reading a project page";
        let found = self
            .conn
            .query_row(&format!("SELECT {REF_COLUMNS}, p.document FROM {REF_FROM} WHERE p.id = ?1"), params![id], |row| {
                Ok((read_ref(row)?, row.get::<_, String>(9)?))
            })
            .optional()
            .map_err(database(doing))?;
        Ok(found.and_then(|(page, document)| page.map(|page| KeptPage { page, document })))
    }

    /// Write a page, made on its first write, and answer it as kept. **A write that changes nothing keeps no revision.** The
    /// title is stamped `edited` and a replayed write leaves one set here since; the document is Fleet's to have judged against
    /// the revision. An idea's page sets the row's `page`.
    pub fn put_project_page(&mut self, write: &KeptPageWrite, edited: Edited) -> Result<KeptPageRef, WriteError> {
        let doing = "keeping a project page";
        let tx = self.conn.transaction().map_err(database(doing))?;
        let kept: Option<(String, String, Option<i64>)> = tx
            .query_row("SELECT title, document, title_at FROM project_pages WHERE id = ?1", params![write.id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .optional()
            .map_err(database(doing))?;
        match kept {
            None => {
                tx.execute(
                    "INSERT INTO project_pages (id, project, kind, title, row_id, sub_project, revision, edited_at, title_at, document)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8, ?9)",
                    params![
                        write.id,
                        write.project,
                        write.kind.as_str(),
                        write.title.clone().unwrap_or_default(),
                        write.row,
                        write.sub_project,
                        write.at,
                        edited.at(),
                        write.document.clone().unwrap_or_default(),
                    ],
                )
                .map_err(database(doing))?;
            }
            Some((title, document, stamped)) => {
                let newer = edited.guarded() == 1 && stamped.unwrap_or(0) > edited.at();
                let title = write.title.as_ref().filter(|new| !newer && **new != title);
                let document = write.document.as_ref().filter(|new| **new != document);
                if title.is_some() || document.is_some() {
                    tx.execute(
                        "UPDATE project_pages SET
                           title = COALESCE(?2, title), title_at = CASE WHEN ?2 IS NOT NULL THEN ?3 ELSE title_at END,
                           document = COALESCE(?4, document), revision = revision + 1, edited_at = ?5
                         WHERE id = ?1",
                        params![write.id, title, edited.at(), document, write.at],
                    )
                    .map_err(database(doing))?;
                }
            }
        }
        if write.kind == KeptPageKind::Idea {
            tx.execute("UPDATE project_rows SET page = 1 WHERE id = ?1", params![write.id]).map_err(database(doing))?;
        }
        let page = tx
            .query_row(&format!("SELECT {REF_COLUMNS} FROM {REF_FROM} WHERE p.id = ?1"), params![write.id], read_ref)
            .map_err(database(doing))?;
        tx.commit().map_err(database(doing))?;
        page.ok_or_else(|| WriteError::Database(crate::error::fault(doing)(rusqlite::Error::QueryReturnedNoRows)))
    }

    /// Take page `id` off, a note's or a sub project's. Whether one was kept under it.
    pub fn remove_project_page(&mut self, id: &str) -> Result<bool, WriteError> {
        self.conn
            .execute("DELETE FROM project_pages WHERE id = ?1", params![id])
            .map(|gone| gone > 0)
            .map_err(database("removing a project page"))
    }
}
