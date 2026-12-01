//! Child Jobs, for a Job that orchestrates: the Jobs it started, as the map of what runs, waits and is done
//! (`job_map_draw.rs` draws it). This is the list the tab is offered by: a Job that started none has no such tab.

use ipc::SessionRecord;

use super::JobView;

impl JobView {
    /// The Jobs this one started, in the order it started them.
    pub(super) fn children_of<'a>(&self, id: &str, cx: &'a gpui::App) -> Vec<&'a SessionRecord> {
        let Some(job) = self.record(id, cx) else { return Vec::new() };
        let all = self.list.read(cx).records();
        job.attachments.iter().filter(|one| one.kind == "started_to").filter_map(|one| all.iter().find(|other| other.id.as_str() == one.target)).collect()
    }
}
