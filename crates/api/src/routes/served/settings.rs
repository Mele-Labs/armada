//! The Machine's settings: the rows of [`SERVED`](super::SERVED) under
//! `/settings`, and the older `/limits` and `/preferences` that read and write
//! the same file. `/accounts` rides here too: the account is the Machine's, and
//! its setting `account.clientId` is a key of that file. Fleet's own, not a Job's, so none takes a path parameter; each
//! save spells its act in the last segment, as `/manifest/save_file` does.

use super::Route;

pub(super) const ROUTES: &[Route] = &[
    Route {
        operation: "get_settings",
        method: "GET",
        path: "/settings",
    },
    Route {
        operation: "save_settings",
        method: "POST",
        path: "/settings/save",
    },
    // The four numbers `/capacity` is measured against, beside it and for its
    // reason. Four keys of the same file, kept in their older shape.
    Route {
        operation: "get_limits",
        method: "GET",
        path: "/limits",
    },
    Route {
        operation: "save_limits",
        method: "POST",
        path: "/limits/save",
    },
    // The Vitals page: the machine's readings with the limits that hold it, and one limit changed by anyone,
    // logged with who. Beside `/limits`, as a change is one of the same file's keys.
    Route {
        operation: "get_vitals",
        method: "GET",
        path: "/vitals",
    },
    Route {
        operation: "change_limit",
        method: "POST",
        path: "/limits/change",
    },
    // The Vitals page's Cleanup: build output dropped now, whatever the free space.
    Route {
        operation: "clean_disk",
        method: "POST",
        path: "/disk/cleanup",
    },
    // A person's Bridge preferences, `/limits`' shape one section over.
    Route {
        operation: "get_preferences",
        method: "GET",
        path: "/preferences",
    },
    Route {
        operation: "save_preferences",
        method: "POST",
        path: "/preferences/save",
    },
    // The Cockpit home's layout: one per user, the project board's shape, kept as `bridge.homeLayout`.
    Route {
        operation: "get_home_layout",
        method: "GET",
        path: "/home/layout",
    },
    Route {
        operation: "save_home_layout",
        method: "POST",
        path: "/home/layout",
    },
    // Whether this Mac serves the phone app. `POST /phone` and not `/phone/save`: Bridge's
    // Settings, Phone was built against the path Pocket v2 fixed.
    Route {
        operation: "get_phone",
        method: "GET",
        path: "/phone",
    },
    Route {
        operation: "set_phone",
        method: "POST",
        path: "/phone",
    },
    // The one press that sets this Mac up for pairing his other Macs, read before the Gateway runs.
    Route {
        operation: "get_mac_setup",
        method: "GET",
        path: "/phone/setup",
    },
    Route {
        operation: "set_up_mac",
        method: "POST",
        path: "/phone/setup",
    },
    // A harness Fleet installs and signs in on his press: Codex, beside the agent CLI.
    Route {
        operation: "get_harness_setup",
        method: "GET",
        path: "/harness/setup",
    },
    Route {
        operation: "install_harness",
        method: "POST",
        path: "/harness/install",
    },
    Route {
        operation: "sign_in_harness",
        method: "POST",
        path: "/harness/sign_in",
    },
    // Who this machine is signed in as. `get_accounts` is read by whoever draws the
    // title bar menu; the three acts are a person's.
    Route {
        operation: "get_accounts",
        method: "GET",
        path: "/accounts",
    },
    Route {
        operation: "start_sign_in",
        method: "POST",
        path: "/accounts/start_sign_in",
    },
    // Registering the app sign-in uses: Bridge's press, then two routes the person's browser opens.
    Route {
        operation: "register_sign_in_app",
        method: "POST",
        path: "/accounts/sign_in_app",
    },
    Route {
        operation: "get_sign_in_app_form",
        method: "GET",
        path: "/accounts/sign_in_app/form",
    },
    Route {
        operation: "sign_in_app_registered",
        method: "GET",
        path: "/accounts/sign_in_app/registered",
    },
    Route {
        operation: "sign_out",
        method: "POST",
        path: "/accounts/sign_out",
    },
    Route {
        operation: "set_repository_profile",
        method: "POST",
        path: "/accounts/set_repository_profile",
    },
    // The shared home this machine syncs Kit against. A read, Sync, and the person's acts on a row.
    Route {
        operation: "get_shared_home",
        method: "GET",
        path: "/shared_home",
    },
    Route {
        operation: "sync_shared_home",
        method: "POST",
        path: "/shared_home/sync",
    },
    Route {
        operation: "add_to_shared_home",
        method: "POST",
        path: "/shared_home/add",
    },
    Route {
        operation: "bring_from_shared_home",
        method: "POST",
        path: "/shared_home/bring",
    },
    Route {
        operation: "choose_shared_home_side",
        method: "POST",
        path: "/shared_home/choose",
    },
    Route {
        operation: "get_home_kinds",
        method: "GET",
        path: "/shared_home/kinds",
    },
    Route {
        operation: "set_home_kind",
        method: "POST",
        path: "/shared_home/kinds/set",
    },
    Route {
        operation: "set_home_item",
        method: "POST",
        path: "/shared_home/items/set",
    },
    Route {
        operation: "set_home_repository",
        method: "POST",
        path: "/shared_home/repository",
    },
    // Kit over the Mac link: a read, a kind or an item switched on this Mac, and a clash settled on both Macs.
    Route {
        operation: "get_kit_link",
        method: "GET",
        path: "/kit/link",
    },
    Route {
        operation: "set_kit_link_kind",
        method: "POST",
        path: "/kit/link/kinds/set",
    },
    Route {
        operation: "set_kit_link_item",
        method: "POST",
        path: "/kit/link/items/set",
    },
    Route {
        operation: "settle_kit_clash",
        method: "POST",
        path: "/kit/link/settle",
    },
];
