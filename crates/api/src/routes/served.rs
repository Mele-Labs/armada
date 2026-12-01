//! The inventory: every operation M1 serves, declared once as data.
//!
//! **Split out of `crate::routes` when that file crossed the 900-line rule.**
//! The router and the table it is compared against are two different things,
//! and the file named for the router now holds the router. The gate rule reads
//! both halves as one text — `xtask/src/rules_protocol.rs`.
//!
//! **Split again at the 1200-line rule**, into tables joined at compile time: Studios' in
//! [`studios`](mod@studios), event kinds in [`events`](mod@events), workflows' in [`authoring`](mod@authoring), settings in
//! [`settings`](mod@settings), Autopilot's in [`autopilot`](mod@autopilot), a pull request panel's
//! in [`pull_request_panel`](mod@pull_request_panel), repositories and Kit in
//! [`repositories`](mod@repositories), retros, Lessons and the Logbook in [`retro`](mod@retro), runs and Servers
//! in [`runs`](mod@runs), his other Macs' in [`other_macs`](mod@other_macs), and every other row here. Each is a subject a reader opens on its own;
//! [`SERVED`] stays one slice. The gate rule reads every file — `xtask/src/rules_protocol.rs`.

mod judge;
mod story;
mod authoring;
mod autopilot;
mod events;
mod features;
mod hosted_sessions;
mod other_macs;
mod outside;
mod pull_request_panel;
mod repositories;
mod retro;
mod runs;
mod settings;
mod studios;

/// One operation, and where it is served.
///
/// `operation` is the key in `crates/ipc/operations/`, spelled exactly as
/// that file spells it, so comparing the two needs a set lookup and no mapping.
#[derive(Clone, Copy)]
pub struct Route {
    pub operation: &'static str,
    pub method: &'static str,
    pub path: &'static str,
}

/// The operations M1 serves — a deliberate subset of the inventory, not all of it.
///
/// The rest of the inventory, the `/v0` lifeboat and protocol-mismatch handling are
/// the Ship milestone's. Nothing here stubs them: a route that answers with a
/// placeholder is worse than one that 404s, because a client cannot tell the
/// difference between not built and not working.
///
/// An act's row spells its key in the last segment where it can: not
/// `redispatch`, with no `redispatch_drone` to tell apart, nor Pulse's kills,
/// on paths Bridge set first (`crate::processes`).
pub const SERVED: &[Route] = &joined::<
    {
        ROUTES.len()
            + studios::ROUTES.len()
            + events::ROUTES.len()
            + authoring::ROUTES.len()
            + settings::ROUTES.len()
            + outside::ROUTES.len()
            + hosted_sessions::ROUTES.len()
            + autopilot::ROUTES.len()
            + pull_request_panel::ROUTES.len()
            + repositories::ROUTES.len()
            + retro::ROUTES.len()
            + runs::ROUTES.len()
            + judge::ROUTES.len()
            + story::ROUTES.len()
            + other_macs::ROUTES.len()
            + features::ROUTES.len()
    },
>([
    ROUTES,
    studios::ROUTES,
    events::ROUTES,
    authoring::ROUTES,
    settings::ROUTES,
    outside::ROUTES,
    hosted_sessions::ROUTES,
    autopilot::ROUTES,
    pull_request_panel::ROUTES,
    repositories::ROUTES,
    retro::ROUTES,
    runs::ROUTES,
    judge::ROUTES,
    story::ROUTES,
    other_macs::ROUTES,
    features::ROUTES,
]);

/// The fifteen tables as one, in order. A count that disagrees with `N` fails the build.
const fn joined<const N: usize>(tables: [&[Route]; 16]) -> [Route; N] {
    // Filled from the first row: a literal `Route` here would read as a row to the gate rule.
    let mut out = [tables[0][0]; N];
    let (mut table, mut at) = (0, 0);
    while table < tables.len() {
        let mut row = 0;
        while row < tables[table].len() {
            out[at] = tables[table][row];
            at += 1;
            row += 1;
        }
        table += 1;
    }
    assert!(at == N, "the joined table is the sum of its parts");
    out
}

/// Every row no other table here holds.
const ROUTES: &[Route] = &[
    // The build Fleet runs on, beside `/capacity` and for its reason: it is
    // Fleet's, not a Job's. The change spells its act in the last segment the
    // way `/limits/save` does.
    Route {
        operation: "get_fleet_build",
        method: "GET",
        path: "/fleet/build",
    },
    Route {
        operation: "change_fleet_build",
        method: "POST",
        path: "/fleet/build/change",
    },
    Route {
        operation: "update_mac",
        method: "POST",
        path: "/macs/update",
    },
    Route {
        operation: "revert_fleet_build",
        method: "POST",
        path: "/fleet/build/revert",
    },
    Route {
        operation: "get_preview_offers",
        method: "GET",
        path: "/fleet/build/offers",
    },
    Route {
        operation: "skip_preview_refresh",
        method: "POST",
        path: "/fleet/build/offers/skip",
    },
    Route {
        operation: "get_build_notes",
        method: "GET",
        path: "/fleet/build/notes",
    },
    Route {
        operation: "mark_build_note_looked_at",
        method: "POST",
        path: "/fleet/build/notes/looked_at",
    },
    Route {
        operation: "send_build_note_feedback",
        method: "POST",
        path: "/fleet/build/notes/feedback",
    },
    Route {
        operation: "answer_ready_to_try",
        method: "POST",
        path: "/sessions/ready_to_try/answer",
    },
    Route {
        operation: "pick_fleet_build_job",
        method: "POST",
        path: "/fleet/build/pick",
    },
    Route {
        operation: "swap_fleet_build",
        method: "POST",
        path: "/fleet/build/swap",
    },
    Route {
        operation: "keep_fleet_build",
        method: "POST",
        path: "/fleet/build/keep",
    },
    // The permission path, `#1389`: the door calls it, and a hosted Job's answer is `answer_session_ask`.
    Route {
        operation: "ask_the_person",
        method: "POST",
        path: "/calls/permission",
    },
    // A pull request by repository and number, and the acts a Session takes on
    // one. Beside `merge_pull_request`, which is a Job's and not this.
    Route {
        operation: "get_pull_request",
        method: "GET",
        path: "/pull_requests/:repository/:number",
    },
    Route {
        operation: "ready_pull_request",
        method: "POST",
        path: "/pull_requests/:repository/:number/ready",
    },
    Route {
        operation: "merge_pull_request_by_number",
        method: "POST",
        path: "/pull_requests/:repository/:number/merge",
    },
    Route {
        operation: "enable_auto_merge",
        method: "POST",
        path: "/pull_requests/:repository/:number/auto_merge",
    },
    Route {
        operation: "refresh_pull_request",
        method: "POST",
        path: "/pull_requests/:repository/:number/refresh",
    },
    Route {
        operation: "report_session",
        method: "POST",
        path: "/sessions/report",
    },
    Route {
        operation: "list_sessions",
        method: "GET",
        path: "/sessions",
    },
    Route {
        operation: "who_owns",
        method: "GET",
        path: "/sessions/owner",
    },
    Route {
        operation: "recall",
        method: "GET",
        path: "/logbook/recall",
    },
    Route {
        operation: "get_logbook_for_subagent",
        method: "POST",
        path: "/logbook/subagent",
    },
    Route {
        operation: "get_session_usage",
        method: "GET",
        path: "/sessions/usage",
    },
    Route {
        operation: "get_session_system",
        method: "GET",
        path: "/sessions/system",
    },
    Route {
        operation: "stop_process",
        method: "POST",
        path: "/sessions/stop_process",
    },
    Route {
        operation: "stop_running",
        method: "POST",
        path: "/sessions/stop_running",
    },
    Route {
        operation: "get_usage_summary",
        method: "GET",
        path: "/usage/summary",
    },
    Route {
        operation: "get_usage_spent",
        method: "GET",
        path: "/usage/spent",
    },
    Route {
        operation: "get_usage_waste",
        method: "GET",
        path: "/usage/waste",
    },
    Route {
        operation: "get_usage_adjustments",
        method: "GET",
        path: "/usage/adjustments",
    },
    Route {
        operation: "get_job_timeline",
        method: "GET",
        path: "/usage/job_timeline",
    },
    Route {
        operation: "get_usage_time",
        method: "GET",
        path: "/usage/time",
    },
    Route {
        operation: "get_usage_hours",
        method: "GET",
        path: "/usage/hours",
    },
    Route {
        operation: "get_job_time",
        method: "GET",
        path: "/sessions/time",
    },
    Route {
        operation: "get_usage_rules",
        method: "GET",
        path: "/usage/rules",
    },
    Route {
        operation: "get_session_loadout",
        method: "GET",
        path: "/sessions/loadout",
    },
    Route {
        operation: "get_attachment_history",
        method: "GET",
        path: "/sessions/attachment_history",
    },
    Route {
        operation: "read_loadout_item",
        method: "GET",
        path: "/sessions/loadout/item",
    },
    Route {
        operation: "rename_session",
        method: "POST",
        path: "/sessions/rename",
    },
    Route {
        operation: "name_session",
        method: "POST",
        path: "/sessions/name",
    },
    Route {
        operation: "start_session_run",
        method: "POST",
        path: "/sessions/run/start",
    },
    Route {
        operation: "run_session_shell",
        method: "POST",
        path: "/sessions/shell",
    },
    Route {
        operation: "stop_session_run",
        method: "POST",
        path: "/sessions/run/stop",
    },
    Route {
        operation: "write_session_run",
        method: "POST",
        path: "/sessions/run/write",
    },
    Route {
        operation: "resize_session_run",
        method: "POST",
        path: "/sessions/run/resize",
    },
    Route {
        operation: "observe_session_run",
        method: "GET",
        path: "/sessions/run/:run_id/observe",
    },
    // A Job's shell is a run: what it prints, and its keys, size and stop, are the rows above.
    Route {
        operation: "open_terminal",
        method: "POST",
        path: "/sessions/terminal/open",
    },
    Route {
        operation: "start_terminal_run",
        method: "POST",
        path: "/sessions/terminal/run",
    },
    Route {
        operation: "start_side_job",
        method: "POST",
        path: "/sessions/side_job/start",
    },
    Route {
        operation: "type_in_terminal",
        method: "POST",
        path: "/sessions/terminal/type",
    },
    Route {
        operation: "read_terminal",
        method: "GET",
        path: "/sessions/terminal/read",
    },
    Route {
        operation: "list_terminals",
        method: "GET",
        path: "/sessions/terminal/list",
    },
    Route {
        operation: "rename_terminal",
        method: "POST",
        path: "/sessions/terminal/rename",
    },
    Route {
        operation: "show_terminal",
        method: "POST",
        path: "/sessions/terminal/show",
    },
    // The Job browser: each act held until Bridge answers it, and Bridge's answer.
    Route {
        operation: "browser_open",
        method: "POST",
        path: "/sessions/browser/open",
    },
    Route {
        operation: "browser_click",
        method: "POST",
        path: "/sessions/browser/click",
    },
    Route {
        operation: "browser_type",
        method: "POST",
        path: "/sessions/browser/type",
    },
    Route {
        operation: "browser_snapshot",
        method: "POST",
        path: "/sessions/browser/snapshot",
    },
    Route {
        operation: "browser_screenshot",
        method: "POST",
        path: "/sessions/browser/screenshot",
    },
    Route {
        operation: "browser_wait_for",
        method: "POST",
        path: "/sessions/browser/wait_for",
    },
    Route {
        operation: "browser_evaluate",
        method: "POST",
        path: "/sessions/browser/evaluate",
    },
    Route {
        operation: "answer_browser_request",
        method: "POST",
        path: "/sessions/browser/answer",
    },
    Route {
        operation: "sign_in",
        method: "POST",
        path: "/sessions/browser/sign_in",
    },
    Route {
        operation: "take_browser_secret",
        method: "POST",
        path: "/sessions/browser/secret",
    },
    Route {
        operation: "get_sign_ins",
        method: "GET",
        path: "/sessions/browser/sign_ins",
    },
    Route {
        operation: "raise_browser_ask",
        method: "POST",
        path: "/sessions/browser/ask",
    },
    Route {
        operation: "end_browser_ask",
        method: "POST",
        path: "/sessions/browser/ask/end",
    },
    Route {
        operation: "show_window",
        method: "POST",
        path: "/sessions/window",
    },
    Route {
        operation: "check_before_pr",
        method: "POST",
        path: "/sessions/pre_pr",
    },
    Route {
        operation: "withdraw_window",
        method: "POST",
        path: "/sessions/withdraw_window",
    },
    Route {
        operation: "withdraw_sketch",
        method: "POST",
        path: "/sessions/withdraw_sketch",
    },
    Route {
        operation: "withdraw_document",
        method: "POST",
        path: "/sessions/withdraw_document",
    },
    Route {
        operation: "comment_margin",
        method: "POST",
        path: "/sessions/margin/comment",
    },
    Route {
        operation: "send_held_margin",
        method: "POST",
        path: "/sessions/margin/send_held",
    },
    Route {
        operation: "act_on_margin_thread",
        method: "POST",
        path: "/sessions/margin/act",
    },
    Route {
        operation: "get_margin_threads",
        method: "GET",
        path: "/sessions/margin",
    },
    Route {
        operation: "answer_thread",
        method: "POST",
        path: "/sessions/margin/answer",
    },
    Route {
        operation: "suggest_edit",
        method: "POST",
        path: "/sessions/margin/suggest",
    },
    Route {
        operation: "show_sketch",
        method: "POST",
        path: "/sessions/sketch",
    },
    Route {
        operation: "show_graph",
        method: "POST",
        path: "/sessions/graph",
    },
    Route {
        operation: "graph_points",
        method: "POST",
        path: "/sessions/graph/points",
    },
    Route {
        operation: "withdraw_graph",
        method: "POST",
        path: "/sessions/graph/withdraw",
    },
    Route {
        operation: "list_graphs",
        method: "GET",
        path: "/sessions/graphs",
    },
    Route {
        operation: "get_style_sources",
        method: "GET",
        path: "/sessions/style_sources",
    },
    Route {
        operation: "get_design_catalogue",
        method: "GET",
        path: "/sessions/design_catalogue",
    },
    Route {
        operation: "get_kept_styles",
        method: "GET",
        path: "/sessions/kept_styles",
    },
    Route {
        operation: "show_file",
        method: "POST",
        path: "/sessions/show_file",
    },
    Route {
        operation: "get_shown_file",
        method: "GET",
        path: "/sessions/shown",
    },
    Route {
        operation: "get_lead_picture",
        method: "GET",
        path: "/sessions/lead_picture",
    },
    Route {
        operation: "record_plan",
        method: "POST",
        path: "/sessions/plan",
    },
    Route {
        operation: "approve_plan",
        method: "POST",
        path: "/sessions/plan/approve",
    },
    Route {
        operation: "send_plan_changes",
        method: "POST",
        path: "/sessions/plan/changes",
    },
    Route {
        operation: "report_session_check",
        method: "POST",
        path: "/sessions/checks",
    },
    Route {
        operation: "ask_for_slot",
        method: "POST",
        path: "/sessions/slot_wanted",
    },
    Route {
        operation: "get_session_check_output",
        method: "GET",
        path: "/sessions/checks/:run/output",
    },
    Route {
        operation: "observe_session_check",
        method: "GET",
        path: "/sessions/checks/:run/observe",
    },
    Route {
        operation: "stop_session_check",
        method: "POST",
        path: "/sessions/checks/:run/stop",
    },
    Route {
        operation: "force_stop_session_check",
        method: "POST",
        path: "/sessions/checks/:run/force_stop",
    },
    Route {
        operation: "ask_in_window",
        method: "POST",
        path: "/sessions/window/ask",
    },
    Route {
        operation: "propose_draft",
        method: "POST",
        path: "/sessions/draft",
    },
    Route {
        operation: "withdraw_draft",
        method: "POST",
        path: "/sessions/withdraw_draft",
    },
    Route {
        operation: "handoff_brief",
        method: "POST",
        path: "/sessions/handoff_brief",
    },
    Route {
        operation: "answer_sketch",
        method: "POST",
        path: "/sessions/sketch/answer",
    },
    Route {
        operation: "answer_document",
        method: "POST",
        path: "/sessions/document/answer",
    },
    Route {
        operation: "window_closed",
        method: "POST",
        path: "/sessions/window/closed",
    },
    Route {
        operation: "open_native_walk",
        method: "POST",
        path: "/sessions/window/open",
    },
    Route {
        operation: "take_window_sign_in",
        method: "POST",
        path: "/sessions/window/sign_in",
    },
    Route {
        operation: "window_failed",
        method: "POST",
        path: "/sessions/window/failed",
    },
    Route {
        operation: "claim_pull_request",
        method: "POST",
        path: "/sessions/claim_pull_request",
    },
    Route {
        operation: "claim_issue",
        method: "POST",
        path: "/sessions/claim_issue",
    },
    Route {
        operation: "take_main_red",
        method: "POST",
        path: "/sessions/take_main_red",
    },
    Route {
        operation: "call_test_flaky",
        method: "POST",
        path: "/sessions/call_test_flaky",
    },
    Route {
        operation: "waiting_for",
        method: "POST",
        path: "/sessions/waiting",
    },
    Route {
        operation: "all_done",
        method: "POST",
        path: "/sessions/done",
    },
    Route {
        operation: "defer_later",
        method: "POST",
        path: "/sessions/defer_later",
    },
    Route {
        operation: "offer_preview",
        method: "POST",
        path: "/sessions/offer_preview",
    },
    Route {
        operation: "withdraw_preview",
        method: "POST",
        path: "/sessions/withdraw_preview",
    },
    Route {
        operation: "settle_later",
        method: "POST",
        path: "/sessions/settle_later",
    },
    Route {
        operation: "dispute_fleet",
        method: "POST",
        path: "/sessions/dispute_fleet",
    },
    Route {
        operation: "report_bug",
        method: "POST",
        path: "/sessions/report_bug",
    },
    Route {
        operation: "raise_conflict",
        method: "POST",
        path: "/sessions/raise_conflict",
    },
    Route {
        operation: "ask_held",
        method: "POST",
        path: "/sessions/ask_held",
    },
    Route {
        operation: "withdraw_held",
        method: "POST",
        path: "/sessions/withdraw_held",
    },
    Route {
        operation: "settle_clash",
        method: "POST",
        path: "/sessions/settle_clash",
    },
    Route {
        operation: "message_job",
        method: "POST",
        path: "/sessions/message_job",
    },
    Route {
        operation: "list_bug_reports",
        method: "GET",
        path: "/bug_reports",
    },
    Route {
        operation: "keep_bug_report",
        method: "POST",
        path: "/bug_reports/:report_id/keep",
    },
    Route {
        operation: "drop_bug_report",
        method: "POST",
        path: "/bug_reports/:report_id/drop",
    },
    Route {
        operation: "finish_up",
        method: "POST",
        path: "/sessions/finish_up",
    },
    Route {
        operation: "mark_annotation_done",
        method: "POST",
        path: "/sessions/annotation_done",
    },
    Route {
        operation: "claim_note",
        method: "POST",
        path: "/sessions/claim_note",
    },
    Route {
        operation: "resolve_pull_request_note",
        method: "POST",
        path: "/sessions/pull_request_note_resolved",
    },
    Route {
        operation: "mark_check_finding",
        method: "POST",
        path: "/sessions/check_findings",
    },
    Route {
        operation: "answer_waiting",
        method: "POST",
        path: "/sessions/waiting/answer",
    },
    Route {
        operation: "answer_waiting_parts",
        method: "POST",
        path: "/sessions/waiting/answer_parts",
    },
    Route {
        operation: "free_slot",
        method: "POST",
        path: "/sessions/slot_choice/free",
    },
    Route {
        operation: "move_in_line",
        method: "POST",
        path: "/sessions/line/move",
    },
    Route {
        operation: "talk_to_operator",
        method: "POST",
        path: "/operator/talk",
    },
    Route {
        operation: "operator_talk",
        method: "GET",
        path: "/operator/talk",
    },
    Route {
        operation: "operator_in_front",
        method: "POST",
        path: "/operator/front",
    },
    Route {
        operation: "operator_page",
        method: "GET",
        path: "/operator/page",
    },
    Route {
        operation: "operator_answer",
        method: "POST",
        path: "/operator/page/answer",
    },
    Route {
        operation: "operator_turn_order",
        method: "POST",
        path: "/operator/page/order",
    },
    Route {
        operation: "operator_later",
        method: "POST",
        path: "/operator/page/later",
    },
    Route {
        operation: "raise_card",
        method: "POST",
        path: "/operator/cards",
    },
    Route {
        operation: "revise_card",
        method: "POST",
        path: "/operator/cards/revise",
    },
    Route {
        operation: "settle_card",
        method: "POST",
        path: "/operator/cards/settle",
    },
    Route {
        operation: "report_card",
        method: "POST",
        path: "/operator/cards/report",
    },
    Route {
        operation: "list_operator_acts",
        method: "GET",
        path: "/operator/acts",
    },
    Route {
        operation: "set_operator_acts",
        method: "POST",
        path: "/operator/acts",
    },
    Route {
        operation: "list_operator_settings",
        method: "GET",
        path: "/operator/settings",
    },
    Route {
        operation: "set_operator_settings",
        method: "POST",
        path: "/operator/settings",
    },
    Route {
        operation: "report_bridge_error",
        method: "POST",
        path: "/operator/errors",
    },
    Route {
        operation: "confirm_operator_order",
        method: "POST",
        path: "/operator/orders",
    },
    Route {
        operation: "operator_orders",
        method: "GET",
        path: "/operator/orders",
    },
    Route {
        operation: "remove_operator_order",
        method: "POST",
        path: "/operator/orders/remove",
    },
    Route {
        operation: "dismiss_waiting",
        method: "POST",
        path: "/sessions/waiting/dismiss",
    },
    Route {
        operation: "answer_items",
        method: "POST",
        path: "/sessions/items/answer",
    },
    Route {
        operation: "dismiss_items",
        method: "POST",
        path: "/sessions/items/dismiss",
    },
    Route {
        operation: "convert_draft_to_document",
        method: "POST",
        path: "/sessions/draft/document",
    },
    Route {
        operation: "quiz",
        method: "POST",
        path: "/sessions/quiz",
    },
    Route {
        operation: "answer_quiz_round",
        method: "POST",
        path: "/sessions/quiz/answer",
    },
    Route {
        operation: "discuss_quiz_question",
        method: "POST",
        path: "/sessions/quiz/discuss",
    },
    Route {
        operation: "reopen_waiting",
        method: "POST",
        path: "/sessions/waiting/reopen",
    },
    Route {
        operation: "list_closed_waiting",
        method: "GET",
        path: "/sessions/waiting/closed",
    },
    Route {
        operation: "get_needs_you",
        method: "GET",
        path: "/sessions/needs_you",
    },
    Route {
        operation: "list_to_review",
        method: "GET",
        path: "/sessions/to_review",
    },
    Route {
        operation: "done_waiting",
        method: "POST",
        path: "/sessions/waiting/done",
    },
    Route {
        operation: "confirm_waiting",
        method: "POST",
        path: "/sessions/waiting/confirm",
    },
    Route {
        operation: "confirm_later",
        method: "POST",
        path: "/sessions/later/confirm",
    },
    Route {
        operation: "list_manifests",
        method: "GET",
        path: "/manifests",
    },
    Route {
        operation: "list_models",
        method: "GET",
        path: "/models",
    },
    // What Fleet is holding disk for, read across every Job at once. Not under
    // `/jobs/:job_id` and not a field on one: the question is which of these to
    // give back, which is asked of the set and answered by comparing them.
    Route {
        operation: "list_worktrees",
        method: "GET",
        path: "/worktrees",
    },
    // The pool beside them, reshaped on this machine: a slot added, removed,
    // closed or reopened.
    Route {
        operation: "change_slot_pool",
        method: "POST",
        path: "/worktrees/slots",
    },
    // An act on a stranded slot of that pool: the Scout that reads it, and
    // what a person then does with the work.
    Route {
        operation: "rescue_slot",
        method: "POST",
        path: "/worktrees/slots/rescue",
    },
    // One checkout run's output — the run socket, one owner over.
    Route {
        operation: "observe_checkout_run",
        method: "GET",
        path: "/manifest/runs/:run_id/observe",
    },
    // One server's output, as it prints — the run socket's shape per instance.
    Route {
        operation: "observe_server",
        method: "GET",
        path: "/servers/:server_id/observe",
    },
    // Fleet's own three, beside `/capacity` and for its reason: none of them is
    // a fact about any Job. `/manifests/:manifest_id` is the member read under
    // the collection `list_manifests` already serves.
    Route {
        operation: "get_health",
        method: "GET",
        path: "/health",
    },
    Route {
        operation: "get_debug_report",
        method: "GET",
        path: "/debug_report",
    },
    Route {
        operation: "get_manifest",
        method: "GET",
        path: "/manifests/:manifest_id",
    },
    // What crossed the stream, counted. **Not `/events`**, which is the socket:
    // this is the read for a caller that cannot hold one, and `?since=` carries
    // a position rather than naming a resource.
    Route {
        operation: "get_events_since",
        method: "GET",
        path: "/events/since",
    },
];
