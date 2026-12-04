//! A Job's proposals for its project's board, and his answers, pinned commands and decisions. Rows of
//! [`SERVED`](super::SERVED). `docs/practices/protocol/projects.md`, *What a Job proposes*.

use super::Route;

pub(super) const ROUTES: &[Route] = &[
    // The Job's acts: no project in the path, since a Job reaches only the one it stands in.
    Route {
        operation: "read_project_board",
        method: "GET",
        path: "/project_board",
    },
    Route {
        operation: "propose_project_board",
        method: "POST",
        path: "/project_board/propose",
    },
    Route {
        operation: "try_project_metric",
        method: "POST",
        path: "/project_board/metrics/try",
    },
    Route {
        operation: "propose_metric",
        method: "POST",
        path: "/project_board/metrics/propose",
    },
    Route {
        operation: "propose_pinned_command",
        method: "POST",
        path: "/project_board/pinned/propose",
    },
    Route {
        operation: "note_decision",
        method: "POST",
        path: "/project_board/decisions/note",
    },
    Route {
        operation: "settle_decision",
        method: "POST",
        path: "/project_board/decisions/settle",
    },
    // His acts, on the project named.
    Route {
        operation: "list_board_proposals",
        method: "GET",
        path: "/projects/project/:project/proposals",
    },
    Route {
        operation: "approve_board_proposal",
        method: "POST",
        path: "/projects/project/:project/proposals/:proposal/approve",
    },
    Route {
        operation: "dismiss_board_proposal",
        method: "POST",
        path: "/projects/project/:project/proposals/:proposal/dismiss",
    },
    Route {
        operation: "list_pinned_commands",
        method: "GET",
        path: "/projects/project/:project/pinned",
    },
    Route {
        operation: "run_pinned_command",
        method: "POST",
        path: "/projects/project/:project/pinned/:command/run",
    },
    Route {
        operation: "list_project_decisions",
        method: "GET",
        path: "/projects/project/:project/decisions",
    },
    Route {
        operation: "settle_project_decision",
        method: "POST",
        path: "/projects/project/:project/decisions/:decision/settle",
    },
];
