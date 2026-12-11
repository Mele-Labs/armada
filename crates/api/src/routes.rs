//! The route table, by hand, and the state every handler is given.
//!
//! # Hand-written, and that is the accepted cost
//!
//! A typo in a path here is a runtime 404, not a compile error. That trade was
//! made deliberately against carrying a codegen toolchain, and it is why
//! [`SERVED`] exists: every route is declared once as data beside the operation
//! name `crates/ipc/operations/` keys it under, so a test can walk the
//! table and prove each row is actually routed. **A route that exists in the
//! inventory and nowhere in the router is exactly the failure this shape is
//! paying for.**
//!
//! # One listener
//!
//! The WebSocket upgrade is an extractor in this same `Router`. There is no
//! second port: queries and commands answer over HTTP because they are
//! request-response, and only the unsolicited push needs the socket.
//!
//! # The handlers are next door, and the table is one module down
//!
//! `crate::queries` reads, `crate::commands` writes, `crate::sockets` upgrades.
//! [`SERVED`] is [`served`](mod@served)'s, having moved there when this file
//! crossed the 900-line rule; the gate reads the two halves as one text.

use axum::middleware::from_fn_with_state;
use axum::routing::{get, post};
use axum::Router;

use crate::amending::edit_manifest;
use crate::commands::{catch_up_checkout, change_slot_pool, checkout_to_pull_request, rescue_slot};
use crate::conversing::{ask_the_person, tell_session};
use crate::editing::{get_manifest_file, save_manifest_file};
use crate::fleetwide::{get_events_since, get_health, get_manifest};
use crate::building::{
    change_fleet_build, get_fleet_build, get_preview_offers, keep_fleet_build, pick_fleet_build_job, revert_fleet_build, update_mac,
    skip_preview_refresh, swap_fleet_build, get_build_notes, mark_build_note_looked_at, send_build_note_feedback,
    answer_ready_to_try, try_ready_to_try, switch_off_car,
};
use crate::limiting::{change_limit, clean_disk, get_limits, get_vitals, save_limits};
use crate::preferring::{get_home_layout, get_preferences, save_home_layout, save_preferences};
use crate::queries::{
    get_manifest_drift, get_manifest_reading, list_manifests, list_models, list_workflows,
    list_worktrees, search_files,
};
use crate::rehearsing::{
    get_checkout_run_diff, get_checkout_run_output, get_checkout_run_sheet, list_checkout_runs,
    observe_checkout_run, start_checkout_run, start_checkout_verify, stop_checkout_run,
    undo_checkout_run,
};
use crate::repositories::{
    add_repository, checkout_diff, clone_repository, create_project, get_merge_line_view, get_merge_lines, link_repository, list_forge_repositories, list_repositories, read_request_repository,
};
use crate::repository_allow::{get_repository_allowed_commands, remove_repository_allowed_command};
use crate::served::Served;
use crate::bay_history::get_slot_history;
use crate::timeline::get_fleet_timeline;
use crate::servers::{list_servers, observe_server, start_server, stop_server};
use crate::sockets::{events, observe_land_check};
use crate::studios::{
    add_studio_node, ask_scout, capture_studio_note, create_studio, decide_studio_edge,
    defer_on_studio, delete_studio, edit_studio_draft, edit_studio_link,
    edit_studio_sketch, get_studio, get_studio_frame, group_studio_nodes, list_studios,
    move_studio_node, propose_studio_edge, read_in_link, remove_studio_nodes, rename_studio,
    settle_contradiction, start_scout, start_studio_run, start_studio_server, stop_scout,
    write_up_studio_node,
};

/// The inventory this router is compared against, row by row.
mod served;

pub use served::{Route, SERVED};

/// The one listener: the HTTP surface, the Drone's endpoint and the agent's
/// door, on one port.
///
/// **The surface is built twice on purpose.** The agent's door makes every
/// tool call against it rather than against the daemon, and a router that held
/// itself is not a value — so it is handed its own copy of the same table.
///
/// **This is the only way to build a served router, and the refusal is on it.**
/// [`surface`] is private and the door's copy is reachable only through the
/// door, so there is no arrangement of this crate's parts that puts a route on
/// the listener with no [`crate::callers::refuse_a_page`] in front of it. The
/// door's own calls carry no `Origin` — they are built here, not forwarded —
/// so a tool call passes exactly as a Bridge request does.
pub fn router(served: Served) -> Router {
    let served_run_id = served.run_id().clone();
    let refusing_a_page =
        from_fn_with_state(served.run_id().clone(), crate::callers::refuse_a_page);
    // Over the listener and not the door's copy: what the door offers a Job is the inventory's
    // `agent_access`, and this refuses the same routes reached around it.
    let refusing_a_job = from_fn_with_state(served.clone(), crate::callers::refuse_a_job);
    let waiting = served
        .waiting_on()
        .map(|over| (over, served.run_id().clone()));
    let phone = from_fn_with_state(served.clone(), crate::phone_share::to_the_phone);
    let app = surface(served.clone())
        .merge(crate::door::mounted(served.clone(), surface(served)))
        .layer(phone);
    // Inside the refusal, so a page is turned away at once and not after the wait.
    let app = match waiting {
        Some(waiting) => app.layer(from_fn_with_state(
            waiting,
            crate::reconciling::hold_commands,
        )),
        None => app,
    };
    // Outermost, so it sees a 413 from any layer or extractor beneath it.
    let naming_a_413 = from_fn_with_state(served_run_id, crate::too_large::name_a_413);
    app.layer(refusing_a_job)
        .layer(refusing_a_page)
        .layer(naming_a_413)
}

/// The HTTP surface and the Drone's endpoint: every route but the door.
fn surface(served: Served) -> Router {
    Router::new()
        .route("/workflows", get(list_workflows))
        .route(
            "/workflows/definition",
            get(crate::repositories::get_workflow),
        )
        .route(
            "/workflows/left_out",
            get(crate::repositories::list_left_out_workflows),
        )
        .route(
            "/workflows/steps",
            get(crate::repositories::get_workflow_steps),
        )
        .route(
            "/workflows/lanes",
            get(crate::lifecycles::get_workflow_lanes),
        )
        .route(
            "/workflows/save",
            post(crate::repositories::save_workflow),
        )
        .route(
            "/workflows/draft",
            get(crate::repositories::get_workflow_draft)
                .put(crate::repositories::put_workflow_draft)
                .delete(crate::repositories::discard_workflow_draft),
        )
        .route(
            "/workflows/draft/publish",
            post(crate::repositories::publish_workflow_draft),
        )
        .route(
            "/workflows/versions",
            get(crate::repositories::get_workflow_versions),
        )
        .route(
            "/workflows/revert",
            post(crate::repositories::revert_workflow),
        )
        .route(
            "/workflows/delete",
            post(crate::repositories::delete_workflow_copy),
        )
        .route(
            "/workflows/reset",
            post(crate::repositories::reset_workflow_copy),
        )
        .route(
            "/workflows/changes",
            get(crate::repositories::list_workflow_changes),
        )
        .route(
            "/workflows/changes/ask",
            post(crate::repositories::ask_workflow_change),
        )
        .route(
            "/workflows/changes/propose_new",
            post(crate::repositories::propose_new_workflow),
        )
        .route(
            "/workflows/changes/propose",
            post(crate::repositories::propose_workflow_change),
        )
        .route(
            "/workflows/changes/approve",
            post(crate::repositories::approve_workflow_change),
        )
        .route(
            "/workflows/changes/dismiss",
            post(crate::repositories::dismiss_workflow_change),
        )
        .route(
            "/workflows/changes/send_back",
            post(crate::repositories::send_back_workflow_change),
        )
        .route(
            "/workflows/changes/build",
            post(crate::repositories::build_workflow_support),
        )
        .route(
            "/workflows/propose",
            post(crate::repositories::propose_workflow_to_armada),
        )
        .route("/clashes", get(crate::clashing::list_write_clashes))
        .route("/clashes/all", get(crate::clashing::list_all_write_clashes))
        .route("/clashes/file", get(crate::clashing::read_clash_file))
        .route("/sessions/file_change", get(crate::clashing::get_session_file_change))
        .route("/repository_areas", get(crate::clashing::list_repository_areas))
        .route("/slot_touches", get(crate::clashing::list_slot_touches))
        .route(
            "/pull_requests/:repository/:number",
            get(crate::pull_requests::get_pull_request),
        )
        .route(
            "/pull_requests/:repository/:number/ready",
            post(crate::pull_requests::ready_pull_request),
        )
        .route(
            "/pull_requests/:repository/:number/merge",
            post(crate::pull_requests::merge_pull_request_by_number),
        )
        .route(
            "/pull_requests/:repository/:number/auto_merge",
            post(crate::pull_requests::enable_auto_merge),
        )
        .route(
            "/pull_requests/:repository/:number/refresh",
            post(crate::pull_requests::refresh_pull_request),
        )
        .merge(crate::issues::mounted())
        .route(
            "/pull_request_details/:repository/:number",
            get(crate::pull_request_panel::get_pull_request_detail),
        )
        .route(
            "/pull_request_files/:repository/:number",
            get(crate::pull_request_panel::get_pull_request_file),
        )
        .route(
            "/pull_request_patches/:repository/:number",
            get(crate::pull_request_panel::get_pull_request_patches),
        )
        .route(
            "/pull_request_file_contents/:repository/:number",
            get(crate::pull_request_panel::get_pull_request_file_content),
        )
        .route(
            "/pull_request_commit_patches/:repository/:number/:commit",
            get(crate::pull_request_panel::get_pull_request_commit_patches),
        )
        .route(
            "/pull_request_writes/:repository",
            post(crate::pull_request_panel::write_pull_request),
        )
        .route("/review_lists", get(crate::pull_request_panel::get_review_lists))
        .route(
            "/review_threads/:repository",
            post(crate::pull_request_panel::resolve_review_thread),
        )
        .route(
            "/review_tools/:repository",
            get(crate::pull_request_panel::list_review_tools)
                .post(crate::pull_request_panel::save_review_tool),
        )
        .route(
            "/review_runs/:repository",
            post(crate::pull_request_panel::start_review_run),
        )
        .route(
            "/review_runs/:repository/:number",
            get(crate::pull_request_panel::get_review_runs),
        )
        .route(
            "/review_stops/:repository",
            post(crate::pull_request_panel::stop_review_run),
        )
        .route("/review_checks/waive", post(crate::pull_request_panel::waive_check_finding))
        .route("/review_checks/send_back", post(crate::pull_request_panel::send_back_check_finding))
        .route("/review_checks/dispute", post(crate::pull_request_panel::rule_on_dispute))
        .route("/review_checks/dismiss", post(crate::pull_request_panel::dismiss_check_finding))
        .route("/review_checks/release_cap", post(crate::pull_request_panel::release_check_cap))
        .route("/review_checks/run_asked", post(crate::pull_request_panel::run_asked_checks))
        .route("/review_checks/skip_asked", post(crate::pull_request_panel::skip_asked_checks))
        .merge(crate::review_walks::mounted())
        .merge(crate::pull_review_memory::mounted())
        .merge(crate::other_macs::mounted())
        .route(
            "/pull_request_notes/:repository/:number",
            get(crate::pull_request_notes::list_pull_request_notes)
                .post(crate::pull_request_notes::save_pull_request_note),
        )
        .route(
            "/pull_request_notes/:repository/:number/:id/remove",
            post(crate::pull_request_notes::remove_pull_request_note),
        )
        .route(
            "/pull_request_notes/:repository/:number/sent",
            post(crate::pull_request_notes::send_pull_request_notes),
        )
        .route("/mods", get(crate::mods::list_mods))
        .route("/mods/scaffold", post(crate::mods::scaffold_mod))
        .route("/mods/enable", post(crate::mods::set_mod_enabled))
        .route("/mods/validate", get(crate::mods::validate_mod))
        .route("/mods/promote", post(crate::mods::promote_mod))
        .route("/mods/try", post(crate::mods::try_tracker_mod))
        .route("/mods/session", post(crate::mods::start_mod_session))
        .route("/sessions", get(crate::sessions::list_sessions))
        .route("/sessions/owner", get(crate::sessions::who_owns))
        .route("/logbook/recall", get(crate::sessions::recall))
        .route("/logbook/subagent", post(crate::sessions::get_logbook_for_subagent))
        .route("/sessions/loadout", get(crate::sessions::get_session_loadout))
        .route("/sessions/attachment_history", get(crate::sessions::get_attachment_history))
        .route("/sessions/usage", get(crate::sessions::get_session_usage))
        .route("/sessions/system", get(crate::sessions::get_session_system))
        .route("/sessions/stop_process", post(crate::sessions::stop_process))
        .route("/sessions/stop_running", post(crate::sessions::stop_running))
        .route("/usage/summary", get(crate::sessions::get_usage_summary))
        .route("/usage/spent", get(crate::sessions::get_usage_spent))
        .route("/usage/waste", get(crate::sessions::get_usage_waste))
        .route("/usage/adjustments", get(crate::sessions::get_usage_adjustments))
        .route("/usage/job_timeline", get(crate::sessions::get_job_timeline))
        .route("/usage/time", get(crate::sessions::get_usage_time))
        .route("/usage/hours", get(crate::sessions::get_usage_hours))
        .route("/sessions/time", get(crate::sessions::get_job_time))
        .route("/usage/rules", get(crate::sessions::get_usage_rules))
        .route("/sessions/loadout/item", get(crate::sessions::read_loadout_item))
        .route(
            "/sessions/rename",
            post(crate::sessions::rename_session),
        )
        .route("/sessions/name", post(crate::sessions::name_session))
        .route(
            "/sessions/run/start",
            post(crate::sessions::start_session_run),
        )
        .route("/sessions/shell", post(crate::sessions::run_session_shell))
        .route(
            "/sessions/run/stop",
            post(crate::sessions::stop_session_run),
        )
        .route(
            "/sessions/run/write",
            post(crate::sessions::write_session_run),
        )
        .route(
            "/sessions/run/resize",
            post(crate::sessions::resize_session_run),
        )
        .route(
            "/sessions/run/:run_id/observe",
            get(crate::sessions::observe_session_run),
        )
        .route("/sessions/terminal/open", post(crate::terminals::open_terminal))
        .route("/sessions/terminal/run", post(crate::terminals::start_terminal_run))
        .route("/sessions/side_job/start", post(crate::terminals::start_side_job))
        .route("/sessions/terminal/type", post(crate::terminals::type_in_terminal))
        .route("/sessions/terminal/read", get(crate::terminals::read_terminal))
        .route("/sessions/terminal/list", get(crate::terminals::list_terminals))
        .route("/sessions/terminal/rename", post(crate::terminals::rename_terminal))
        .route("/sessions/terminal/show", post(crate::terminals::show_terminal))
        .route("/sessions/browser/open", post(crate::browsing::browser_open))
        .route("/sessions/browser/click", post(crate::browsing::browser_click))
        .route("/sessions/browser/type", post(crate::browsing::browser_type))
        .route("/sessions/browser/snapshot", post(crate::browsing::browser_snapshot))
        .route("/sessions/browser/screenshot", post(crate::browsing::browser_screenshot))
        .route("/sessions/browser/wait_for", post(crate::browsing::browser_wait_for))
        .route("/sessions/browser/evaluate", post(crate::browsing::browser_evaluate))
        .route("/sessions/browser/answer", post(crate::browsing::answer_browser_request))
        .route("/sessions/browser/sign_in", post(crate::browsing::sign_in))
        .route("/sessions/browser/secret", post(crate::browsing::take_browser_secret))
        .route("/sessions/browser/sign_ins", get(crate::browsing::get_sign_ins))
        .route("/sessions/browser/ask", post(crate::browsing::raise_browser_ask))
        .route("/sessions/browser/ask/end", post(crate::browsing::end_browser_ask))
        .route(
            "/sessions/window",
            post(crate::sessions::show_window),
        )
        .route(
            "/sessions/pre_pr",
            post(crate::sessions::check_before_pr),
        )
        .route(
            "/sessions/withdraw_window",
            post(crate::sessions::withdraw_window),
        )
        .route("/sessions/withdraw_sketch", post(crate::sessions::withdraw_sketch))
        .route("/sessions/withdraw_document", post(crate::sessions::withdraw_document))
        .route("/sessions/documents/write", post(crate::sessions::write_document))
        .route("/sessions/margin/comment", post(crate::margins::comment_margin))
        .route("/sessions/margin/send_held", post(crate::margins::send_held_margin))
        .route("/sessions/margin/act", post(crate::margins::act_on_margin_thread))
        .route("/sessions/margin", get(crate::margins::get_margin_threads))
        .route("/sessions/margin/answer", post(crate::margins::answer_thread))
        .route("/sessions/margin/suggest", post(crate::margins::suggest_edit))
        .route("/sessions/sketch", post(crate::sessions::show_sketch))
        .route("/sessions/graph", post(crate::graphs::show_graph))
        .route("/sessions/graph/points", post(crate::graphs::graph_points))
        .route("/sessions/graph/withdraw", post(crate::graphs::withdraw_graph))
        .route("/sessions/graphs", get(crate::graphs::list_graphs))
        .route("/sessions/sketch/answer", post(crate::sessions::answer_sketch))
        .route("/sessions/document/answer", post(crate::sessions::answer_document))
        .route("/sessions/show_file", post(crate::sessions::show_file))
        .route("/sessions/shown", get(crate::shown::get_shown_file))
        .route("/sessions/lead_picture", get(crate::sessions::get_lead_picture))
        .route("/sessions/style_sources", get(crate::styles::get_style_sources))
        .route("/sessions/design_catalogue", get(crate::styles::get_design_catalogue))
        .route("/sessions/design_library", get(crate::design_library::get_design_library))
        .route("/sessions/component", post(crate::design_library::propose_component))
        .route("/sessions/component/answer", post(crate::design_library::answer_component))
        .route("/sessions/kept_styles", get(crate::styles::get_kept_styles))
        .route("/sessions/plan", post(crate::sessions::record_plan))
        .route("/sessions/plan/approve", post(crate::sessions::approve_plan))
        .route("/sessions/plan/changes", post(crate::sessions::send_plan_changes))
        .route("/sessions/aside", post(crate::asides::ask_aside))
        .route("/sessions/asides", get(crate::asides::list_asides))
        .route("/sessions/aside/tell", post(crate::asides::tell_aside))
        .route("/sessions/message_kinds", get(crate::story::list_message_kinds))
        .route("/sessions/message_kind/set", post(crate::story::set_message_kind))
        .route("/sessions/asks", get(crate::story::list_job_asks))
        .route("/sessions/story", get(crate::story::get_job_story))
        .route("/asks/change", post(crate::story::change_ask))
        .route("/asks/file", post(crate::story::file_ask))
        .route("/projects/asks", get(crate::story::list_feature_asks))
        .route("/sessions/questions", get(crate::story::list_job_questions))
        .route("/sessions/question/read", post(crate::story::mark_answer_read))
        .route("/sessions/judge", post(crate::judge::ask_judge))
        .route("/sessions/judge/send", post(crate::judge::send_judge_note))
        .route("/sessions/judge/dismiss", post(crate::judge::dismiss_judge_note))
        .route("/sessions/judge/read", post(crate::judge::mark_judge_read))
        .route("/judge_types", get(crate::judge::list_judge_types_unplaced))
        .route(
            "/judge_types/:repository",
            get(crate::judge::list_judge_types).post(crate::judge::save_judge_type),
        )
        .route("/judge_types/:repository/delete", post(crate::judge::delete_judge_type))
        .route(
            "/sessions/window/ask",
            post(crate::sessions::ask_in_window),
        )
        .route("/sessions/draft", post(crate::sessions::propose_draft))
        .route("/sessions/withdraw_draft", post(crate::sessions::withdraw_draft))
        .route("/sessions/withdraw_quiz", post(crate::sessions::withdraw_quiz))
        .route("/sessions/handoff_brief", post(crate::sessions::handoff_brief))
        .route(
            "/sessions/window/closed",
            post(crate::sessions::window_closed),
        )
        .route(
            "/sessions/window/open",
            post(crate::sessions::open_native_walk),
        )
        .route(
            "/sessions/window/sign_in",
            post(crate::sessions::take_window_sign_in),
        )
        .route(
            "/sessions/window/failed",
            post(crate::sessions::window_failed),
        )
        .route("/plan_usage", get(crate::hosted_sessions::get_plan_usage))
        .route("/model_downshift", get(crate::hosted_sessions::get_model_downshift))
        .route("/model_downshift/accept", post(crate::hosted_sessions::accept_downshift))
        .route("/model_downshift/restore", post(crate::hosted_sessions::restore_downshift))
        .route("/model_downshift/keep", post(crate::hosted_sessions::keep_downshift))
        .route("/model_downshift/settle", post(crate::hosted_sessions::settle_downshift))
        .route(
            "/agent/sign_in",
            get(crate::hosted_sessions::get_agent_sign_in).post(crate::hosted_sessions::start_agent_sign_in),
        )
        .route("/sessions/waiting", post(crate::sessions::waiting_for))
        .route("/sessions/done", post(crate::sessions::all_done))
        .route("/sessions/defer_later", post(crate::sessions::defer_later))
        .route("/sessions/offer_preview", post(crate::sessions::offer_preview))
        .route("/sessions/withdraw_preview", post(crate::sessions::withdraw_preview))
        .route("/sessions/settle_later", post(crate::sessions::settle_later))
        .route("/sessions/dispute_fleet", post(crate::sessions::dispute_fleet))
        .route("/sessions/report_bug", post(crate::sessions::report_bug))
        .route("/sessions/raise_conflict", post(crate::sessions::raise_conflict))
        .route("/sessions/ask_held", post(crate::sessions::ask_held))
        .route("/sessions/withdraw_held", post(crate::sessions::withdraw_held))
        .route("/sessions/settle_clash", post(crate::sessions::settle_clash))
        .route("/sessions/message_job", post(crate::sessions::message_job))
        .route("/bug_reports", get(crate::sessions::list_bug_reports))
        .route("/bug_reports/:report_id/keep", post(crate::sessions::keep_bug_report))
        .route("/bug_reports/:report_id/drop", post(crate::sessions::drop_bug_report))
        .route("/sessions/finish_up", post(crate::sessions::finish_up))
        .route("/sessions/annotation_done", post(crate::sessions::mark_annotation_done))
        .route("/sessions/claim_note", post(crate::sessions::claim_note))
        .route(
            "/sessions/pull_request_note_resolved",
            post(crate::sessions::resolve_pull_request_note),
        )
        .route("/sessions/check_findings", post(crate::sessions::mark_check_finding))
        .route("/sessions/checks_ready", post(crate::sessions::ready_for_checks))
        .route(
            "/sessions/waiting/answer",
            post(crate::hosted_sessions::answer_waiting),
        )
        .route(
            "/sessions/waiting/answer_parts",
            post(crate::hosted_sessions::answer_waiting_parts),
        )
        .route(
            "/sessions/slot_choice/free",
            post(crate::hosted_sessions::free_slot),
        )
        .route(
            "/sessions/line/move",
            post(crate::hosted_sessions::move_in_line),
        )
        .route(
            "/sessions/waiting/dismiss",
            post(crate::hosted_sessions::dismiss_waiting),
        )
        .route("/sessions/items/answer", post(crate::hosted_sessions::answer_items))
        .route("/sessions/items/dismiss", post(crate::hosted_sessions::dismiss_items))
        .route(
            "/sessions/draft/document",
            post(crate::hosted_sessions::convert_draft_to_document),
        )
        .route("/sessions/quiz", post(crate::hosted_sessions::quiz))
        .route("/sessions/quiz/answer", post(crate::hosted_sessions::answer_quiz_round))
        .route("/sessions/quiz/discuss", post(crate::hosted_sessions::discuss_quiz_question))
        .route(
            "/sessions/waiting/reopen",
            post(crate::hosted_sessions::reopen_waiting),
        )
        .route(
            "/sessions/waiting/closed",
            get(crate::sessions::list_closed_waiting),
        )
        .route("/sessions/needs_you", get(crate::sessions::get_needs_you))
        .route("/sessions/to_review", get(crate::sessions::list_to_review))
        .route("/sessions/fleet_asks/answer", post(crate::sessions::answer_fleet_ask))
        .route(
            "/sessions/waiting/done",
            post(crate::hosted_sessions::done_waiting),
        )
        .route(
            "/sessions/waiting/confirm",
            post(crate::hosted_sessions::confirm_waiting),
        )
        .route(
            "/sessions/later/confirm",
            post(crate::hosted_sessions::confirm_later),
        )
        .route(
            "/sessions/checks",
            post(crate::sessions::report_session_check),
        )
        .route(
            "/sessions/slot_wanted",
            post(crate::sessions::ask_for_slot),
        )
        .route(
            "/sessions/checks/:run/output",
            get(crate::sessions::get_session_check_output),
        )
        .route(
            "/sessions/checks/:run/observe",
            get(crate::sessions::observe_session_check),
        )
        .route(
            "/sessions/checks/:run/stop",
            post(crate::sessions::stop_session_check),
        )
        .route(
            "/sessions/checks/:run/force_stop",
            post(crate::sessions::force_stop_session_check),
        )
        .route(
            "/sessions/claim_pull_request",
            post(crate::sessions::claim_pull_request),
        )
        .route(
            "/sessions/claim_issue",
            post(crate::sessions::claim_issue),
        )
        .route(
            "/sessions/take_main_red",
            post(crate::sessions::take_main_red),
        )
        .route(
            "/sessions/call_test_flaky",
            post(crate::sessions::call_test_flaky),
        )
        .route(
            "/sessions/start_another",
            post(crate::sessions::start_another_session),
        )
        .route("/sessions/started", get(crate::sessions::list_started_sessions))
        .route("/sessions/job_map", get(crate::sessions::get_job_map))
        .route("/sessions/command_started", post(crate::sessions::command_started_sessions))
        .route(
            "/sessions/change_waiting",
            post(crate::sessions::change_waiting),
        )
        .route("/sessions/change_places", post(crate::sessions::change_places))
        .route(
            "/sessions/fork_this",
            post(crate::sessions::fork_this_session),
        )
        .route(
            "/sessions/start",
            post(crate::hosted_sessions::start_session),
        )
        .route(
            "/sessions/dispatch",
            post(crate::hosted_sessions::dispatch_job).layer(
                axum::extract::DefaultBodyLimit::max(
                    crate::hosted_sessions::MOST_A_MESSAGE_MAY_BE,
                ),
            ),
        )
        .route(
            "/sessions/parked",
            get(crate::hosted_sessions::list_parked_ideas),
        )
        .route(
            "/sessions/parked/remove",
            post(crate::hosted_sessions::remove_parked_idea),
        )
        .route(
            "/sessions/hand_to_session",
            post(crate::hosted_sessions::hand_to_session),
        )
        .route(
            "/sessions/read_wait",
            post(crate::hosted_sessions::read_session_wait),
        )
        .route(
            "/sessions/start_waiting",
            post(crate::hosted_sessions::start_waiting_now),
        )
        .route(
            "/sessions/message",
            post(crate::hosted_sessions::send_session_message).layer(
                axum::extract::DefaultBodyLimit::max(
                    crate::hosted_sessions::MOST_A_MESSAGE_MAY_BE,
                ),
            ),
        )
        .route(
            "/sessions/message/edit",
            post(crate::hosted_sessions::edit_session_message),
        )
        .route(
            "/sessions/note",
            post(crate::hosted_sessions::send_session_note).layer(
                axum::extract::DefaultBodyLimit::max(
                    crate::hosted_sessions::MOST_A_MESSAGE_MAY_BE,
                ),
            ),
        )
        .route(
            "/sessions/notes_to_features",
            post(crate::hosted_sessions::send_notes_to_features).layer(
                axum::extract::DefaultBodyLimit::max(
                    crate::hosted_sessions::MOST_A_MESSAGE_MAY_BE,
                ),
            ),
        )
        .route(
            "/sessions/notes",
            post(crate::hosted_sessions::send_session_notes).layer(
                axum::extract::DefaultBodyLimit::max(
                    crate::hosted_sessions::MOST_A_MESSAGE_MAY_BE,
                ),
            ),
        )
        .route(
            "/sessions/ask/answer",
            post(crate::hosted_sessions::answer_session_ask),
        )
        .route(
            "/sessions/tune",
            post(crate::hosted_sessions::tune_session),
        )
        .route(
            "/sessions/command",
            post(crate::hosted_sessions::run_session_command),
        )
        .route(
            "/sessions/close",
            post(crate::hosted_sessions::close_session),
        )
        .route(
            "/sessions/move",
            post(crate::hosted_sessions::move_session),
        )
        .route(
            "/sessions/stop",
            post(crate::hosted_sessions::stop_session),
        )
        .route(
            "/sessions/send_now",
            post(crate::hosted_sessions::send_now),
        )
        .route(
            "/sessions/handoff/retry",
            post(crate::hosted_sessions::retry_handoff),
        )
        .route(
            "/sessions/view",
            post(crate::hosted_sessions::view_session),
        )
        .route("/calls", get(crate::hosted_sessions::get_calls))
        .route("/calls/open", post(crate::hosted_sessions::open_call))
        .route(
            "/sessions/pause",
            post(crate::hosted_sessions::pause_session),
        )
        .route(
            "/sessions/snooze",
            post(crate::hosted_sessions::snooze_session),
        )
        .route(
            "/sessions/wait_on",
            post(crate::hosted_sessions::wait_on_job),
        )
        .route(
            "/sessions/clear_wait",
            post(crate::hosted_sessions::clear_wait),
        )
        .route(
            "/sessions/prioritise",
            post(crate::hosted_sessions::prioritise_session),
        )
        .route(
            "/sessions/auto_land",
            post(crate::hosted_sessions::set_session_auto_land),
        )
        .route(
            "/sessions/project",
            post(crate::hosted_sessions::set_session_project),
        )
        .route(
            "/sessions/mcp",
            get(crate::hosted_sessions::get_session_mcp),
        )
        .route(
            "/sessions/quick",
            get(crate::hosted_sessions::get_session_quick),
        )
        .route(
            "/sessions/artifacts",
            get(crate::hosted_sessions::get_job_artifacts),
        )
        .route(
            "/sessions/artifact",
            get(crate::artifact_reads::get_artifact),
        )
        .route(
            "/sessions/project_artifacts",
            get(crate::artifact_reads::get_project_artifacts),
        )
        .route(
            "/projects/artifacts/content/*asset",
            get(crate::artifact_reads::get_project_asset),
        )
        .route(
            "/projects/artifacts/search",
            get(crate::artifact_reads::search_project_artifacts),
        )
        .route(
            "/projects/artifacts/share_file_set",
            post(crate::artifact_reads::share_project_file_set),
        )
        .route(
            "/projects/artifacts/organise",
            post(crate::artifact_reads::organise_project_artifact),
        )
        .route(
            "/projects/artifacts/tree",
            get(crate::artifact_reads::get_project_artifact_tree),
        )
        .route(
            "/projects/artifacts/tree/place",
            post(crate::artifact_reads::place_project_artifact),
        )
        .route(
            "/projects/artifacts/tree/move",
            post(crate::artifact_reads::move_project_artifact),
        )
        .route(
            "/projects/artifacts/tree/remove",
            post(crate::artifact_reads::remove_project_artifact_placement),
        )
        .route(
            "/sessions/artifacts/archive",
            post(crate::hosted_sessions::archive_artifact),
        )
        .route(
            "/sessions/artifacts/restore",
            post(crate::hosted_sessions::restore_artifact),
        )
        .route(
            "/sessions/artifacts/edit",
            post(crate::hosted_sessions::save_artifact_edit),
        )
        .route(
            "/sessions/artifacts/press",
            post(crate::hosted_sessions::press_page_action),
        )
        .route(
            "/sessions/artifacts/vote",
            post(crate::hosted_sessions::cast_page_vote),
        )
        .route(
            "/sessions/artifacts/part",
            post(crate::hosted_sessions::add_part),
        )
        .route(
            "/sessions/artifacts/prototype",
            post(crate::hosted_sessions::show_prototype).get(crate::hosted_sessions::get_prototype_pictures),
        )
        .route(
            "/sessions/artifacts/prototype/picture",
            get(crate::hosted_sessions::get_prototype_picture),
        )
        .route(
            "/sessions/artifacts/part/answer",
            post(crate::hosted_sessions::answer_part),
        )
        .route(
            "/sessions/artifacts/page/source",
            get(crate::hosted_sessions::get_artifact_page_source),
        )
        .route(
            "/sessions/artifacts/seen",
            post(crate::hosted_sessions::mark_artifact_seen),
        )
        .route(
            "/sessions/artifacts/page",
            get(crate::hosted_sessions::get_artifact_page),
        )
        .route(
            "/sessions/mcp/act",
            post(crate::hosted_sessions::act_on_session_mcp),
        )
        .route(
            "/sessions/tools/mend",
            post(crate::hosted_sessions::mend_session_tools),
        )
        .route(
            "/sessions/start_again",
            post(crate::hosted_sessions::start_again),
        )
        .route(
            "/sessions/resume",
            post(crate::hosted_sessions::resume_session),
        )
        .route(
            "/sessions/workflow",
            post(crate::hosted_sessions::set_session_workflow),
        )
        .route(
            "/sessions/step-skip",
            post(crate::hosted_sessions::skip_session_step),
        )
        .route(
            "/sessions/step-jump",
            post(crate::hosted_sessions::jump_session_step),
        )
        .route(
            "/workflows/affected",
            get(crate::hosted_sessions::get_affected_jobs),
        )
        .route(
            "/workflows/migrate",
            post(crate::hosted_sessions::migrate_jobs),
        )
        .route(
            "/sessions/workflow/steps",
            post(crate::hosted_sessions::change_session_steps),
        )
        .route(
            "/sessions/copy",
            get(crate::hosted_sessions::get_job_copy).post(crate::hosted_sessions::change_job_copy),
        )
        .route("/sessions/for_you", get(crate::hosted_sessions::get_for_you))
        .route("/sessions/for_you/withdraw", post(crate::hosted_sessions::withdraw_for_you))
        .route("/sessions/for_you/order", post(crate::hosted_sessions::order_for_you))
        .route("/sessions/waiting/order", post(crate::hosted_sessions::order_waiting))
        .route("/sessions/waiting/later", post(crate::hosted_sessions::later_waiting))
        .route("/sessions/talk", post(crate::hosted_sessions::join_talk))
        .route("/sessions/for_you/line", post(crate::hosted_sessions::line_for_you))
        .route("/sessions/for_you/add", post(crate::hosted_sessions::add_for_you))
        .route(
            "/sessions/copy/keep",
            post(crate::hosted_sessions::keep_job_workflow),
        )
        .route(
            "/sessions/copy/keep_piece",
            post(crate::hosted_sessions::keep_job_piece),
        )
        .route(
            "/sessions/begin",
            post(crate::hosted_sessions::begin_session),
        )
        .route(
            "/sessions/release_holds",
            post(crate::hosted_sessions::release_session_holds),
        )
        .route(
            "/sessions/one",
            get(crate::hosted_sessions::get_session),
        )
        .route(
            "/sessions/thread",
            get(crate::hosted_sessions::get_job_thread),
        )
        .route(
            "/sessions/subagent",
            get(crate::hosted_sessions::get_session_subagent),
        )
        .route(
            "/sessions/repository_file",
            get(crate::hosted_sessions::get_repository_file),
        )
        .route(
            "/sessions/branch_patch",
            get(crate::hosted_sessions::get_session_branch_patch),
        )
        .route(
            "/sessions/file",
            get(crate::hosted_sessions::get_session_file),
        )
        .route(
            "/sessions/gate",
            post(crate::hosted_sessions::gate_session_call),
        )
        .route(
            "/sessions/ask/terminal",
            post(crate::hosted_sessions::ask_from_terminal),
        )
        .route(
            "/sessions/message_reach",
            post(crate::hosted_sessions::message_reach),
        )
        .route(
            "/sessions/quiet_jobs",
            get(crate::hosted_sessions::quiet_jobs),
        )
        .route(
            "/sessions/held",
            post(crate::hosted_sessions::take_held_messages),
        )
        .route(
            "/sessions/report",
            post(crate::sessions::report_session),
        )
        .route("/manifests", get(list_manifests))
        .route("/repositories", get(list_repositories))
        .route("/repositories/of_request", get(read_request_repository))
        .route("/repositories/add", post(add_repository))
        .route("/repositories/clone", post(clone_repository))
        .route("/repositories/link", post(link_repository))
        .route("/repositories/forge", get(list_forge_repositories))
        .route("/import/folders", get(crate::importing::list_import_folders))
        .route("/import/runs", get(crate::importing::get_import_runs))
        .route("/import/install_mod", post(crate::importing::install_agent_mod))
        .route("/repositories/runs", get(crate::run_memory::get_run_memory))
        .route(
            "/repositories/runs/place",
            get(crate::run_memory::get_run_memory_place).post(crate::run_memory::set_run_memory_place),
        )
        .route("/notices/mute", post(crate::notice_mutes::set_notice_mute))
        .route("/repositories/runs/drop", post(crate::run_memory::drop_run_fact))
        .route(
            "/repositories/flight_controls",
            get(crate::kit::get_repository_flight_controls).post(crate::kit::save_repository_flight_controls),
        )
        .route("/repositories/flight_controls/approve", post(crate::kit::approve_repository_tile))
        .route("/repositories/kit_manifest", post(crate::kit::save_kit_manifest))
        .route("/share/package", post(crate::sharing::share_package))
        .route("/share/read", post(crate::sharing::read_package))
        .route("/share/add", post(crate::sharing::add_package))
        .route("/share/unbound", get(crate::sharing::list_unbound_pieces))
        .route("/share/bind", post(crate::sharing::bind_unbound_piece))
        .route("/repositories/commit", post(crate::kit::commit_to_repository))
        .route("/repositories/create", post(create_project))
        .route("/merge_lines", get(get_merge_lines))
        .route("/merge_lines/view", get(get_merge_line_view))
        .route("/merge_lines/checkout_diff", get(checkout_diff))
        .route("/timeline", get(get_fleet_timeline))
        .route("/slot_history", get(get_slot_history))
        .route("/merge_lines/checks/observe", get(observe_land_check))
        .route("/merge_lines/catch_up", post(catch_up_checkout))
        .route("/merge_lines/checkout_to_pull_request", post(checkout_to_pull_request))
        .route("/models", get(list_models))
        .route("/fleet/build", get(get_fleet_build))
        .route("/fleet/build/change", post(change_fleet_build))
        .route("/macs/update", post(update_mac))
        .route("/fleet/build/revert", post(revert_fleet_build))
        .route("/fleet/build/pick", post(pick_fleet_build_job))
        .route("/fleet/build/swap", post(swap_fleet_build))
        .route("/fleet/build/keep", post(keep_fleet_build))
        .route("/fleet/build/offers", get(get_preview_offers))
        .route("/fleet/build/offers/skip", post(skip_preview_refresh))
        .route("/fleet/build/notes", get(get_build_notes))
        .route("/fleet/build/notes/looked_at", post(mark_build_note_looked_at))
        .route("/fleet/build/notes/feedback", post(send_build_note_feedback))
        .route("/sessions/ready_to_try/answer", post(answer_ready_to_try))
        .route("/sessions/ready_to_try/try", post(try_ready_to_try))
        .route("/fleet/build/train/switch_off", post(switch_off_car))
        .route("/limits", get(get_limits))
        .route("/limits/save", post(save_limits))
        .route("/limits/change", post(change_limit))
        .route("/disk/cleanup", post(clean_disk))
        .route("/vitals", get(get_vitals))
        .route("/preferences", get(get_preferences))
        .route("/preferences/save", post(save_preferences))
        .route("/home/layout", get(get_home_layout).post(save_home_layout))
        .route("/settings", get(crate::settling::get_settings))
        .route("/settings/save", post(crate::settling::save_settings))
        .route("/phone", get(crate::settling::get_phone).post(crate::settling::set_phone))
        .route("/phone/setup", get(crate::settling::get_mac_setup).post(crate::settling::set_up_mac))
        .route("/harness/setup", get(crate::settling::get_harness_setup))
        .route("/harness/install", post(crate::settling::install_harness))
        .route("/harness/sign_in", post(crate::settling::sign_in_harness))
        .route("/accounts", get(crate::accounting::get_accounts))
        .route("/accounts/start_sign_in", post(crate::accounting::start_sign_in))
        .route("/accounts/sign_in_app", post(crate::accounting::register_sign_in_app))
        .route("/accounts/sign_in_app/form", get(crate::accounting::get_sign_in_app_form))
        .route("/accounts/sign_in_app/registered", get(crate::accounting::sign_in_app_registered))
        .route("/accounts/sign_out", post(crate::accounting::sign_out))
        .route("/accounts/set_repository_profile", post(crate::accounting::set_repository_profile))
        .merge(crate::homing::mounted())
        .route("/projects", get(crate::projects::list_projects).post(crate::projects::add_project))
        .route("/projects/holding", get(crate::projects::list_holding_projects))
        .route("/projects/values", get(crate::projects::get_values))
        .route("/features", get(crate::features::list_features))
        .route("/features/match", get(crate::features::get_features_by_meaning))
        .route("/features/page", get(crate::features::get_feature_page))
        .route("/features/overview", get(crate::features::get_project_overview))
        .route("/features/since", get(crate::features::get_since_you_looked))
        .route("/features/brief", get(crate::features::get_feature_brief))
        .route("/features/glossary", get(crate::features::get_glossary))
        .route("/features/of_path", get(crate::features::get_features_of_path))
        .route("/features/write_sections", post(crate::features::write_feature_sections))
        .route("/features/pictures/add", post(crate::features::add_feature_picture))
        .route("/features/pictures/remove", post(crate::features::remove_feature_picture))
        .route("/features/picture", get(crate::features::get_feature_picture))
        .route("/features/test_cases", get(crate::features::list_test_cases))
        .route("/features/test_case", get(crate::features::get_test_case))
        .route("/features/test_cases/draft", post(crate::features::draft_test_cases))
        .route("/features/test_cases/import", post(crate::features::import_test_cases))
        .route("/features/test_cases/write", post(crate::features::write_test_case))
        .route("/features/test_cases/confirm", post(crate::features::confirm_test_case))
        .route("/features/uat_rounds", get(crate::uat_rounds::list_uat_rounds))
        .route("/features/uat_round", get(crate::uat_rounds::get_uat_round))
        .route("/features/uat_rounds/start", post(crate::uat_rounds::start_uat_round))
        .route("/features/uat_rounds/trim", post(crate::uat_rounds::trim_round_case))
        .route("/features/uat_rounds/session", post(crate::uat_rounds::start_uat_session))
        .route("/features/uat_rounds/result", post(crate::uat_rounds::record_case_result))
        .route("/features/uat_rounds/waive", post(crate::uat_rounds::waive_round_case))
        .route("/features/uat_rounds/sign_off", post(crate::uat_rounds::sign_off_uat_round))
        .route("/features/uat_rounds/set_up", post(crate::uat_rounds::set_up_uat_round))
        .route("/features/uat_rounds/command", post(crate::uat_rounds::run_allowed_command))
        .route("/features/uat_rounds/change", post(crate::uat_rounds::record_environment_change))
        .route("/features/upsert", post(crate::features::upsert_features))
        .route("/features/retire", post(crate::features::answer_retire))
        .route("/features/docs/check", post(crate::features::check_docs))
        .route("/features/docs/dismiss", post(crate::features::dismiss_doc_flag))
        .route("/features/docs/job", post(crate::features::start_doc_job))
        .route("/features/start", get(crate::features::get_library_start))
        .route("/features/start/draft", post(crate::features::draft_module_features))
        .route("/sub_projects", get(crate::features::list_sub_projects).post(crate::features::start_sub_project))
        .route("/sub_projects/ungroup", post(crate::features::ungroup_sub_project))
        .route("/sub_projects/:id/release", post(crate::features::set_sub_project_release))
        .route("/sub_projects/orchestrator", post(crate::features::turn_into_orchestrator))
        .route("/features/seed", post(crate::features::seed_features))
        .route("/features/librarian", post(crate::features::run_librarian))
        .route("/features/librarian/stop", post(crate::features::stop_librarian))
        .route("/features/librarian/ask", post(crate::features::ask_librarian))
        .route("/features/librarian/undo", post(crate::features::undo_librarian_ask))
        .route("/features/librarian/refile", post(crate::features::refile_librarian_ask))
        .route("/features/librarian/rank", post(crate::features::rank_with_librarian))
        .route("/features/librarian/rank/forget", post(crate::features::forget_librarian_ranking))
        .route("/features/change", post(crate::features::change_feature))
        .route("/features/areas/change", post(crate::features::change_area))
        .route("/features/reject", post(crate::features::reject_in_catalog))
        .route("/features/rules", get(crate::features::list_catalog_rules))
        .route("/features/rules/drop", post(crate::features::drop_catalog_rule))
        .route("/features/hand_over", post(crate::features::hand_over_features))
        .route("/features/commit_check", post(crate::features::check_commit_feature))
        .route("/features/who", get(crate::features::get_whos_on_what))
        .route("/usage/first_edit_searches", get(crate::features::get_first_edit_searches))
        .route("/kit/values", post(crate::projects::save_kit_values))
        .route("/projects/project/:project/issues", get(crate::projects::list_project_issues))
        .route("/projects/project/:project/edit", post(crate::projects::edit_project))
        .route("/projects/project/:project/workflow", post(crate::projects::set_project_workflow))
        .route(
            "/projects/project/:project/board",
            get(crate::projects::get_project_board).post(crate::projects::save_project_board),
        )
        .route(
            "/projects/project/:project/first_mate",
            get(crate::projects::get_first_mate).post(crate::projects::save_first_mate),
        )
        .route(
            "/projects/project/:project/first_mate/brings_examples",
            get(crate::projects::list_brings_examples).post(crate::projects::write_brings_example),
        )
        .route(
            "/projects/project/:project/first_mate/errands",
            get(crate::projects::list_errands).post(crate::projects::set_errand),
        )
        .route("/projects/project/:project/first_mate/errands/:errand/end", post(crate::projects::end_errand))
        .route("/projects/project/:project/first_mate/items/read", post(crate::projects::read_item))
        .route(
            "/projects/project/:project/holds",
            get(crate::projects::list_holds).post(crate::projects::set_hold),
        )
        .route("/projects/project/:project/holds/:hold/lift", post(crate::projects::lift_hold))
        .route("/projects/project/:project/first_mate/acts", get(crate::projects::list_first_mate_acts))
        .route("/projects/project/:project/first_mate/acts/:act/undo", post(crate::projects::undo_first_mate_act))
        .route("/first_mate/notes", get(crate::projects::list_notes))
        .route("/first_mate/notes/:note/settle", post(crate::projects::settle_note))
        .route("/projects/project/:project/first_mate/leads", post(crate::projects::start_lead))
        .route("/projects/project/:project/first_mate/starts", get(crate::projects::list_held_starts))
        .route("/projects/project/:project/first_mate/starts/:start/settle", post(crate::projects::settle_start))
        .route(
            "/projects/project/:project/first_mate/reminders",
            get(crate::projects::list_reminders).post(crate::projects::set_reminder),
        )
        .route("/projects/project/:project/first_mate/reminders/:reminder/drop", post(crate::projects::drop_reminder))
        .route(
            "/projects/project/:project/metrics",
            get(crate::projects::read_metrics).post(crate::projects::save_metric),
        )
        .route("/projects/project/:project/metrics/try", post(crate::projects::try_metric))
        .route("/projects/project/:project/metrics/token", post(crate::projects::save_metric_token))
        .route("/projects/project/:project/metrics/:id/remove", post(crate::projects::remove_metric))
        .route("/projects/project/:project/ranked_issues", get(crate::projects::list_ranked_issues))
        .route("/projects/project/:project/system", get(crate::system_map::get_system_map))
        .route("/projects/project/:project/system/part", get(crate::system_map::get_system_part))
        .route("/projects/project/:project/system/folder", get(crate::system_map::list_system_folder))
        .route("/projects/project/:project/system/librarian", post(crate::system_map::map_system_with_librarian))
        .route("/projects/project/:project/system/answer", post(crate::system_map::answer_system_addition))
        .route(
            "/projects/project/:project/store",
            get(crate::projects::get_project_store).post(crate::projects::set_project_store),
        )
        .route("/projects/project/:project/store/deploy", post(crate::projects::deploy_project_store))
        .route("/projects/project/:project/claims", get(crate::projects::get_project_claims))
        .route("/projects/merge", post(crate::projects::merge_projects))
        .route("/projects/project/:project/delete", post(crate::projects::delete_project))
        .route("/projects/tasks", post(crate::projects::add_project_task))
        .route("/projects/issues", post(crate::projects::link_project_issue))
        .route("/projects/rows/:row/subtasks", post(crate::projects::add_project_subtask))
        .route("/projects/rows/:row/issues", post(crate::projects::link_task_issue))
        .route("/projects/rows/:row/issues/unlink", post(crate::projects::unlink_task_issue))
        .route("/projects/rows/:row/job", post(crate::projects::link_task_job))
        .route("/projects/rows/:row/job/unlink", post(crate::projects::unlink_task_job))
        .route("/projects/rows/:row/pulls", post(crate::projects::link_task_pull))
        .route("/projects/rows/:row/pulls/unlink", post(crate::projects::unlink_task_pull))
        .route("/projects/rows/:row/edit", post(crate::projects::edit_project_task))
        .route("/projects/rows/:row/remove", post(crate::projects::remove_project_row))
        .route("/projects/rows/:row/move", post(crate::projects::move_project_row))
        .route("/projects/rows/:row/repository", post(crate::projects::move_project_task_repository))
        .route("/projects/rows/:row/tick", post(crate::projects::tick_project_task))
        .route("/projects/rows/:row/stage", post(crate::projects::move_idea))
        .route("/projects/ideas", post(crate::projects::add_idea))
        .route("/projects/rows/:row/stage/propose", post(crate::projects::propose_idea_stage))
        .route("/projects/rows/:row/stage/confirm", post(crate::projects::confirm_idea_proposal))
        .route("/projects/rows/:row/moves", get(crate::projects::get_idea_moves))
        .route("/projects/rows/:row/moves/undo", post(crate::projects::undo_idea_move))
        .route("/projects/rows/:row/links", post(crate::projects::link_idea))
        .route("/projects/rows/:row/links/remove", post(crate::projects::unlink_idea))
        .route("/projects/notes", post(crate::projects::add_project_note))
        .route("/projects/:project/pages/:page", get(crate::projects::get_project_page).post(crate::projects::write_project_page))
        .route("/projects/:project/pages/:page/remove", post(crate::projects::remove_project_page))
        .route("/health", get(get_health))
        .route("/debug_report", get(crate::fleetwide::get_debug_report))
        .route("/manifests/:manifest_id", get(get_manifest))
        .route("/events/since", get(get_events_since))
        .route("/manifest/reading", get(get_manifest_reading))
        .route("/manifest/drift", get(get_manifest_drift))
        .route(
            "/repository/scan",
            get(crate::queries::get_repository_scan),
        )
        .route(
            "/repository/proposals",
            get(crate::manifest_proposals::get_manifest_proposals),
        )
        .route(
            "/repository/edit_proposal",
            post(crate::manifest_proposals::edit_manifest_proposal),
        )
        .route(
            "/repository/write_proposal",
            post(crate::manifest_proposals::write_manifest_proposal),
        )
        .route("/manifest/file", get(get_manifest_file))
        .route("/manifest/save_file", post(save_manifest_file))
        .route("/manifest/edit", post(edit_manifest))
        .route("/manifest/files", get(search_files))
        .route("/test_map/reaching", get(crate::test_map::get_tests_reaching))
        .route(
            "/manifest/allowed_commands",
            get(get_repository_allowed_commands),
        )
        .route(
            "/manifest/allowed_commands/remove",
            post(remove_repository_allowed_command),
        )
        .route("/requests/send", post(crate::requests::send_request))
        .route("/requests/send_many", post(crate::requests::send_requests))
        .route("/requests", get(crate::requests::get_requests))
        .route("/requests/runs", get(crate::requests::list_request_runs))
        .route("/requests/runs/one", get(crate::requests::get_request_run))
        .route("/requests/collections", post(crate::requests::save_request_collection))
        .route(
            "/requests/collections/request",
            post(crate::requests::save_request_to_collection),
        )
        .route("/requests/environments", post(crate::requests::save_request_environment))
        .route(
            "/requests/environments/delete",
            post(crate::requests::delete_request_environment),
        )
        .route("/watches", get(crate::watches::list_watches))
        .route("/watches/start", post(crate::watches::start_watch))
        .route("/watches/weigh", post(crate::watches::weigh_watch))
        .route("/watches/stop", post(crate::watches::stop_watch))
        .route("/watches/dismiss_wait", post(crate::watches::dismiss_wait))
        .route("/watches/delete", post(crate::watches::delete_watch))
        .route("/watches/log", get(crate::watches::read_watch_log))
        .route("/watches/try", post(crate::watches::try_watch))
        .route("/watches/recipes", get(crate::watches::list_watch_recipes))
        .route("/watches/recipes/save", post(crate::watches::save_watch_recipe))
        .route("/lifecycles", get(crate::lifecycles::list_lifecycles))
        .route("/lifecycles/rules", get(crate::lifecycles::list_lifecycle_rules))
        .route("/lifecycles/lanes", get(crate::lifecycles::get_lifecycle_lanes))
        .route("/autonomy", get(crate::lifecycles::list_autonomy_defaults))
        .route("/lifecycles/keep_drafts", get(crate::lifecycles::list_keep_drafts))
        .route("/lifecycles/pieces/save", post(crate::lifecycles::save_lifecycle_piece))
        .route("/lifecycles/pieces/delete", post(crate::lifecycles::delete_lifecycle_piece))
        .route(
            "/lifecycles/pieces/draft",
            get(crate::lifecycles::get_piece_draft)
                .put(crate::lifecycles::put_piece_draft)
                .delete(crate::lifecycles::discard_piece_draft),
        )
        .route("/lifecycles/pieces/draft/publish", post(crate::lifecycles::publish_piece_draft))
        .route("/lifecycles/ticket/teach", post(crate::lifecycles::teach_ticket_word))
        .route("/sessions/lifecycles", get(crate::lifecycles::get_job_lifecycles))
        .route("/app_runs", get(crate::app_runs::list_app_runs))
        .route("/app_runs/draft", get(crate::app_runs::get_app_run_draft))
        .route("/app_runs/start", post(crate::app_runs::start_app_run))
        .route("/app_runs/stop", post(crate::app_runs::stop_app_run))
        .route("/app_runs/restart", post(crate::app_runs::restart_app_run))
        .route("/app_runs/save", post(crate::app_runs::save_app_run))
        .route("/app_runs/pin", post(crate::app_runs::pin_app_run_port))
        .route("/app_runs/unpin", post(crate::app_runs::unpin_app_run_port))
        .route("/kit/inventory", get(crate::kit::get_kit_inventory))
        .route(
            "/kit/flight_controls",
            get(crate::kit::get_flight_controls).post(crate::kit::save_flight_controls),
        )
        .route("/kit/servers", get(crate::kit::get_kit_servers))
        .route("/kit/servers/add", post(crate::kit::add_kit_server))
        .route(
            "/kit/servers/forget",
            post(crate::kit::forget_kit_server),
        )
        .route(
            "/kit/servers/reach",
            post(crate::kit::set_kit_server_reach),
        )
        .route(
            "/kit/servers/manifest_reach",
            post(crate::kit::set_manifest_server_reach),
        )
        .route(
            "/kit/allowed_commands/remove",
            post(crate::kit::remove_kit_allowed_command),
        )
        .route("/kit/pieces/look", post(crate::kit::look_at_kit_source))
        .route("/kit/pieces/install", post(crate::kit::install_kit_piece))
        .route("/kit/pieces/remove", post(crate::kit::remove_kit_piece))
        .route("/kit/pieces/restore", post(crate::kit::restore_kit_piece))
        .route("/kit/pieces/open", post(crate::kit_files::open_kit_piece))
        .route("/kit/file", get(crate::kit_files::get_kit_file))
        .route("/kit/file/save", post(crate::kit_files::save_kit_file))
        .route("/files/read", get(crate::file_copies::read_file))
        .route(
            "/files/save",
            post(crate::file_copies::save_file)
                .layer(axum::extract::DefaultBodyLimit::max(crate::file_copies::MOST_A_SAVE_MAY_BE)),
        )
        .route("/files/start_job", post(crate::file_copies::start_job_with_edit))
        .route(
            "/sessions/:session_id/retro",
            get(crate::retros::get_session_retro).post(crate::retros::write_session_retro),
        )
        .route("/sessions/:session_id/retro/worked_with", get(crate::retros::get_retro_worked_with))
        .route("/sessions/:session_id/retro/worked_with/hand", post(crate::retros::hand_retro_worked_with))
        .route("/logbook", get(crate::logbook::get_logbook))
        .route("/logbook/entries", post(crate::logbook::teach_logbook_entry))
        .route("/logbook/entries/:entry_id/edit", post(crate::logbook::edit_logbook_entry))
        .route("/logbook/entries/:entry_id/lock", post(crate::logbook::lock_logbook_entry))
        .route("/logbook/entries/:entry_id/forget", post(crate::logbook::forget_logbook_entry))
        .route("/logbook/tidy", post(crate::logbook::tidy_logbook))
        .route("/logbook/organize", post(crate::logbook::organize_logbook))
        .route("/logbook/organize/apply", post(crate::logbook::apply_organize_logbook))
        .route("/logbook/organize/dismiss", post(crate::logbook::dismiss_organize_logbook))
        .route("/teachings", post(crate::teaching::save_teaching))
        .route("/teachings/read", post(crate::teaching::read_teaching))
        .route("/teachings/words", get(crate::teaching::list_word_rules))
        .route("/standing_rules", get(crate::standing_rules::list_standing_rules).post(crate::standing_rules::add_standing_rule))
        .route("/standing_rules/retire", post(crate::standing_rules::retire_standing_rule))
        .route("/lessons", get(crate::retros::list_lessons))
        .route("/lessons/review", post(crate::retros::review_lessons))
        .route("/lessons/session", post(crate::retros::start_lessons_session))
        .route(
            "/lessons/:lesson_id/ask",
            post(crate::retros::ask_lesson),
        )
        .route(
            "/lessons/:lesson_id/session",
            post(crate::retros::start_lesson_session),
        )
        .route(
            "/lessons/:lesson_id/disagree",
            post(crate::retros::disagree_lesson),
        )
        .route("/lessons/:lesson_id/file", post(crate::retros::file_lesson))
        .route("/lessons/:lesson_id/keep", post(crate::retros::keep_lesson))
        .route("/manifest/run_sheet", get(get_checkout_run_sheet))
        .route("/manifest/runs", get(list_checkout_runs))
        .route(
            "/manifest/runs/:run_id/output",
            get(get_checkout_run_output),
        )
        .route(
            "/manifest/runs/:run_id/diff",
            get(get_checkout_run_diff),
        )
        .route(
            "/manifest/runs/:run_id/observe",
            get(observe_checkout_run),
        )
        .route("/manifest/start_run", post(start_checkout_run))
        .route("/manifest/stop_run", post(stop_checkout_run))
        .route("/manifest/undo_run", post(undo_checkout_run))
        .route("/manifest/start_verify", post(start_checkout_verify))
        .route("/servers", get(list_servers))
        .route("/servers/start", post(start_server))
        .route("/servers/stop", post(stop_server))
        .route("/servers/:server_id/observe", get(observe_server))
        .route("/worktrees", get(list_worktrees))
        .route("/worktrees/slots", post(change_slot_pool))
        .route("/worktrees/slots/rescue", post(rescue_slot))
        .route("/operator/tell_session", post(tell_session))
        .route("/calls/permission", post(ask_the_person))
        .route("/studios", get(list_studios))
        .route("/studios/create", post(create_studio))
        .route("/studios/:studio_id", get(get_studio))
        .route(
            "/studios/:studio_id/frames/:node_id",
            get(get_studio_frame),
        )
        .route("/studios/:studio_id/rename", post(rename_studio))
        .route("/studios/:studio_id/delete", post(delete_studio))
        .route("/studios/:studio_id/add_node", post(add_studio_node))
        .route(
            "/studios/:studio_id/capture_note",
            post(capture_studio_note),
        )
        .route("/studios/:studio_id/move_node", post(move_studio_node))
        .route(
            "/studios/:studio_id/remove_nodes",
            post(remove_studio_nodes),
        )
        .route(
            "/studios/:studio_id/propose_edge",
            post(propose_studio_edge),
        )
        .route(
            "/studios/:studio_id/decide_edge",
            post(decide_studio_edge),
        )
        .route(
            "/studios/:studio_id/group_nodes",
            post(group_studio_nodes),
        )
        .route("/studios/:studio_id/defer", post(defer_on_studio))
        .route(
            "/studios/:studio_id/write_up",
            post(write_up_studio_node),
        )
        .route(
            "/studios/:studio_id/edit_draft",
            post(edit_studio_draft),
        )
        .route("/studios/:studio_id/edit_link", post(edit_studio_link))
        .route(
            "/studios/:studio_id/edit_sketch",
            post(edit_studio_sketch),
        )
        .route(
            "/studios/:studio_id/settle",
            post(settle_contradiction),
        )
        .route("/studios/:studio_id/ask_scout", post(ask_scout))
        .route("/studios/:studio_id/start_scout", post(start_scout))
        .route("/studios/:studio_id/stop_scout", post(stop_scout))
        .route("/studios/:studio_id/read_in", post(read_in_link))
        .route("/studios/:studio_id/start_run", post(start_studio_run))
        .route(
            "/studios/:studio_id/start_server",
            post(start_studio_server),
        )
        .route("/events", get(events))
        .with_state(served)
        // Over every route on both copies of the surface, so a call the door
        // makes is named as the door's and not as a request that named nobody.
        .layer(axum::middleware::from_fn(crate::acting::named_the_door))
}
