// The words a thread row's `notice` may carry. Pocket keeps its own copy of the list: its wire types are generated
// (`docs/practices/protocol/pockets-wire-types-are-generated.md`) and a generated type is no list to test a word against.
/** Every word a Fleet notice goes by and a person can turn off, which a thread row carries. `crates/ipc/src/notices.rs`. */
export const NOTICES = [
  "behind_base",
  "pr_checks_failed",
  "pr_conflicts",
  "pr_dropped",
  "pr_unmergeable",
  "pr_merged",
  "pr_auto_merge",
  "pr_ready_to_merge",
  "pr_queued",
  "pr_handed",
  "pr_comments",
  "slot_free",
  "slot_kept",
  "build_moved",
  "write_clash",
  "slot_stranded",
  "main_red",
  "rail_nudge",
  "rail_step",
  "stop_nudge",
  "usage_trip",
  "limit_wake",
  "sign_in_wake",
  "plan_approved",
  "auto_land_refused",
  "retro_note",
  "reply_claim",
  "context_handoff",
  "walk_failed",
  "workflow_changed",
  "delivery_asked",
  "delivery_chosen",
  "watch_saw",
  "taught",
  "issue_lost",
  "document_sketch",
  "task_marked",
  "lifecycle_rule",
  "lifecycles_clear",
  "operator",
  "started_job_ended",
  "gate_closed",
  "gate_hold",
  "claims",
  "red_streak",
  "review_checks",
  "secret_commands",
  "account_sign_in",
] as const;

export type Notice = (typeof NOTICES)[number];

/** Whether a row's `notice` is a word Bridge knows how to mute. */
export const isNotice = (word: unknown): word is Notice =>
  typeof word === "string" && (NOTICES as readonly string[]).includes(word);
