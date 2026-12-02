//! The copy a Job froze, read back, is `fleet_lifecycles`'; what is left here asks Fleet for the
//! lifecycles that apply now.

use core_model::Lifecycle;
use store::Store;

use crate::daemon::Fleet;

pub use fleet_lifecycles::copying::{copy_of, frozen_lifecycles, JobCopy};

impl Fleet {
    /// The lifecycles `session` reads its instances against: the copy it froze, else the ones that
    /// apply to its repository now. **Every reader of a Job's instances asks here**, so a lifecycle
    /// saved after the Job started changes nothing it holds.
    pub fn lifecycles_of_job(&self, store: &Store, session: &str, manifest: &str) -> Vec<Lifecycle> {
        frozen_lifecycles(store, session, self.built_in_lifecycles_in(Some(manifest), crate::job_tracking::job_project(store, session).as_deref())).unwrap_or_else(|| self.lifecycles_that_apply(manifest))
    }
}
