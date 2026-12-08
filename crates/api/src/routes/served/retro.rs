//! What got in the way, and what a person made of it: a Job's and a Session's retro, and the
//! Lessons page over every retro's items. Rows of [`SERVED`](super::SERVED).

use super::Route;

pub(super) const ROUTES: &[Route] = &[
    // A Session's retro: read, and written on a press. Under `/sessions` by the
    // Session's id, since a Session is not a Job and `/jobs/:job_id` would not
    // resolve it.
    Route {
        operation: "get_session_retro",
        method: "GET",
        path: "/sessions/:session_id/retro",
    },
    Route {
        operation: "write_session_retro",
        method: "POST",
        path: "/sessions/:session_id/retro",
    },
    // The retro's *What it worked with* part, and his hand of its updates to the Job.
    Route {
        operation: "get_retro_worked_with",
        method: "GET",
        path: "/sessions/:session_id/retro/worked_with",
    },
    Route {
        operation: "hand_retro_worked_with",
        method: "POST",
        path: "/sessions/:session_id/retro/worked_with/hand",
    },
    // Every retro's items across Jobs, for the Lessons page. Not under
    // `/jobs`: an item is about a Job and the list is about none of them.
    Route {
        operation: "list_lessons",
        method: "GET",
        path: "/lessons",
    },
    Route {
        operation: "start_lesson_session",
        method: "POST",
        path: "/lessons/:lesson_id/session",
    },
    Route {
        operation: "start_lessons_session",
        method: "POST",
        path: "/lessons/session",
    },
    Route {
        operation: "disagree_lesson",
        method: "POST",
        path: "/lessons/:lesson_id/disagree",
    },
    Route {
        operation: "file_lesson",
        method: "POST",
        path: "/lessons/:lesson_id/file",
    },
    Route {
        operation: "keep_lesson",
        method: "POST",
        path: "/lessons/:lesson_id/keep",
    },
    // The Logbook: what Armada learned, and a person's acts on an entry.
    Route {
        operation: "get_logbook",
        method: "GET",
        path: "/logbook",
    },
    Route {
        operation: "teach_logbook_entry",
        method: "POST",
        path: "/logbook/entries",
    },
    Route {
        operation: "edit_logbook_entry",
        method: "POST",
        path: "/logbook/entries/:entry_id/edit",
    },
    Route {
        operation: "lock_logbook_entry",
        method: "POST",
        path: "/logbook/entries/:entry_id/lock",
    },
    Route {
        operation: "forget_logbook_entry",
        method: "POST",
        path: "/logbook/entries/:entry_id/forget",
    },
    Route {
        operation: "tidy_logbook",
        method: "POST",
        path: "/logbook/tidy",
    },
    Route {
        operation: "organize_logbook",
        method: "POST",
        path: "/logbook/organize",
    },
    Route {
        operation: "apply_organize_logbook",
        method: "POST",
        path: "/logbook/organize/apply",
    },
    Route {
        operation: "dismiss_organize_logbook",
        method: "POST",
        path: "/logbook/organize/dismiss",
    },
    // Teaching: something a person pressed Teach on, read into a proposal, kept as an entry and mods.
    Route {
        operation: "read_teaching",
        method: "POST",
        path: "/teachings/read",
    },
    Route {
        operation: "save_teaching",
        method: "POST",
        path: "/teachings",
    },
    Route {
        operation: "list_word_rules",
        method: "GET",
        path: "/teachings/words",
    },
    // Standing rules: kept by a person or a Job, told to each Job once.
    Route {
        operation: "add_standing_rule",
        method: "POST",
        path: "/standing_rules",
    },
    Route {
        operation: "retire_standing_rule",
        method: "POST",
        path: "/standing_rules/retire",
    },
    Route {
        operation: "list_standing_rules",
        method: "GET",
        path: "/standing_rules",
    },
    // Two model calls over the open items, neither of which stores anything.
    // `review` is a literal segment beside `:lesson_id`, which axum ranks first.
    Route {
        operation: "review_lessons",
        method: "POST",
        path: "/lessons/review",
    },
    Route {
        operation: "ask_lesson",
        method: "POST",
        path: "/lessons/:lesson_id/ask",
    },
];
