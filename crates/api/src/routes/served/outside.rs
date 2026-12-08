//! The rows of [`SERVED`](super::SERVED) about what lies outside any Job: the
//! machine's sleep, a repository's open issues read from its tracker, its projects, and Requests: an address
//! anywhere, sent to filled from a repository's environments.

use super::Route;

pub(super) const ROUTES: &[Route] = &[
    // The plan's windows, from the newest reading of any session.
    Route {
        operation: "get_plan_usage",
        method: "GET",
        path: "/plan_usage",
    },
    // The default model's step down as the weekly window runs out, and the four things the owner does to it.
    Route {
        operation: "get_model_downshift",
        method: "GET",
        path: "/model_downshift",
    },
    Route {
        operation: "accept_downshift",
        method: "POST",
        path: "/model_downshift/accept",
    },
    Route {
        operation: "restore_downshift",
        method: "POST",
        path: "/model_downshift/restore",
    },
    Route {
        operation: "keep_downshift",
        method: "POST",
        path: "/model_downshift/keep",
    },
    Route {
        operation: "settle_downshift",
        method: "POST",
        path: "/model_downshift/settle",
    },
    // The agents' account, signed out for every Job at once.
    Route {
        operation: "get_agent_sign_in",
        method: "GET",
        path: "/agent/sign_in",
    },
    Route {
        operation: "start_agent_sign_in",
        method: "POST",
        path: "/agent/sign_in",
    },
    // What happened across the Fleet, windowed by instant: three optional bounds, so a query string.
    Route {
        operation: "get_fleet_timeline",
        method: "GET",
        path: "/timeline",
    },
    // One slot's leases and checkouts: the repository and the slot are both asked for, so a query string.
    Route {
        operation: "get_slot_history",
        method: "GET",
        path: "/slot_history",
    },
    // Which served repository a request's words are about: typed text, so a
    // query string for `search_files`' reason, and under `/repositories`
    // beside the list it picks from.
    Route {
        operation: "read_request_repository",
        method: "GET",
        path: "/repositories/of_request",
    },
    // A repository's open issues, read from its tracker. #91.
    Route {
        operation: "list_issues",
        method: "GET",
        path: "/issues/:repository",
    },
    // One issue by reference, closed ones included, for a # that names one the list does not hold.
    Route {
        operation: "get_issue",
        method: "GET",
        path: "/issues/:repository/:reference",
    },
    // Saved issue queries and the query writer. The queries live under their own path so a
    // reference can never be read as one. `docs/concepts/tracker.md`, *Saved queries*.
    Route {
        operation: "search_issues",
        method: "POST",
        path: "/issue_queries/:repository/search",
    },
    Route {
        operation: "list_issue_queries",
        method: "GET",
        path: "/issue_queries/:repository",
    },
    Route {
        operation: "install_tool",
        method: "POST",
        path: "/issue_queries/:repository/install_tool",
    },
    Route {
        operation: "write_issue_query",
        method: "POST",
        path: "/issue_queries/:repository/write",
    },
    Route {
        operation: "save_issue_query",
        method: "POST",
        path: "/issue_queries/:repository",
    },
    Route {
        operation: "forget_issue_query",
        method: "POST",
        path: "/issue_queries/:repository/:id/forget",
    },
    // His projects across repositories, and the tasks in none, kept on this Mac. `docs/practices/protocol/projects.md`.
    Route {
        operation: "list_projects",
        method: "GET",
        path: "/projects",
    },
    Route {
        operation: "add_project",
        method: "POST",
        path: "/projects",
    },
    Route {
        operation: "list_holding_projects",
        method: "GET",
        path: "/projects/holding",
    },
    Route {
        operation: "get_values",
        method: "GET",
        path: "/projects/values",
    },
    Route {
        operation: "list_project_issues",
        method: "GET",
        path: "/projects/project/:project/issues",
    },
    Route {
        operation: "save_kit_values",
        method: "POST",
        path: "/kit/values",
    },
    Route {
        operation: "edit_project",
        method: "POST",
        path: "/projects/project/:project/edit",
    },
    Route {
        operation: "set_project_workflow",
        method: "POST",
        path: "/projects/project/:project/workflow",
    },
    Route {
        operation: "get_project_board",
        method: "GET",
        path: "/projects/project/:project/board",
    },
    Route {
        operation: "save_project_board",
        method: "POST",
        path: "/projects/project/:project/board",
    },
    Route {
        operation: "get_first_mate",
        method: "GET",
        path: "/projects/project/:project/first_mate",
    },
    Route {
        operation: "save_first_mate",
        method: "POST",
        path: "/projects/project/:project/first_mate",
    },
    Route {
        operation: "list_brings_examples",
        method: "GET",
        path: "/projects/project/:project/first_mate/brings_examples",
    },
    Route {
        operation: "write_brings_example",
        method: "POST",
        path: "/projects/project/:project/first_mate/brings_examples",
    },
    Route {
        operation: "list_errands",
        method: "GET",
        path: "/projects/project/:project/first_mate/errands",
    },
    Route {
        operation: "set_errand",
        method: "POST",
        path: "/projects/project/:project/first_mate/errands",
    },
    Route {
        operation: "end_errand",
        method: "POST",
        path: "/projects/project/:project/first_mate/errands/:errand/end",
    },
    Route {
        operation: "read_item",
        method: "POST",
        path: "/projects/project/:project/first_mate/items/read",
    },
    Route {
        operation: "list_holds",
        method: "GET",
        path: "/projects/project/:project/holds",
    },
    Route {
        operation: "set_hold",
        method: "POST",
        path: "/projects/project/:project/holds",
    },
    Route {
        operation: "lift_hold",
        method: "POST",
        path: "/projects/project/:project/holds/:hold/lift",
    },
    Route {
        operation: "list_first_mate_acts",
        method: "GET",
        path: "/projects/project/:project/first_mate/acts",
    },
    Route {
        operation: "undo_first_mate_act",
        method: "POST",
        path: "/projects/project/:project/first_mate/acts/:act/undo",
    },
    // The notes and bug reports about Armada held for Armada's first mate, and what it did with each.
    Route {
        operation: "list_notes",
        method: "GET",
        path: "/first_mate/notes",
    },
    Route {
        operation: "settle_note",
        method: "POST",
        path: "/first_mate/notes/:note/settle",
    },
    Route {
        operation: "start_lead",
        method: "POST",
        path: "/projects/project/:project/first_mate/leads",
    },
    Route {
        operation: "list_held_starts",
        method: "GET",
        path: "/projects/project/:project/first_mate/starts",
    },
    Route {
        operation: "settle_start",
        method: "POST",
        path: "/projects/project/:project/first_mate/starts/:start/settle",
    },
    Route {
        operation: "list_reminders",
        method: "GET",
        path: "/projects/project/:project/first_mate/reminders",
    },
    Route {
        operation: "set_reminder",
        method: "POST",
        path: "/projects/project/:project/first_mate/reminders",
    },
    Route {
        operation: "drop_reminder",
        method: "POST",
        path: "/projects/project/:project/first_mate/reminders/:reminder/drop",
    },
    Route {
        operation: "read_metrics",
        method: "GET",
        path: "/projects/project/:project/metrics",
    },
    Route {
        operation: "save_metric",
        method: "POST",
        path: "/projects/project/:project/metrics",
    },
    Route {
        operation: "try_metric",
        method: "POST",
        path: "/projects/project/:project/metrics/try",
    },
    Route {
        operation: "save_metric_token",
        method: "POST",
        path: "/projects/project/:project/metrics/token",
    },
    Route {
        operation: "remove_metric",
        method: "POST",
        path: "/projects/project/:project/metrics/:id/remove",
    },
    Route {
        operation: "list_ranked_issues",
        method: "GET",
        path: "/projects/project/:project/ranked_issues",
    },
    Route {
        operation: "get_system_map",
        method: "GET",
        path: "/projects/project/:project/system",
    },
    Route {
        operation: "get_system_part",
        method: "GET",
        path: "/projects/project/:project/system/part",
    },
    Route {
        operation: "list_system_folder",
        method: "GET",
        path: "/projects/project/:project/system/folder",
    },
    Route {
        operation: "map_system_with_librarian",
        method: "POST",
        path: "/projects/project/:project/system/librarian",
    },
    Route {
        operation: "answer_system_addition",
        method: "POST",
        path: "/projects/project/:project/system/answer",
    },
    Route {
        operation: "get_project_store",
        method: "GET",
        path: "/projects/project/:project/store",
    },
    Route {
        operation: "get_project_claims",
        method: "GET",
        path: "/projects/project/:project/claims",
    },
    Route {
        operation: "set_project_store",
        method: "POST",
        path: "/projects/project/:project/store",
    },
    Route {
        operation: "deploy_project_store",
        method: "POST",
        path: "/projects/project/:project/store/deploy",
    },
    Route {
        operation: "merge_projects",
        method: "POST",
        path: "/projects/merge",
    },
    Route {
        operation: "delete_project",
        method: "POST",
        path: "/projects/project/:project/delete",
    },
    Route {
        operation: "add_project_task",
        method: "POST",
        path: "/projects/tasks",
    },
    Route {
        operation: "link_project_issue",
        method: "POST",
        path: "/projects/issues",
    },
    Route {
        operation: "add_project_subtask",
        method: "POST",
        path: "/projects/rows/:row/subtasks",
    },
    Route {
        operation: "link_task_issue",
        method: "POST",
        path: "/projects/rows/:row/issues",
    },
    Route {
        operation: "unlink_task_issue",
        method: "POST",
        path: "/projects/rows/:row/issues/unlink",
    },
    Route {
        operation: "link_task_job",
        method: "POST",
        path: "/projects/rows/:row/job",
    },
    Route {
        operation: "unlink_task_job",
        method: "POST",
        path: "/projects/rows/:row/job/unlink",
    },
    Route {
        operation: "link_task_pull",
        method: "POST",
        path: "/projects/rows/:row/pulls",
    },
    Route {
        operation: "unlink_task_pull",
        method: "POST",
        path: "/projects/rows/:row/pulls/unlink",
    },
    Route {
        operation: "edit_project_task",
        method: "POST",
        path: "/projects/rows/:row/edit",
    },
    Route {
        operation: "remove_project_row",
        method: "POST",
        path: "/projects/rows/:row/remove",
    },
    Route {
        operation: "move_project_row",
        method: "POST",
        path: "/projects/rows/:row/move",
    },
    Route {
        operation: "move_project_task_repository",
        method: "POST",
        path: "/projects/rows/:row/repository",
    },
    Route {
        operation: "tick_project_task",
        method: "POST",
        path: "/projects/rows/:row/tick",
    },
    Route {
        operation: "move_idea",
        method: "POST",
        path: "/projects/rows/:row/stage",
    },
    Route {
        operation: "add_idea",
        method: "POST",
        path: "/projects/ideas",
    },
    Route {
        operation: "propose_idea_stage",
        method: "POST",
        path: "/projects/rows/:row/stage/propose",
    },
    Route {
        operation: "confirm_idea_proposal",
        method: "POST",
        path: "/projects/rows/:row/stage/confirm",
    },
    Route {
        operation: "get_idea_moves",
        method: "GET",
        path: "/projects/rows/:row/moves",
    },
    Route {
        operation: "undo_idea_move",
        method: "POST",
        path: "/projects/rows/:row/moves/undo",
    },
    Route {
        operation: "link_idea",
        method: "POST",
        path: "/projects/rows/:row/links",
    },
    Route {
        operation: "unlink_idea",
        method: "POST",
        path: "/projects/rows/:row/links/remove",
    },
    Route {
        operation: "add_project_note",
        method: "POST",
        path: "/projects/notes",
    },
    Route {
        operation: "get_project_page",
        method: "GET",
        path: "/projects/:project/pages/:page",
    },
    Route {
        operation: "write_project_page",
        method: "POST",
        path: "/projects/:project/pages/:page",
    },
    Route {
        operation: "remove_project_page",
        method: "POST",
        path: "/projects/:project/pages/:page/remove",
    },
    // Requests. A repository's two files, read on each call; a secret's value is the Keychain's.
    Route {
        operation: "send_request",
        method: "POST",
        path: "/requests/send",
    },
    Route {
        operation: "send_requests",
        method: "POST",
        path: "/requests/send_many",
    },
    Route {
        operation: "get_requests",
        method: "GET",
        path: "/requests",
    },
    Route {
        operation: "list_request_runs",
        method: "GET",
        path: "/requests/runs",
    },
    Route {
        operation: "get_request_run",
        method: "GET",
        path: "/requests/runs/one",
    },
    Route {
        operation: "save_request_collection",
        method: "POST",
        path: "/requests/collections",
    },
    Route {
        operation: "save_request_to_collection",
        method: "POST",
        path: "/requests/collections/request",
    },
    Route {
        operation: "save_request_environment",
        method: "POST",
        path: "/requests/environments",
    },
    Route {
        operation: "delete_request_environment",
        method: "POST",
        path: "/requests/environments/delete",
    },
];
