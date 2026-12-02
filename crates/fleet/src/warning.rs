//! What went wrong where nothing waits on it, said in Fleet's log and nowhere else.

use core_model::{Component, Envelope, FieldValue, Level};

use crate::daemon::Fleet;

impl Fleet {
    /// `msg`, with `why`, as a warning in Fleet's log.
    pub fn warned(&self, msg: &str, why: impl std::fmt::Display) {
        let envelope = Envelope::new(self.now(), Level::Warn, Component::Fleet, self.run().clone(), msg).with_field("why", FieldValue::Str(why.to_string()));
        crate::transcript::note_aloud(&envelope);
    }
}
