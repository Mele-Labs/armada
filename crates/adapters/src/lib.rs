//! Everything that talks to something outside Armada.
//!
//! The agent CLI, git2, the keychain, the model client — and the health probes
//! for each, because a probe is the smallest instance of what this crate already
//! owns. git2 is here for worktrees regardless, so asking whether git works adds
//! no dependency.
//!
//! **This is the only crate permitted to name a vendor.** Outside it, a vendor's
//! name is the boundary having leaked, and the gate refuses it.
//!
//! A dedicated health crate was rejected: no measurement backs the seam, and
//! grouping by surface rather than by capability is the shape that grew v1's
//! core to 38,470 lines.

//! # What is built so far
//!
//! Version control ([`GitVcs`], the work-product reader beside it,
//! [`reclaim`] — which deletes branches, and is the
//! only thing in the workspace that can — and delivery, which
//! brings a finished Job's branch up to its base, pushes it and opens it for
//! review), and the agent harness: [`HeadlessAgent`] renders a confined Drone into a program and
//! an argument list, [`transcript`](mod@transcript) reads what that Drone says
//! back, and [`mcp`](mod@mcp) writes the one-server configuration file the two
//! flags that confine it point at — and, in the repository rather than beside
//! the store, the one entry that tells an agent working there how to reach
//! Fleet at all.
//!
//! And the Judge: [`judge`](mod@judge) renders the same CLI as a one-shot call
//! — one turn, no tools, no MCP server and no directory — which is how the
//! semantic tier reaches a model without reaching a session.
//!
//! **The harness does not spawn.** Starting a process, detached, is `fleet`'s —
//! see `adapter_traits::AgentHarness` for the three things that split buys, the
//! first of which is that every confinement property here is a value a test
//! reads rather than a process a test has to start.
//!
//! [`IssueLookup`] is the same split again: it renders the call that
//! would resolve a bare issue link, and `fleet` is what has a network to run
//! it with.

mod store_worker;
mod acted;
pub mod agent_mod;
pub mod debug_facts;
mod annotations;
/// The forge over GitHub's API where the repository is on `github.com`, and `gh` where not.
mod api_forge;
mod background;
/// The check an offer for the owner's preview gets: merged with main and the other offers, and compiled.
pub mod preview_check;
mod base;
mod basing;
/// The beads tracker, which Fleet also writes to and syncs.
mod beads_tracker;
pub mod browser_shell;
mod build_standing;
mod main_blocked;
pub mod check_blame;
mod checkout_send;
mod ci_workflows;
pub mod clash;
mod folder_watch;
pub use folder_watch::FolderWatch;
pub mod feature_commits;
mod cloning;
mod commit;
mod concurrently;
/// What a hosted Job's process shares with the door.
mod conversing;
mod delivery;
mod error;
/// The setup a person already has, read to be shown. `#1491`.
mod existing_setup;
mod fetching_the_base;
mod filing;
/// Where a repository lives on its forge, and what a request's links name.
mod forge_address;
/// Every call to GitHub's API, counted by caller, API and answer, for Fleet's log and debug report.
pub mod forge_tally;
mod gh_forge;
/// Claude Code's folder, as the shared home writes into it.
mod harness_home;
/// GitHub's API over one pooled HTTPS client, in place of a `gh` process per call.
mod github_api;
mod harness;
mod held_forge;
/// What a link on a Job points at: a Claude artifact, a document site, or any other page.
mod link_site;
/// A session Bridge hosts: a live process, resumed by id. Since 23.49.
mod hosted_session;
mod codex_ask;
pub use codex_ask::CodexAsk;
mod codex_turns;
pub use codex_turns::{render_codex, render_codex_through, run_turns, CODEX_HARNESS, CODEX_HARNESS_NAME, CODEX_ON_PATH, CODEX_TURNS};
/// Codex installed and signed in, to its account or through a proxy.
mod codex_model_list;
mod codex_setup;
pub use codex_setup::{
    ask_proxy_models, codex_on, codex_sign_in_args, codex_signed_in_args, no_codex_installer, proxy_key_into, CodexInstaller,
    CodexProxy, CodexProxyKeys, BREW_PLACES, CODEX_ACCOUNT_NAME, CODEX_PROXY_ICON, CODEX_PROXY_KEY_ENV, CODEX_PROXY_NAME, CODEX_PROXY_SERVICE,
};
/// What Codex's plan and the proxy's budget have used, read after a turn.
mod codex_usage;
pub use codex_usage::{ask_proxy_spend, codex_reading, CodexReading, CODEX_CONTEXT_WINDOW};
/// Which CLI a hosted Job runs on, chosen per Job.
mod hosted_harness;
pub use hosted_harness::{ask_codex_models, codex_models, HostedHarness, CODEX_MODELS};
pub mod quiet_analyzer;
mod operator_prompt;
mod inline_comments;
mod issue_lookup;
/// Reading a repository's open issues and writing back on one. #91.
mod issue_tracker;
mod issue_writes;
/// The keys, addresses and filters of a Manifest's Jira `tracker:` block. #91.
mod jira;
mod jira_lookup;
mod jira_tracker;
mod judge;
pub mod kit_pieces;
mod keeping_current;
mod landing;
/// Fleet's local language model, fetched once and run on the CPU.
pub mod language_model;
/// The pool of warm worktrees a repository leases out, shared by agents.
pub mod leasing;
mod mac_build;
pub mod machine_vitals;
mod main_ci;
mod manifest_edit;
mod mcp;
mod mcp_configured;
mod mcp_control;
mod merge_queue;
mod merging_in;
mod merging_the_base_in;
mod models_offered;
/// The step onto a base, used by `merge_by: push`.
pub mod onto_base;
/// Which files a person's commits changed. `docs/concepts/pull-review.md`.
mod history;
mod outside;
mod consulting;
mod pull_events;
mod pull_reading;
mod pull_request_comments;
mod pull_request_detail;
mod pull_request_diff;
mod pull_request_facts;
mod pull_request_file;
mod pull_request_patch;
mod pull_request_review;
mod pull_request_threads;
mod pull_request_writes;
mod pull_review_lists;
/// What a Link's address names, and the call that fetches it. `#1293`.
mod reading_in;
mod reclaim;
/// A repair's process: one turn in a Job's checkout, with the tools to write.
mod repairing;
mod remembering;
mod recorded_laps;
mod queue_runs;
mod rerunning;
/// A scout's process: one ask, read tools only, inside one checkout.
mod scouting;
pub mod session_folders;
pub mod project_skills;
pub mod session_runs;
/// Signing in with the forge's device flow.
/// The shared home on GitHub, and a folder on this machine read and written.
mod shared_home;
mod sign_in;
/// Registering the app the device flow signs in with.
mod sign_in_app;
/// The tracked files of a checkout that hold some words, for a pinned note.
pub mod source_search;
/// A worktree before a person's run, and putting back what the run changed.
pub mod snapshot;
/// A bucket over HTTP, signed with the person's own cloud credentials.
mod bucket;
mod bucket_credentials;
mod bucket_signing;
/// Requests: one HTTP request a person or an agent names, and its secret variables in the Keychain.
mod requests;
mod mac_keys;
mod request_secrets;
mod secret_commands;
/// The commands a UAT environment names, in the person's login shell.
mod environment_shell;
/// Deploying a project's claims store to the person's own Cloudflare account, and the token he pasted for it.
mod cloudflare_api;
mod cloudflare_tokens;
/// The central store over HTTP, signed with this machine's key.
mod store;
mod store_device;
mod store_peers;
mod store_signing;
/// The directories of a repository's base and the paths an agent has changed in a slot.
pub mod gate_worktree;
pub mod territory;
/// A terminal session's thread, drawn from the transcript its agent CLI keeps.
pub mod terminal_thread;
/// The test map's measured laps of a Cargo workspace.
mod test_map;
mod test_map_for;
mod test_map_static;
pub mod turn_lines;
pub mod taught_tracker;
mod tool_install;
mod tracker_providers;
mod subagent_lines;
mod transcript;
mod under_review;
mod watch_files;
mod watching;
/// The watch recipes Armada ships, and what `armada watch-line` reads for them.
mod watch_lines;
mod work_product;
mod starting;
mod worktree;

#[cfg(test)]
mod tests;

pub use annotations::annotation_places;
pub use build_standing::{
    branch_in_build, branch_tip, build_made_of, build_merges, fetch_branch, fetch_main, fetch_origin, fetch_pull_head, on_main, origin_branches, position_against_main, pull_merged_in_build, tip_under_build, BranchInBuild, BuildMade, BuildMerges,
};
pub use main_blocked::{delete_files, main_blocked, pull_main, stash_files, MainBlocked};
pub use ci_workflows::ActionsWorkflows;
pub use concurrently::concurrently;
pub use conversing::{
    door_tools, path_written, wrote_the_checkout, CHANGES_THE_CHECKOUT, COMPACT_COMMAND,
};
pub use error::{CommitWorkError, CreateWorktreeError, ReadWorkProductError};
pub use existing_setup::{has_own_skill, ExistingSetup, Home};
pub use forge_address::{issues_linked_in, linked_in, links_in, pull_linked_in, remote_of, ForgeAddress};
pub use link_site::{link_site, LinkSite};
pub use store_worker::{CLOUDFLARE_TOKEN_PAGE, STORE_WORKER};
pub use pull_events::ApiPullEvents;
pub use github_api::{
    forge_token_as, Answer, ApiFailure, GitHubApi, GitHubRepository, NotGitHub, Paged, RateLimit, GITHUB_HOST,
};
pub use harness::HeadlessAgent;
pub use models_offered::HarnessModel;
pub use operator_prompt::{role_rules, OperatorPrompt};
pub use hosted_session::{builds_in_place, check_line, reads_only, CheckLine, HostedLaunch, HostedRefused, HOSTED_HARNESS, OPERATOR_STYLE, MOD_INSTALLED_MANIFEST, MOD_MANIFEST, SESSION_RULES};
pub use issue_lookup::IssueLookup;
pub use outside::command_reach;
pub use consulting::{consulted, Consulted, ConsultedKind};
pub use issue_tracker::IssueTracker;
pub use test_map_for::{collector_for, Feeder};
pub use test_map_static::TypeScriptImports;
pub use taught_tracker::{graph_recipe_problem, run_graph_recipe, run_metric, TaughtTracker, TaughtTrackers, TrackerFile};
pub use tracker_providers::TrackersByProvider;
pub use mcp::{publish_the_agents_door, publish_the_jobs_servers, HostedMcpServer, Published, REPOSITORY_CONFIG};
pub use mcp_configured::{ConfigPlaces, ConfigStamp, Configured, McpConfig};
pub use mcp_control::{
    control_answer, interrupt_request, mcp_request, Answered, ControlAnswer, McpRequest, McpServer, McpSignIn, McpState, SetAnswer,
};
pub use reading_in::{
    bounded, fetching, forge_facts, forge_node, milestone_read, source_of, text_of_a_page,
    text_of_a_session, AnIssue, Fetch, MilestoneRead, Source, StaysALink, Taken, FETCH_SECONDS,
    FORGE_HOST, MOST_ISSUES, SESSIONS,
};
pub use remembering::{personal_settings, remember_the_rule, Remembered, PERSONAL_SETTINGS};
pub use repairing::{denied_to_a_repair, RepairRefused, Repairing};
pub use scouting::{
    checkout_as_it_stands, denied_to_a_scout, files_a_search_showed, no_servers, CheckoutRead,
    Looked, ScoutRefused, Scouting, Shown,
};
pub use subagent_lines::{subagent_calls, subagent_parent, SubagentCall};
pub use transcript::{asked_to_stop_task, background_form, writing_task_output, init_commands, inside_a_subagent, message_sent, sent_message, viewed_image, written_document, written_job_page};
pub use watch_files::watch_recipes_on_base;
pub use watch_lines::{carried_watch_recipes, read_watch, WATCH_READERS};
pub use harness_home::AgentHome;
pub use shared_home::{Folder, ForgeHomes};
pub use sign_in::ForgeSignIn;
pub use bucket::{BucketAddress, ObjectBucket};
pub use cloudflare_api::{HttpCloudflare, CLOUDFLARE_API};
pub use cloudflare_tokens::{KeychainCloudflareTokens, CLOUDFLARE_TOKEN_SERVICE};
pub use mac_keys::{KeychainMacKeys, MAC_KEY_SERVICE};
pub use mac_keys::McpHeaderKeys;
pub use request_secrets::{KeychainSecrets, METRIC_TOKEN_SERVICE, SECRET_SERVICE};
pub use secret_commands::{login_shell, run_secret, SECRET_COMMAND_TIMEOUT};
pub use requests::HttpRequests;
pub use environment_shell::LoginShell;
pub use store::HttpStore;
pub use store_device::{device_id, remember_device, DeviceKey, ID_FILE, KEY_FILE};
pub use store_peers::signed_for_peer;
pub use starting::{inferred_base, inside_a_repository, start_linked_repository, start_repository};
pub use test_map::NextestCoverage;
pub use api_forge::{ApiForge, ApiTrackers};
pub use gh_forge::GhForge;
pub use worktree::GitVcs;
