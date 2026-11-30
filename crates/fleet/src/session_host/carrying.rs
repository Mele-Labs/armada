//! What the person was reviewing on a Job handed on, kept on the Job that takes its place: every
//! sketch, walk, draft and file it showed him, with his verdicts. `docs/concepts/session/a-handed-off-job.md`.
//!
//! **To him a hand is one Job** (armada-g7ql, 5 Nov 2026: the sketches he was deciding on went with the
//! old Job). A sketch keeps its verdict on its own row, so the row is enough. A walk's and a draft's
//! live on the thread, the window and draft rows and his Approve, so those rows come too, under the
//! ids they had, which the artifact rows and his dismissals name. Pages are carried apart, by
//! `pages_carried`. **The old Job keeps its own**, so a hand undone has lost nothing.

use std::path::{Path, PathBuf};

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};
use ipc::{SessionRow, SessionVoice};
use store::{Holder, KeptAttachment};

use super::answers_kept::ANSWER;
use super::document_answers::is_document;
use super::drafting::PR_DRAFT;
use super::walking::approved_address;
use crate::daemon::Fleet;

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// Job `new` took the place of `old`: it holds each of `old`'s artifacts but its pages, with their
    /// revisions copied to its own folders, his answers, what he dismissed, archived and last read, and
    /// the thread rows a walk's or a draft's verdict is read from.
    pub(super) async fn reviews_carried(&self, old: &str, new: &str) {
        let rows = self.rows_of(old).await.unwrap_or_default();
        let (held, dismissed, seen, archived) = {
            let store = self.store().lock().await;
            (
                store.attachments_of(&Holder::session(old)).unwrap_or_default(),
                store.dismissed_waiting(old).unwrap_or_default(),
                store.artifact_seen(old).unwrap_or_default(),
                store.artifact_archives(old).unwrap_or_default(),
            )
        };
        let carried: Vec<KeptAttachment> = held.into_iter().filter(carries).collect();
        let root = PathBuf::from(&self.host().attachments_dir);
        let mut moved = Vec::with_capacity(carried.len());
        for one in carried {
            let mut detail = one.detail.clone();
            if let Some(revisions) = one.detail.get("revisions").and_then(|said| ipc::decode::<Vec<String>>("revisions", said.as_bytes()).ok()) {
                let (root, old, new) = (root.clone(), old.to_string(), new.to_string());
                let copied = tokio::task::spawn_blocking(move || revisions_copied(&root, &old, &new, &revisions)).await;
                if let Some(encoded) = copied.ok().and_then(|copied| ipc::encode(&copied).ok()) {
                    detail.insert("revisions".to_string(), encoded);
                }
            }
            moved.push(KeptAttachment { holder: Holder::session(new), detail, ..one });
        }
        let targets: Vec<&str> = moved.iter().filter(|one| one.kind == "artifact").map(|one| one.target.as_str()).collect();
        let mut store = self.store().lock().await;
        for one in &moved {
            let _ = store.attach(one, false);
        }
        // His dismissals name items, not artifacts: a page's is carried with its new address by `pages_carried`.
        for item in dismissed.iter().filter(|item| !item.starts_with(ipc::DOCUMENT_ITEM_PREFIX)) {
            let _ = store.dismiss_waiting(new, item);
        }
        for kept in seen.iter().filter(|one| targets.contains(&one.artifact.as_str())) {
            let _ = store.keep_artifact_seen(new, &kept.artifact, kept.revision);
        }
        for kept in archived.iter().filter(|one| targets.contains(&one.artifact.as_str())) {
            let _ = store.archive_artifact(new, kept);
        }
        for row in rows.iter().filter(|row| holds_a_verdict(row)) {
            if let Ok(body) = ipc::encode(row) {
                let _ = store.keep_session_row(new, row.id(), &body);
            }
        }
    }
}

/// The rows a hand carries: every artifact but a page, his answers, and an open draft's link to its pull request.
fn carries(one: &KeptAttachment) -> bool {
    match one.kind.as_str() {
        "artifact" => !is_document(&one.detail),
        kind => kind == ANSWER || kind == PR_DRAFT,
    }
}

/// A thread row a carried artifact is read through: a walk shown, a question put on its page, a draft,
/// and his Approve or Ship it of a walk.
fn holds_a_verdict(row: &SessionRow) -> bool {
    match row {
        SessionRow::Window { .. } | SessionRow::WindowAsk { .. } | SessionRow::Draft { .. } => true,
        SessionRow::Message { from: SessionVoice::You, text, .. } => approved_address(text).is_some(),
        _ => false,
    }
}

/// Each revision under Fleet's attachments folder copied to the same place under `new`'s id, so the next
/// revision `new` keeps follows them. A path elsewhere, or one that will not copy, is named as it was.
fn revisions_copied(root: &Path, old: &str, new: &str, revisions: &[String]) -> Vec<String> {
    revisions
        .iter()
        .map(|path| {
            let Some(moved) = moved_to(root, old, new, Path::new(path)) else { return path.clone() };
            let copied = moved.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::copy(path, &moved));
            match copied {
                Ok(_) => moved.to_string_lossy().into_owned(),
                Err(_) => path.clone(),
            }
        })
        .collect()
}

/// `path`, `<root>/<form>/<old>/…`, as `<root>/<form>/<new>/…`.
fn moved_to(root: &Path, old: &str, new: &str, path: &Path) -> Option<PathBuf> {
    let mut parts = path.strip_prefix(root).ok()?.components();
    let form = parts.next()?;
    (parts.next()?.as_os_str() == old).then(|| root.join(form).join(new).join(parts.as_path()))
}

#[cfg(test)]
mod tests {
    use super::moved_to;
    use std::path::{Path, PathBuf};

    #[test]
    fn a_revision_moves_under_the_new_jobs_id_and_one_elsewhere_stays() {
        let root = Path::new("/fleet/attachments");
        let kept = Path::new("/fleet/attachments/sketches/old/ab12/1.json");
        assert_eq!(moved_to(root, "old", "new", kept), Some(PathBuf::from("/fleet/attachments/sketches/new/ab12/1.json")));
        assert_eq!(moved_to(root, "old", "new", Path::new("/fleet/attachments/sketches/other/ab12/1.json")), None);
        assert_eq!(moved_to(root, "old", "new", Path::new("/elsewhere/old/1.json")), None);
    }
}
