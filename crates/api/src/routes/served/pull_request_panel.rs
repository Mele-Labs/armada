//! The rows of [`SERVED`](super::SERVED) a pull request's panel reads and
//! writes through. Its own table for the parent's reason: past 1200 lines.

use super::Route;

pub(super) const ROUTES: &[Route] = &[
    Route {
        operation: "get_pull_request_detail",
        method: "GET",
        path: "/pull_request_details/:repository/:number",
    },
    Route {
        operation: "get_pull_request_file",
        method: "GET",
        path: "/pull_request_files/:repository/:number",
    },
    Route {
        operation: "get_pull_request_patches",
        method: "GET",
        path: "/pull_request_patches/:repository/:number",
    },
    Route {
        operation: "get_pull_request_file_content",
        method: "GET",
        path: "/pull_request_file_contents/:repository/:number",
    },
    Route {
        operation: "get_pull_request_commit_patches",
        method: "GET",
        path: "/pull_request_commit_patches/:repository/:number/:commit",
    },
    Route {
        operation: "write_pull_request",
        method: "POST",
        path: "/pull_request_writes/:repository",
    },
    Route {
        operation: "get_review_lists",
        method: "GET",
        path: "/review_lists",
    },
    Route {
        operation: "resolve_review_thread",
        method: "POST",
        path: "/review_threads/:repository",
    },
    Route {
        operation: "list_review_tools",
        method: "GET",
        path: "/review_tools/:repository",
    },
    Route {
        operation: "save_review_tool",
        method: "POST",
        path: "/review_tools/:repository",
    },
    Route {
        operation: "start_review_run",
        method: "POST",
        path: "/review_runs/:repository",
    },
    Route {
        operation: "get_review_runs",
        method: "GET",
        path: "/review_runs/:repository/:number",
    },
    Route {
        operation: "stop_review_run",
        method: "POST",
        path: "/review_stops/:repository",
    },
    Route {
        operation: "waive_check_finding",
        method: "POST",
        path: "/review_checks/waive",
    },
    Route {
        operation: "send_back_check_finding",
        method: "POST",
        path: "/review_checks/send_back",
    },
    Route {
        operation: "rule_on_dispute",
        method: "POST",
        path: "/review_checks/dispute",
    },
    Route {
        operation: "dismiss_check_finding",
        method: "POST",
        path: "/review_checks/dismiss",
    },
    Route {
        operation: "release_check_cap",
        method: "POST",
        path: "/review_checks/release_cap",
    },
    Route {
        operation: "run_asked_checks",
        method: "POST",
        path: "/review_checks/run_asked",
    },
    Route {
        operation: "skip_asked_checks",
        method: "POST",
        path: "/review_checks/skip_asked",
    },
    Route {
        operation: "start_review_search",
        method: "POST",
        path: "/review_searches",
    },
    Route {
        operation: "get_review_searches",
        method: "GET",
        path: "/review_searches",
    },
    Route {
        operation: "forget_review_search",
        method: "POST",
        path: "/review_searches/forget",
    },
    Route {
        operation: "find_walk_place",
        method: "GET",
        path: "/walk_finds/:repository/:number",
    },
    Route {
        operation: "list_walk_places",
        method: "GET",
        path: "/walk_places",
    },
    Route {
        operation: "save_walk_place",
        method: "POST",
        path: "/walk_places/:repository",
    },
    Route {
        operation: "forget_walk_place",
        method: "POST",
        path: "/walk_places/:repository/:id/forget",
    },
    Route {
        operation: "list_pull_request_notes",
        method: "GET",
        path: "/pull_request_notes/:repository/:number",
    },
    Route {
        operation: "save_pull_request_note",
        method: "POST",
        path: "/pull_request_notes/:repository/:number",
    },
    Route {
        operation: "remove_pull_request_note",
        method: "POST",
        path: "/pull_request_notes/:repository/:number/:id/remove",
    },
    Route {
        operation: "send_pull_request_notes",
        method: "POST",
        path: "/pull_request_notes/:repository/:number/sent",
    },
    Route {
        operation: "open_review_walk",
        method: "POST",
        path: "/review_walks/:repository",
    },
    Route {
        operation: "close_review_walk",
        method: "POST",
        path: "/review_walks/:repository/:id/close",
    },
    Route {
        operation: "mark_pull_request_seen",
        method: "POST",
        path: "/pull_request_seen/:repository",
    },
    Route {
        operation: "ignore_pull_request",
        method: "POST",
        path: "/pull_request_ignored/:repository",
    },
    Route {
        operation: "unignore_pull_request",
        method: "POST",
        path: "/pull_request_ignored/:repository/unignore",
    },
    Route {
        operation: "mark_file_viewed",
        method: "POST",
        path: "/pull_request_viewed/:repository",
    },
    Route {
        operation: "unmark_file_viewed",
        method: "POST",
        path: "/pull_request_viewed/:repository/unmark",
    },
    Route {
        operation: "get_pull_request_compare",
        method: "GET",
        path: "/pull_request_compares/:repository/:number",
    },
    Route {
        operation: "list_review_layouts",
        method: "GET",
        path: "/review_layouts",
    },
    Route {
        operation: "save_review_layout",
        method: "POST",
        path: "/review_layouts",
    },
    Route {
        operation: "delete_review_layout",
        method: "POST",
        path: "/review_layouts/delete",
    },
    Route {
        operation: "pick_review_layout",
        method: "POST",
        path: "/review_layouts/pick",
    },
];
