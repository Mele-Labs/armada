//! Everything a handler is given, and the constructors that build it.
//!
//! **Next door to the table rather than in it.** `routes.rs` holds the
//! inventory and the router, which is what the gate rule reads; this is state,
//! and keeping it there put that file past the length the gate refuses.

use std::sync::Arc;

use ipc::RunId;

use crate::daemon::{Daemon, DynDaemon};
use crate::stream::Broadcaster;

/// Everything a handler needs. Cloned per request, so nothing here may be
/// expensive to clone.
///
/// **Not generic over the daemon**, so every handler compiles once, here: it holds the daemon as a
/// [`DynDaemon`], and only the constructors name its type. That type's crate builds the forwarding
/// and nothing else of the router.
#[derive(Clone)]
pub struct Served {
    daemon: Arc<dyn DynDaemon>,
    /// **This process's** run id, minted at start and never Fleet's-by-
    /// assumption. Every error the transport raises carries it.
    run_id: RunId,
    events: Broadcaster,
    /// Set where Fleet serves before it has reconciled: commands wait on it.
    reconciling: Option<tokio::sync::watch::Receiver<bool>>,
}

impl Served {
    /// The daemon this listener answers from, handed over.
    ///
    /// The transport is the only holder. For a caller that also has to *drive*
    /// the daemon — anything calling a turn on an interval — see
    /// [`Served::sharing`].
    pub fn by<D: Daemon>(daemon: D, run_id: RunId, events: Broadcaster) -> Served {
        Served::sharing(Arc::new(daemon), run_id, events)
    }

    /// The same daemon the caller keeps a reference to.
    ///
    /// Serving is one of two things a process does with a daemon and driving
    /// it is the other, so a constructor that consumed it left nothing in the
    /// process able to call `turn`. The state was already an `Arc` for cloning
    /// per request; this only stops that `Arc` being made where nobody else can
    /// reach it.
    ///
    /// No `Daemon` implementation for `Arc<dyn DynDaemon>` is needed for this and none is
    /// stated: the `Arc` becomes the state's own, as a [`DynDaemon`].
    pub fn sharing<D: Daemon>(daemon: Arc<D>, run_id: RunId, events: Broadcaster) -> Served {
        Served {
            daemon,
            run_id,
            events,
            reconciling: None,
        }
    }

    /// Commands wait until this reconciliation has finished. Reads do not.
    pub fn reconciling(mut self, reconciliation: &crate::reconciling::Reconciliation) -> Served {
        self.reconciling = Some(reconciliation.watched());
        self
    }

    pub(crate) fn waiting_on(&self) -> Option<tokio::sync::watch::Receiver<bool>> {
        self.reconciling.clone()
    }

    /// The stream this listener publishes from, for whoever holds the daemon.
    pub fn events(&self) -> Broadcaster {
        self.events.clone()
    }

    /// The daemon, for a handler in another module of this crate.
    pub(crate) fn daemon(&self) -> &dyn DynDaemon {
        &*self.daemon
    }

    /// The daemon as the `Arc` this listener holds it by, for the commands that
    /// hand their work to a task of their own — `show_again`, `start_run`. A spawned task
    /// has to own what it runs on, and a borrow of the state does not outlive
    /// the request.
    pub(crate) fn shared(&self) -> Arc<dyn DynDaemon> {
        Arc::clone(&self.daemon)
    }

    /// **This process's** run id, which every error the transport raises
    /// carries. Read by the handlers next door and by nothing outside.
    pub(crate) fn run_id(&self) -> &RunId {
        &self.run_id
    }
}
