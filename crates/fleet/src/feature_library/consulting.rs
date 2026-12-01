//! The documents and tickets a Job read, filed under the features it then changed: Fleet's half. `fleet_feature_library::consulting`
//! keeps and links them; what stays here is asking `adapters::consulted` whether a call was a read of a doc or a ticket, and which
//! projects hold the Job's repository.

use adapters::{Consulted, ConsultedKind};
use store::{feature_link_kind, Store, WriteError};

use crate::daemon::Fleet;

pub use fleet_feature_library::consulting::{cut, GIST_MOST, READ};

impl Fleet {
    /// A read the mod heard: kept where it is a doc or a ticket, and nothing otherwise. **Kept for any Job**, since the
    /// project's library is read when a write links it.
    pub fn feature_read_kept(&self, store: &mut Store, job: &str, tool: &str, target: &str, title: &str, gist: &str) -> Result<(), WriteError> {
        let Some(Consulted { kind, target }) = adapters::consulted(tool, target) else {
            return Ok(());
        };
        let kind = match kind {
            ConsultedKind::Doc => feature_link_kind::DOC,
            ConsultedKind::Ticket => feature_link_kind::TICKET,
        };
        self.feature_library().feature_read_kept(store, job, kind, target, title, gist)
    }

    /// `job` wrote `paths` in `manifest`: what it has read so far is linked to each feature that owns one. **A read that
    /// came after is not here yet**, which is the whole of the order.
    pub fn feature_reads_linked(&self, store: &mut Store, job: &str, manifest: &str, paths: &[String]) -> Result<(), WriteError> {
        self.feature_library().feature_reads_linked(store, job, manifest, paths, &self.projects_held())
    }
}
