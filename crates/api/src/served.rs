//! Everything a handler is given, and the constructors that build it.
//!
//! **Next door to the table rather than in it.** `routes.rs` holds the
//! inventory and the router, which is what the gate rule reads; this is state,
//! and keeping it there put that file past the length the gate refuses.

use std::sync::Arc;

use ipc::RunId;

use crate::daemon::*;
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



    /// **This process's** run id, which every error the transport raises
    /// carries. Read by the handlers next door and by nothing outside.
    pub(crate) fn run_id(&self) -> &RunId {
        &self.run_id
    }
}

/// **One accessor per surface, and no accessor to the whole daemon.** A handler names the surface it
/// calls, `served.queries()` or `served.commands()`, so a read that reached for a command shows at the
/// call, where the bound `D: Queries` used to stand. Each is an upcast of the one [`DynDaemon`].
/// The `_shared` form is the `Arc` the listener holds, for a call that takes `self: Arc<Self>` or
/// hands its work to a task of its own: a spawned task has to own what it runs on.
macro_rules! surfaces {
    (borrowed: $($trait:ident $name:ident),*; shared: $($owned:ident $shared:ident),*) => {
        impl Served {
            $(pub(crate) fn $name(&self) -> &dyn $trait {
                &*self.daemon
            })*
            $(pub(crate) fn $shared(&self) -> Arc<dyn $owned> {
                Arc::clone(&self.daemon) as Arc<dyn $owned>
            })*
        }
    };
}

surfaces! {
    borrowed: DynAccounts accounts,
        DynAdmitting admitting,
        DynAppRuns app_runs,
        DynAsides asides,
        DynAuthoring authoring,
        DynAutopilots autopilots,
        DynClashing clashing,
        DynCommands commands,
        DynFeatures features,
        DynGraphs graphs,
        DynHostedSessions hosted_sessions,
        DynIssues issues,
        DynLifecycles lifecycles,
        DynLogbook logbook,
        DynMargins margins,
        DynMods mods,
        DynOtherMacs other_macs,
        DynProjects projects,
        DynProjectBoards project_boards,
        DynPullRequestPanel pull_request_panel,
        DynPullRequests pull_requests,
        DynQueries queries,
        DynRehearsing rehearsing,
        DynRequests requests,
        DynRetros retros,
        DynSessions sessions,
        DynSettings settings,
        DynSharedHome shared_home,
        DynStandingRulesKept standing_rules,
        DynStory story,
        DynStudios studios,
        DynTeaching teaching,
        DynWatches watches;
    shared: DynAppRuns app_runs_shared,
        DynAsides asides_shared,
        DynAuthoring authoring_shared,
        DynAutopilots autopilots_shared,
        DynCommands commands_shared,
        DynConversations conversations_shared,
        DynFeatures features_shared,
        DynHostedSessions hosted_sessions_shared,
        DynJudgeReadings judge_readings_shared,
        DynLogbook logbook_shared,
        DynMargins margins_shared,
        DynMods mods_shared,
        DynOtherMacs other_macs_shared,
        DynProjects projects_shared,
        DynProjectBoards project_boards_shared,
        DynPullRequestPanel pull_request_panel_shared,
        DynPullRequests pull_requests_shared,
        DynRehearsing rehearsing_shared,
        DynRequests requests_shared,
        DynRetros retros_shared,
        DynSessions sessions_shared,
        DynSettings settings_shared,
        DynStory story_shared,
        DynStudios studios_shared,
        DynTeaching teaching_shared
}
