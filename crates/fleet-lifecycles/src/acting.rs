//! What wakes the worker that does what a rule planned. Doing it is Fleet's, in `crate::lifecycles::acting`.

use tokio::sync::Notify;

/// Wakes the worker that does what rules planned. A wake that comes while it works is kept, so the
/// act planned in that moment is found on its next pass.
#[derive(Default)]
pub struct Owed(Notify);

impl Owed {
    pub fn wake(&self) {
        self.0.notify_one();
    }

    pub async fn woken(&self) {
        self.0.notified().await;
    }
}
