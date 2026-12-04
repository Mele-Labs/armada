//! What a person authors: the rows of [`SERVED`](super::SERVED) under
//! `/workflows` and `/mods`. The list, one definition, and the acts
//! in the last segment, beside `/manifest/save_file`'s. `docs/concepts/mods.md`.

use super::Route;

pub(super) const ROUTES: &[Route] = &[
    Route {
        operation: "list_workflows",
        method: "GET",
        path: "/workflows",
    },
    Route {
        operation: "get_workflow",
        method: "GET",
        path: "/workflows/definition",
    },
    Route {
        operation: "list_left_out_workflows",
        method: "GET",
        path: "/workflows/left_out",
    },
    Route {
        operation: "get_workflow_steps",
        method: "GET",
        path: "/workflows/steps",
    },
    Route {
        operation: "get_workflow_lanes",
        method: "GET",
        path: "/workflows/lanes",
    },
    Route {
        operation: "get_lifecycle_lanes",
        method: "GET",
        path: "/lifecycles/lanes",
    },
    // The act in the last segment, beside `/manifest/save_file`'s. Under
    // `/workflows` with the reads, since what it writes is what they list.
    Route {
        operation: "save_workflow",
        method: "POST",
        path: "/workflows/save",
    },
    // A draft is one thing at one path: read with GET, kept with PUT, thrown away with DELETE, and
    // written, as the act in the last segment, by Publish.
    Route {
        operation: "get_workflow_draft",
        method: "GET",
        path: "/workflows/draft",
    },
    Route {
        operation: "put_workflow_draft",
        method: "PUT",
        path: "/workflows/draft",
    },
    Route {
        operation: "discard_workflow_draft",
        method: "DELETE",
        path: "/workflows/draft",
    },
    Route {
        operation: "publish_workflow_draft",
        method: "POST",
        path: "/workflows/draft/publish",
    },
    // What a publish keeps: read as a list, and gone back to by an act that puts one in the draft.
    Route {
        operation: "get_workflow_versions",
        method: "GET",
        path: "/workflows/versions",
    },
    Route {
        operation: "revert_workflow",
        method: "POST",
        path: "/workflows/revert",
    },
    Route {
        operation: "delete_workflow_copy",
        method: "POST",
        path: "/workflows/delete",
    },
    Route {
        operation: "reset_workflow_copy",
        method: "POST",
        path: "/workflows/reset",
    },
    Route {
        operation: "list_workflow_changes",
        method: "GET",
        path: "/workflows/changes",
    },
    Route {
        operation: "ask_workflow_change",
        method: "POST",
        path: "/workflows/changes/ask",
    },
    Route {
        operation: "propose_new_workflow",
        method: "POST",
        path: "/workflows/changes/propose_new",
    },
    Route {
        operation: "propose_workflow_change",
        method: "POST",
        path: "/workflows/changes/propose",
    },
    Route {
        operation: "approve_workflow_change",
        method: "POST",
        path: "/workflows/changes/approve",
    },
    Route {
        operation: "dismiss_workflow_change",
        method: "POST",
        path: "/workflows/changes/dismiss",
    },
    Route {
        operation: "send_back_workflow_change",
        method: "POST",
        path: "/workflows/changes/send_back",
    },
    Route {
        operation: "build_workflow_support",
        method: "POST",
        path: "/workflows/changes/build",
    },
    Route {
        operation: "propose_workflow_to_armada",
        method: "POST",
        path: "/workflows/propose",
    },
    // A mod is a folder on this machine, so none of these names a Job or a
    // repository but the promote, which names one in its body. The acts spell
    // themselves in the last segment, and the read that takes a name takes it as
    // `?name=`, as `/sessions/owner` takes its target.
    Route {
        operation: "list_mods",
        method: "GET",
        path: "/mods",
    },
    Route {
        operation: "scaffold_mod",
        method: "POST",
        path: "/mods/scaffold",
    },
    Route {
        operation: "set_mod_enabled",
        method: "POST",
        path: "/mods/enable",
    },
    Route {
        operation: "validate_mod",
        method: "GET",
        path: "/mods/validate",
    },
    Route {
        operation: "promote_mod",
        method: "POST",
        path: "/mods/promote",
    },
    Route {
        operation: "try_tracker_mod",
        method: "POST",
        path: "/mods/try",
    },
    Route {
        operation: "save_tracker_token",
        method: "POST",
        path: "/mods/tracker_tokens",
    },
    Route {
        operation: "list_tracker_tokens",
        method: "GET",
        path: "/mods/tracker_tokens",
    },
    Route {
        operation: "remove_tracker_token",
        method: "POST",
        path: "/mods/tracker_tokens/:tracker/remove",
    },
    // A Job on Armada's own repository, which the start finds by its name and no body names.
    Route {
        operation: "start_mod_session",
        method: "POST",
        path: "/mods/session",
    },
];
