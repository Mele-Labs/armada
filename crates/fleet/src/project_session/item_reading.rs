//! A project's first mate's reading of one of its Jobs' open asks (`read_item`), so Bridge shows its read beside the
//! Job's ask. **Kept apart from the Job's own** `read`, `about_jobs` and `area`, so neither writes over the other: the
//! Job's `waiting_for` keeps a reading on an item whose id stays, and the store drops it when the ask closes. In the first
//! mate's record like any act through the door, and it cannot be undone. `.armada/documents/first-mate.html`.

use api::Refusal;
use ipc::{FirstMateReading, ItemRead, ReadItem, SessionId, WaitingItem, WireError};
use store::KeptFirstMateReading;

use crate::daemon::Fleet;
use crate::session_host::waiting::SESSION_WAITING_JOB;

/// The refusal for a reading that names no ask, or says nothing.
pub const ITEM_READING_REFUSED: &str = "fleet.item_reading_refused";

/// The refusal for a Job that is not one of the project's.
pub const ITEM_READING_ELSEWHERE: &str = "fleet.item_reading_elsewhere";

/// The refusal for an ask that is not open on the Job.
pub const ITEM_READING_CLOSED: &str = "fleet.item_reading_closed";

/// `text` trimmed, empty where there is none.
fn said(text: Option<&str>) -> String {
    text.map(str::trim).unwrap_or_default().to_string()
}

fn reading_of(kept: &KeptFirstMateReading) -> FirstMateReading {
    FirstMateReading {
        read: Some(kept.read.clone()).filter(|read| !read.is_empty()),
        about_jobs: kept.about_jobs.iter().map(SessionId::carried).collect(),
        area: Some(kept.area.clone()).filter(|area| !area.is_empty()),
        at: kept.at.clone(),
    }
}

/// Each open ask drawn with the first mate's reading of it. A reading of an ask no longer open is left out.
pub(crate) fn drawn<const N: usize>(lists: [&mut Vec<WaitingItem>; N], readings: Vec<KeptFirstMateReading>) {
    if readings.is_empty() {
        return;
    }
    for item in lists.into_iter().flat_map(|list| list.iter_mut()) {
        item.first_mate = readings.iter().find(|one| one.item_id == item.id).map(reading_of);
    }
}

impl Fleet {
    /// `read_item`: the first mate's reading of one open ask of a Job of its project, kept in place of any it gave before,
    /// and the Job's row published. **Answers only what was kept**: the Job's whole row weighs more than an agent's answer
    /// may. Nothing is kept for a refusal.
    pub async fn item_read(&self, project: String, read: ReadItem) -> Result<ItemRead, Refusal> {
        let project = self.operator_project_known(&project).await?;
        let job = read.session_id.as_str().trim().to_string();
        let kept = KeptFirstMateReading {
            item_id: read.item.trim().to_string(),
            read: said(read.read.as_deref()),
            about_jobs: read.about_jobs.iter().map(|one| one.as_str().trim().to_string()).filter(|one| !one.is_empty()).collect(),
            area: said(read.area.as_deref()),
            at: self.now().as_str().to_string(),
        };
        let refused = |code: &'static str, why: String| WireError::raised(code, why, self.run_id());
        if kept.item_id.is_empty() {
            return Err(Refusal::Unacceptable(refused(ITEM_READING_REFUSED, "nothing was kept: name the ask in `item`".into())));
        }
        if kept.read.is_empty() && kept.about_jobs.is_empty() && kept.area.is_empty() {
            return Err(Refusal::Unacceptable(refused(ITEM_READING_REFUSED, "nothing was kept: give a `read`, `about_jobs` or an `area`".into())));
        }
        if self.project_of_job(&job).await.as_deref() != Some(project.as_str()) {
            return Err(Refusal::NotFound(refused(ITEM_READING_ELSEWHERE, format!("nothing was kept: project {project} has no Job {job}"))));
        }
        let mut store = self.store().lock().await;
        if let Some(unknown) = kept.about_jobs.iter().find(|one| store.session(one).ok().flatten().is_none()) {
            return Err(self.hosted_refusal(SESSION_WAITING_JOB, &format!("Refused: no Job is named {unknown}. Call read_item again with Jobs Fleet knows in about_jobs.")));
        }
        let session = store
            .session(&job)
            .map_err(|why| self.ledger_fault(why))?
            .ok_or_else(|| Refusal::NotFound(refused(ITEM_READING_ELSEWHERE, format!("nothing was kept: project {project} has no Job {job}"))))?;
        let now = self.ledger_built(&session, self.ledger_reads(&store, &session)?);
        let open: Vec<&str> = now.waiting_for.iter().chain(&now.with_parent).chain(&now.with_first_mate).map(|one| one.id.as_str()).collect();
        if !open.contains(&kept.item_id.as_str()) {
            let asks = if open.is_empty() { String::from("none") } else { open.join(", ") };
            return Err(Refusal::Unacceptable(refused(
                ITEM_READING_CLOSED,
                format!("nothing was kept: {} is not an open ask of Job {job}. Its open asks are {asks}", kept.item_id),
            )));
        }
        store.keep_first_mate_reading(&job, &kept).map_err(|why| self.ledger_fault(why))?;
        let record = self.ledger_row(&store, &session)?;
        drop(store);
        self.publish(ipc::Event::SessionChanged(record));
        Ok(ItemRead { session_id: SessionId::carried(job), item: kept.item_id.clone(), reading: reading_of(&kept) })
    }
}
