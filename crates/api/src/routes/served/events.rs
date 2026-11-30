//! The published event kinds: the rows of [`SERVED`](super::SERVED) on `/events`.

use super::Route;

pub(super) const ROUTES: &[Route] = &[
    // The other kind that names no Job, and it names no Drone or step either.
    // A Manifest is Fleet's own, so nothing on the Board moves when it arrives.
    Route {
        operation: "manifest.reread",
        method: "GET",
        path: "/events",
    },
    // Fleet's own list, carried whole, so a picker replaces it rather than patching.
    Route {
        operation: "repositories.changed",
        method: "GET",
        path: "/events",
    },
    // `get_merge_lines`' answer, whole, whenever a line moved on disk.
    Route {
        operation: "merge_lines.changed",
        method: "GET",
        path: "/events",
    },
    // Every merge line as a screen draws it, whole, after anything it is read from changed.
    Route {
        operation: "merge_line_view.changed",
        method: "GET",
        path: "/events",
    },
    // Every standing write clash of every served repository, whole, when the set moved.
    Route {
        operation: "write_clashes.changed",
        method: "GET",
        path: "/events",
    },
    // What `get_preview_offers` answers, whole, when an offer or the Refresh row moved.
    Route {
        operation: "preview_offers.changed",
        method: "GET",
        path: "/events",
    },
    // What `get_build_notes` answers, whole, when a note was marked, a held note's Job ended, or the build changed.
    Route {
        operation: "build_notes.changed",
        method: "GET",
        path: "/events",
    },
    // One aside of a Job, whole, as its answer grows, ends or is told.
    Route {
        operation: "session.aside",
        method: "GET",
        path: "/events",
    },
    // A Job's sorting, asks or story moved: the Job to read again.
    Route {
        operation: "session.story",
        method: "GET",
        path: "/events",
    },
    // The Jobs below a Job moved: the Job to read `get_job_map` of again.
    Route {
        operation: "job_map.changed",
        method: "GET",
        path: "/events",
    },
    // What calls the person, whole, and the news since the last one.
    Route {
        operation: "calls.changed",
        method: "GET",
        path: "/events",
    },
    // The mods on this machine, whole, whenever one was written or switched.
    Route {
        operation: "mods.changed",
        method: "GET",
        path: "/events",
    },
    // settings.json, whole, after a save, a hand edit, or a hand edit refused.
    Route {
        operation: "settings.changed",
        method: "GET",
        path: "/events",
    },
    // A reading of the machine, or the limit change log after a change, with the gate after it.
    Route {
        operation: "vitals.changed",
        method: "GET",
        path: "/events",
    },
    // A session after any fact about it, whole.
    Route {
        operation: "session.changed",
        method: "GET",
        path: "/events",
    },
    // The plan's windows after a session read them moving, whole.
    Route {
        operation: "plan_usage.changed",
        method: "GET",
        path: "/events",
    },
    // One step of a project's librarian run started or ended. `docs/concepts/feature-catalog.md`, *Librarian*.
    Route {
        operation: "librarian.step",
        method: "GET",
        path: "/events",
    },
    // A run of an agent about a pull request moved, whole. `docs/concepts/pull-review.md`.
    Route {
        operation: "review_run.changed",
        method: "GET",
        path: "/events",
    },
    // The read behind kept Reviews lists ended: the fresh lists whole, or why none.
    Route {
        operation: "review_lists.changed",
        method: "GET",
        path: "/events",
    },
    // A pulled-down walk's place moved: checking out, starting, ready, failed or closed, whole.
    Route {
        operation: "review_walk.changed",
        method: "GET",
        path: "/events",
    },
    // The default model's step down after any change to it, whole.
    Route {
        operation: "model_downshift.changed",
        method: "GET",
        path: "/events",
    },
    // His projects, and the tasks in none, after any write to one, whole.
    Route {
        operation: "projects.changed",
        method: "GET",
        path: "/events",
    },
    // The acts waiting for a Mac that could not be reached, whole.
    Route {
        operation: "queued.changed",
        method: "GET",
        path: "/events",
    },
    // What Kit sends his other Macs, or a mark against one, moved: read `get_kit_link` again.
    Route {
        operation: "kit.changed",
        method: "GET",
        path: "/events",
    },
    // A save of the Cockpit home's layout was made on this Mac: a linked Mac reads it again.
    Route {
        operation: "home_layout.changed",
        method: "GET",
        path: "/events",
    },
    // The agents' account signed out or in, or its sign-in started or ended, whole.
    Route {
        operation: "agent_sign_in.changed",
        method: "GET",
        path: "/events",
    },
    // A repository's Autopilot after any change to it, whole. #2092.
    Route {
        operation: "autopilot.changed",
        method: "GET",
        path: "/events",
    },
    // The answers Autopilot gave and the person has not reviewed, whole.
    Route {
        operation: "autopilot.decisions_changed",
        method: "GET",
        path: "/events",
    },
    // A Job's watches after any change to one, whole, as `list_watches` answers them.
    Route {
        operation: "watches.changed",
        method: "GET",
        path: "/events",
    },
    // A Job's graphs, whole, and the rows its feeds took since the last.
    Route {
        operation: "graphs.changed",
        method: "GET",
        path: "/events",
    },
    // The bug reports agents made of Armada, whole, after one was made, kept or dropped.
    Route {
        operation: "bug_reports.changed",
        method: "GET",
        path: "/events",
    },
    // What a Job holds and where it stands, whole, as `get_job_lifecycles` answers it.
    Route {
        operation: "job_lifecycles.changed",
        method: "GET",
        path: "/events",
    },
    // What changed in a Job's thread as Fleet folds it, from the first item that differs.
    Route {
        operation: "job_thread.tail",
        method: "GET",
        path: "/events",
    },
    // A change too far back in a Job's thread for a tail: a client that holds the item reads its window again.
    Route {
        operation: "job_thread.changed",
        method: "GET",
        path: "/events",
    },
    // A rule or a lifecycle a Job kept for every Job was begun, approved or dismissed, with its repository alone.
    Route {
        operation: "keep_drafts.changed",
        method: "GET",
        path: "/events",
    },
    // A background act failed after its reply.
    Route {
        operation: "act.failed",
        method: "GET",
        path: "/events",
    },
    // One entry Fleet just kept for the timeline, for a client holding a window to append.
    Route {
        operation: "timeline.appended",
        method: "GET",
        path: "/events",
    },
    // One row of a hosted session's thread, appended or replaced.
    Route {
        operation: "session.row",
        method: "GET",
        path: "/events",
    },
    // A subagent's own thread moved: a client holding it reads `get_session_subagent` again.
    Route {
        operation: "session.subagent",
        method: "GET",
        path: "/events",
    },
    // A Job's For you moved: a client holding it reads `get_for_you` again.
    Route {
        operation: "session.for_you",
        method: "GET",
        path: "/events",
    },
    // A row held from another Mac went, so a client holding it drops it.
    Route {
        operation: "session.removed",
        method: "GET",
        path: "/events",
    },
    // A Job's shell opened or ended. Its output is `observe_session_run`'s.
    Route {
        operation: "terminal.opened",
        method: "GET",
        path: "/events",
    },
    Route {
        operation: "terminal.exited",
        method: "GET",
        path: "/events",
    },
    Route {
        operation: "terminal.shown",
        method: "GET",
        path: "/events",
    },
    // An agent's act on its Job browser, for Bridge to do and answer.
    Route {
        operation: "browser.request",
        method: "GET",
        path: "/events",
    },
    // The owner answered or dismissed a page's ask in Needs you, for Bridge to settle in the tab.
    Route {
        operation: "browser.ask_answered",
        method: "GET",
        path: "/events",
    },
    // A Studio after a write, whole, and a Studio deleted.
    Route {
        operation: "studio.changed",
        method: "GET",
        path: "/events",
    },
    Route {
        operation: "studio.deleted",
        method: "GET",
        path: "/events",
    },
    // A Job's act on a Studio, beside the `studio.changed` it made. `#1288`.
    Route {
        operation: "studio.job_acted",
        method: "GET",
        path: "/events",
    },
    // A reading sent a person's words to a Job instead of asking.
    Route {
        operation: "operator.words_sent",
        method: "GET",
        path: "/events",
    },
    // The Operator's board changed: read it again.
    Route {
        operation: "operator.board_changed",
        method: "GET",
        path: "/events",
    },
    // The Operator did something with a dispatch it held.
    Route {
        operation: "operator.dispatched",
        method: "GET",
        path: "/events",
    },
    // The Operator's page moved: read it again.
    Route {
        operation: "operator.page_changed",
        method: "GET",
        path: "/events",
    },
    // A person's run in the main checkout ending. What the run prints is
    // `observe_checkout_run`'s, never this stream's.
    Route {
        operation: "checkout_run.finished",
        method: "GET",
        path: "/events",
    },
    // A server's three lifecycle facts. Its output is `observe_server`'s.
    Route {
        operation: "server.starting",
        method: "GET",
        path: "/events",
    },
    Route {
        operation: "server.serving",
        method: "GET",
        path: "/events",
    },
    Route {
        operation: "server.exited",
        method: "GET",
        path: "/events",
    },
    // A run after any of its servers' three facts, whole.
    Route {
        operation: "app_run.changed",
        method: "GET",
        path: "/events",
    },
    // A note sent to a feature's Jobs, and the one that holds it now.
    Route {
        operation: "note.claimed",
        method: "GET",
        path: "/events",
    },
];
