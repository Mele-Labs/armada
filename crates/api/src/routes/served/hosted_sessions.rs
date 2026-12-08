//! The rows of [`SERVED`](super::SERVED) for a session Fleet hosts for Bridge,
//! since 23.49: starting one, talking to it, what it holds, and its watches.

use super::Route;

pub(super) const ROUTES: &[Route] = &[
    Route {
        operation: "start_session",
        method: "POST",
        path: "/sessions/start",
    },
    Route {
        operation: "dispatch_job",
        method: "POST",
        path: "/sessions/dispatch",
    },
    Route {
        operation: "list_parked_ideas",
        method: "GET",
        path: "/sessions/parked",
    },
    Route {
        operation: "remove_parked_idea",
        method: "POST",
        path: "/sessions/parked/remove",
    },
    Route {
        operation: "hand_to_session",
        method: "POST",
        path: "/sessions/hand_to_session",
    },
    Route {
        operation: "read_session_wait",
        method: "POST",
        path: "/sessions/read_wait",
    },
    Route {
        operation: "start_waiting_now",
        method: "POST",
        path: "/sessions/start_waiting",
    },
    Route {
        operation: "send_session_message",
        method: "POST",
        path: "/sessions/message",
    },
    Route {
        operation: "edit_session_message",
        method: "POST",
        path: "/sessions/message/edit",
    },
    Route {
        operation: "send_session_note",
        method: "POST",
        path: "/sessions/note",
    },
    Route {
        operation: "send_session_notes",
        method: "POST",
        path: "/sessions/notes",
    },
    Route {
        operation: "send_notes_to_features",
        method: "POST",
        path: "/sessions/notes_to_features",
    },
    // A Job on your words passing words to a live Job; only its door session is offered it.
    Route {
        operation: "tell_session",
        method: "POST",
        path: "/operator/tell_session",
    },
    Route {
        operation: "answer_session_ask",
        method: "POST",
        path: "/sessions/ask/answer",
    },
    Route {
        operation: "tune_session",
        method: "POST",
        path: "/sessions/tune",
    },
    Route {
        operation: "run_session_command",
        method: "POST",
        path: "/sessions/command",
    },
    Route {
        operation: "close_session",
        method: "POST",
        path: "/sessions/close",
    },
    Route {
        operation: "move_session",
        method: "POST",
        path: "/sessions/move",
    },
    Route {
        operation: "stop_session",
        method: "POST",
        path: "/sessions/stop",
    },
    Route {
        operation: "send_now",
        method: "POST",
        path: "/sessions/send_now",
    },
    Route {
        operation: "retry_handoff",
        method: "POST",
        path: "/sessions/handoff/retry",
    },
    Route {
        operation: "view_session",
        method: "POST",
        path: "/sessions/view",
    },
    Route {
        operation: "get_calls",
        method: "GET",
        path: "/calls",
    },
    Route {
        operation: "open_call",
        method: "POST",
        path: "/calls/open",
    },
    Route {
        operation: "pause_session",
        method: "POST",
        path: "/sessions/pause",
    },
    Route {
        operation: "snooze_session",
        method: "POST",
        path: "/sessions/snooze",
    },
    Route {
        operation: "wait_on_job",
        method: "POST",
        path: "/sessions/wait_on",
    },
    Route {
        operation: "clear_wait",
        method: "POST",
        path: "/sessions/clear_wait",
    },
    Route {
        operation: "prioritise_session",
        method: "POST",
        path: "/sessions/prioritise",
    },
    Route {
        operation: "set_session_auto_land",
        method: "POST",
        path: "/sessions/auto_land",
    },
    Route {
        operation: "set_session_project",
        method: "POST",
        path: "/sessions/project",
    },
    Route {
        operation: "get_session_mcp",
        method: "GET",
        path: "/sessions/mcp",
    },
    Route {
        operation: "get_session_quick",
        method: "GET",
        path: "/sessions/quick",
    },
    Route {
        operation: "get_job_artifacts",
        method: "GET",
        path: "/sessions/artifacts",
    },
    Route {
        operation: "get_artifact",
        method: "GET",
        path: "/sessions/artifact",
    },
    Route {
        operation: "get_project_artifacts",
        method: "GET",
        path: "/sessions/project_artifacts",
    },
    Route {
        operation: "get_project_asset",
        method: "GET",
        path: "/projects/artifacts/content/*asset",
    },
    Route {
        operation: "search_project_artifacts",
        method: "GET",
        path: "/projects/artifacts/search",
    },
    Route {
        operation: "share_project_file_set",
        method: "POST",
        path: "/projects/artifacts/share_file_set",
    },
    Route {
        operation: "organise_project_artifact",
        method: "POST",
        path: "/projects/artifacts/organise",
    },
    Route {
        operation: "get_project_artifact_tree",
        method: "GET",
        path: "/projects/artifacts/tree",
    },
    Route {
        operation: "place_project_artifact",
        method: "POST",
        path: "/projects/artifacts/tree/place",
    },
    Route {
        operation: "move_project_artifact",
        method: "POST",
        path: "/projects/artifacts/tree/move",
    },
    Route {
        operation: "remove_project_artifact_placement",
        method: "POST",
        path: "/projects/artifacts/tree/remove",
    },
    Route {
        operation: "archive_artifact",
        method: "POST",
        path: "/sessions/artifacts/archive",
    },
    Route {
        operation: "restore_artifact",
        method: "POST",
        path: "/sessions/artifacts/restore",
    },
    Route {
        operation: "save_artifact_edit",
        method: "POST",
        path: "/sessions/artifacts/edit",
    },
    Route {
        operation: "press_page_action",
        method: "POST",
        path: "/sessions/artifacts/press",
    },
    Route {
        operation: "cast_page_vote",
        method: "POST",
        path: "/sessions/artifacts/vote",
    },
    Route {
        operation: "add_part",
        method: "POST",
        path: "/sessions/artifacts/part",
    },
    Route {
        operation: "show_prototype",
        method: "POST",
        path: "/sessions/artifacts/prototype",
    },
    Route {
        operation: "get_prototype_pictures",
        method: "GET",
        path: "/sessions/artifacts/prototype",
    },
    Route {
        operation: "get_prototype_picture",
        method: "GET",
        path: "/sessions/artifacts/prototype/picture",
    },
    Route {
        operation: "answer_part",
        method: "POST",
        path: "/sessions/artifacts/part/answer",
    },
    Route {
        operation: "get_artifact_page_source",
        method: "GET",
        path: "/sessions/artifacts/page/source",
    },
    Route {
        operation: "mark_artifact_seen",
        method: "POST",
        path: "/sessions/artifacts/seen",
    },
    Route {
        operation: "get_artifact_page",
        method: "GET",
        path: "/sessions/artifacts/page",
    },
    Route {
        operation: "act_on_session_mcp",
        method: "POST",
        path: "/sessions/mcp/act",
    },
    Route {
        operation: "mend_session_tools",
        method: "POST",
        path: "/sessions/tools/mend",
    },
    Route {
        operation: "start_again",
        method: "POST",
        path: "/sessions/start_again",
    },
    Route {
        operation: "resume_session",
        method: "POST",
        path: "/sessions/resume",
    },
    Route {
        operation: "set_session_workflow",
        method: "POST",
        path: "/sessions/workflow",
    },
    Route {
        operation: "skip_session_step",
        method: "POST",
        path: "/sessions/step-skip",
    },
    Route {
        operation: "jump_session_step",
        method: "POST",
        path: "/sessions/step-jump",
    },
    // Where a publish left the Jobs it did not move, and the person's move of the ones he picks.
    Route {
        operation: "get_affected_jobs",
        method: "GET",
        path: "/workflows/affected",
    },
    Route {
        operation: "migrate_jobs",
        method: "POST",
        path: "/workflows/migrate",
    },
    Route {
        operation: "change_session_steps",
        method: "POST",
        path: "/sessions/workflow/steps",
    },
    Route {
        operation: "change_job_copy",
        method: "POST",
        path: "/sessions/copy",
    },
    Route {
        operation: "get_job_copy",
        method: "GET",
        path: "/sessions/copy",
    },
    Route {
        operation: "get_for_you",
        method: "GET",
        path: "/sessions/for_you",
    },
    Route {
        operation: "withdraw_for_you",
        method: "POST",
        path: "/sessions/for_you/withdraw",
    },
    Route {
        operation: "order_waiting",
        method: "POST",
        path: "/sessions/waiting/order",
    },
    Route {
        operation: "later_waiting",
        method: "POST",
        path: "/sessions/waiting/later",
    },
    Route {
        operation: "join_talk",
        method: "POST",
        path: "/sessions/talk",
    },
    Route {
        operation: "order_for_you",
        method: "POST",
        path: "/sessions/for_you/order",
    },
    Route {
        operation: "line_for_you",
        method: "POST",
        path: "/sessions/for_you/line",
    },
    Route {
        operation: "add_for_you",
        method: "POST",
        path: "/sessions/for_you/add",
    },
    Route {
        operation: "keep_job_workflow",
        method: "POST",
        path: "/sessions/copy/keep",
    },
    Route {
        operation: "keep_job_piece",
        method: "POST",
        path: "/sessions/copy/keep_piece",
    },
    Route {
        operation: "begin_session",
        method: "POST",
        path: "/sessions/begin",
    },
    Route {
        operation: "release_session_holds",
        method: "POST",
        path: "/sessions/release_holds",
    },
    Route {
        operation: "get_session",
        method: "GET",
        path: "/sessions/one",
    },
    Route {
        operation: "get_job_thread",
        method: "GET",
        path: "/sessions/thread",
    },
    Route {
        operation: "get_session_subagent",
        method: "GET",
        path: "/sessions/subagent",
    },
    Route {
        operation: "get_repository_file",
        method: "GET",
        path: "/sessions/repository_file",
    },
    Route {
        operation: "get_session_branch_patch",
        method: "GET",
        path: "/sessions/branch_patch",
    },
    Route {
        operation: "get_session_file",
        method: "GET",
        path: "/sessions/file",
    },
    Route {
        operation: "gate_session_call",
        method: "POST",
        path: "/sessions/gate",
    },
    Route {
        operation: "ask_from_terminal",
        method: "POST",
        path: "/sessions/ask/terminal",
    },
    Route {
        operation: "message_reach",
        method: "POST",
        path: "/sessions/message_reach",
    },
    Route {
        operation: "quiet_jobs",
        method: "GET",
        path: "/sessions/quiet_jobs",
    },
    Route {
        operation: "take_held_messages",
        method: "POST",
        path: "/sessions/held",
    },
    // Where two of the agents on a repository write the same lines. `docs/concepts/fleet.md`,
    // *Write clashes*.
    Route {
        operation: "list_write_clashes",
        method: "GET",
        path: "/clashes",
    },
    // The same clashes of every served repository, which needs no Manifest to ask with.
    Route {
        operation: "list_all_write_clashes",
        method: "GET",
        path: "/clashes/all",
    },
    Route {
        operation: "read_clash_file",
        method: "GET",
        path: "/clashes/file",
    },
    // One file a Job has written, for the diff lens on its Field.
    Route {
        operation: "get_session_file_change",
        method: "GET",
        path: "/sessions/file_change",
    },
    // What a repository holds and where each agent has changed it, for the deck's map.
    // `docs/concepts/fleet.md`, *The territory*.
    Route {
        operation: "list_repository_areas",
        method: "GET",
        path: "/repository_areas",
    },
    Route {
        operation: "list_slot_touches",
        method: "GET",
        path: "/slot_touches",
    },
    Route {
        operation: "start_another_session",
        method: "POST",
        path: "/sessions/start_another",
    },
    Route {
        operation: "list_started_sessions",
        method: "GET",
        path: "/sessions/started",
    },
    Route {
        operation: "get_job_map",
        method: "GET",
        path: "/sessions/job_map",
    },
    Route {
        operation: "command_started_sessions",
        method: "POST",
        path: "/sessions/command_started",
    },
    Route {
        operation: "change_waiting",
        method: "POST",
        path: "/sessions/change_waiting",
    },
    Route {
        operation: "change_places",
        method: "POST",
        path: "/sessions/change_places",
    },
    Route {
        operation: "fork_this_session",
        method: "POST",
        path: "/sessions/fork_this",
    },
    // What a Job holds, tickets, pull requests, deploys and the Jobs it started, and where each stands.
    Route {
        operation: "get_job_lifecycles",
        method: "GET",
        path: "/sessions/lifecycles",
    },
    // A command Fleet runs on a cadence for one Job, and the agent's weighing of what it reads.
    Route {
        operation: "list_watches",
        method: "GET",
        path: "/watches",
    },
    Route {
        operation: "start_watch",
        method: "POST",
        path: "/watches/start",
    },
    Route {
        operation: "weigh_watch",
        method: "POST",
        path: "/watches/weigh",
    },
    Route {
        operation: "stop_watch",
        method: "POST",
        path: "/watches/stop",
    },
    Route {
        operation: "dismiss_wait",
        method: "POST",
        path: "/watches/dismiss_wait",
    },
    Route {
        operation: "delete_watch",
        method: "POST",
        path: "/watches/delete",
    },
    Route {
        operation: "try_watch",
        method: "POST",
        path: "/watches/try",
    },
    Route {
        operation: "list_watch_recipes",
        method: "GET",
        path: "/watches/recipes",
    },
    Route {
        operation: "save_watch_recipe",
        method: "POST",
        path: "/watches/recipes/save",
    },
];
