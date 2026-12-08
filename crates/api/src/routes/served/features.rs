//! A project's feature library and the figure it is judged by. Rows of [`SERVED`](super::SERVED).

use super::Route;

pub(super) const ROUTES: &[Route] = &[
    // The library is a collection under `/features`, and the reads of one feature say which in the last segment. The
    // project rides the query string because a Job that does not know its project's id leaves it out and is placed by
    // its connection.
    Route {
        operation: "list_features",
        method: "GET",
        path: "/features",
    },
    Route {
        operation: "get_features_by_meaning",
        method: "GET",
        path: "/features/match",
    },
    Route {
        operation: "get_feature_page",
        method: "GET",
        path: "/features/page",
    },
    Route {
        operation: "get_project_overview",
        method: "GET",
        path: "/features/overview",
    },
    Route {
        operation: "get_since_you_looked",
        method: "GET",
        path: "/features/since",
    },
    Route {
        operation: "get_feature_brief",
        method: "GET",
        path: "/features/brief",
    },
    Route {
        operation: "get_glossary",
        method: "GET",
        path: "/features/glossary",
    },
    Route {
        operation: "get_features_of_path",
        method: "GET",
        path: "/features/of_path",
    },
    // The two acts spell themselves in the last segment, as `/limits/save` does.
    Route {
        operation: "write_feature_sections",
        method: "POST",
        path: "/features/write_sections",
    },
    Route {
        operation: "add_feature_picture",
        method: "POST",
        path: "/features/pictures/add",
    },
    Route {
        operation: "remove_feature_picture",
        method: "POST",
        path: "/features/pictures/remove",
    },
    Route {
        operation: "get_feature_picture",
        method: "GET",
        path: "/features/picture",
    },
    // A feature's test cases, and a sub project goal's. The acts spell themselves in the last segment.
    Route {
        operation: "list_test_cases",
        method: "GET",
        path: "/features/test_cases",
    },
    Route {
        operation: "get_test_case",
        method: "GET",
        path: "/features/test_case",
    },
    Route {
        operation: "draft_test_cases",
        method: "POST",
        path: "/features/test_cases/draft",
    },
    Route {
        operation: "import_test_cases",
        method: "POST",
        path: "/features/test_cases/import",
    },
    Route {
        operation: "write_test_case",
        method: "POST",
        path: "/features/test_cases/write",
    },
    Route {
        operation: "confirm_test_case",
        method: "POST",
        path: "/features/test_cases/confirm",
    },
    // A UAT round of a suite's test cases, as test cases are: the reads by their segment, the acts in the last.
    Route {
        operation: "list_uat_rounds",
        method: "GET",
        path: "/features/uat_rounds",
    },
    Route {
        operation: "get_uat_round",
        method: "GET",
        path: "/features/uat_round",
    },
    Route {
        operation: "start_uat_round",
        method: "POST",
        path: "/features/uat_rounds/start",
    },
    Route {
        operation: "trim_round_case",
        method: "POST",
        path: "/features/uat_rounds/trim",
    },
    Route {
        operation: "start_uat_session",
        method: "POST",
        path: "/features/uat_rounds/session",
    },
    Route {
        operation: "record_case_result",
        method: "POST",
        path: "/features/uat_rounds/result",
    },
    Route {
        operation: "waive_round_case",
        method: "POST",
        path: "/features/uat_rounds/waive",
    },
    Route {
        operation: "sign_off_uat_round",
        method: "POST",
        path: "/features/uat_rounds/sign_off",
    },
    Route {
        operation: "set_up_uat_round",
        method: "POST",
        path: "/features/uat_rounds/set_up",
    },
    Route {
        operation: "run_allowed_command",
        method: "POST",
        path: "/features/uat_rounds/command",
    },
    Route {
        operation: "record_environment_change",
        method: "POST",
        path: "/features/uat_rounds/change",
    },
    Route {
        operation: "upsert_features",
        method: "POST",
        path: "/features/upsert",
    },
    Route {
        operation: "answer_retire",
        method: "POST",
        path: "/features/retire",
    },
    Route {
        operation: "check_docs",
        method: "POST",
        path: "/features/docs/check",
    },
    Route {
        operation: "dismiss_doc_flag",
        method: "POST",
        path: "/features/docs/dismiss",
    },
    Route {
        operation: "start_doc_job",
        method: "POST",
        path: "/features/docs/job",
    },
    Route {
        operation: "get_library_start",
        method: "GET",
        path: "/features/start",
    },
    Route {
        operation: "draft_module_features",
        method: "POST",
        path: "/features/start/draft",
    },
    // A sub project is a group of Jobs, so it is a collection of its own and not a read of the library.
    Route {
        operation: "start_sub_project",
        method: "POST",
        path: "/sub_projects",
    },
    Route {
        operation: "list_sub_projects",
        method: "GET",
        path: "/sub_projects",
    },
    Route {
        operation: "ungroup_sub_project",
        method: "POST",
        path: "/sub_projects/ungroup",
    },
    Route {
        operation: "set_sub_project_release",
        method: "POST",
        path: "/sub_projects/:id/release",
    },
    Route {
        operation: "turn_into_orchestrator",
        method: "POST",
        path: "/sub_projects/orchestrator",
    },
    Route {
        operation: "seed_features",
        method: "POST",
        path: "/features/seed",
    },
    Route {
        operation: "run_librarian",
        method: "POST",
        path: "/features/librarian",
    },
    Route {
        operation: "stop_librarian",
        method: "POST",
        path: "/features/librarian/stop",
    },
    Route {
        operation: "ask_librarian",
        method: "POST",
        path: "/features/librarian/ask",
    },
    Route {
        operation: "undo_librarian_ask",
        method: "POST",
        path: "/features/librarian/undo",
    },
    Route {
        operation: "refile_librarian_ask",
        method: "POST",
        path: "/features/librarian/refile",
    },
    Route {
        operation: "rank_with_librarian",
        method: "POST",
        path: "/features/librarian/rank",
    },
    Route {
        operation: "forget_librarian_ranking",
        method: "POST",
        path: "/features/librarian/rank/forget",
    },
    Route {
        operation: "change_feature",
        method: "POST",
        path: "/features/change",
    },
    Route {
        operation: "change_area",
        method: "POST",
        path: "/features/areas/change",
    },
    Route {
        operation: "reject_in_catalog",
        method: "POST",
        path: "/features/reject",
    },
    Route {
        operation: "list_catalog_rules",
        method: "GET",
        path: "/features/rules",
    },
    Route {
        operation: "drop_catalog_rule",
        method: "POST",
        path: "/features/rules/drop",
    },
    // The mod's hook asks as a Job is about to read, so it spells itself beside the two acts.
    Route {
        operation: "hand_over_features",
        method: "POST",
        path: "/features/hand_over",
    },
    Route {
        operation: "check_commit_feature",
        method: "POST",
        path: "/features/commit_check",
    },
    // Beside the other usage reads, which are not under `/jobs` either: the question is asked of every Job at once.
    Route {
        operation: "get_first_edit_searches",
        method: "GET",
        path: "/usage/first_edit_searches",
    },
    Route {
        operation: "get_whos_on_what",
        method: "GET",
        path: "/features/who",
    },
];
