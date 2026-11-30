# A Job's branch and worktree in its panes: `get_session_branch_patch` and `search_files?session_id=`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 30 Nov 2026. `armada-ttau` and `armada-tuvu`. A Job's Files tab listed the checkout at rest, cut to 50 paths, and its Changes tab had nothing to show until the Job opened a pull request. Both now read the Job's own worktree.
The protocol ID moves with `crates/ipc/src`, the operation files and the route table, and there is no number to take.

| Where | Side | Change |
| --- | --- | --- |
| `get_session_branch_patch` (`GET /sessions/branch_patch?session_id=`) | Fleet serves, Bridge reads | New. Answers `SessionBranchPatch`: `branch`, `patch` (the worktree against where the branch met the base, commits, uncommitted and untracked writes alike, a `diff --git` section per file) and `cut?`, left out when false. The judge's own read of a Job. 404 `fleet.no_such_session`, 409 `fleet.session_no_worktree`, 500 `fleet.session_branch_patch_unread` |
| `search_files` `?session_id=` (`GET /manifest/files`) | Bridge sends, Fleet reads | New optional query parameter: the Job whose `cwd` is searched. With `q` empty the answer is every path there, up to 20,000; a typed `q` is cut to 50 as before. More than one of `manifest_id`, `root` and `session_id` is a 422 `fleet.unacceptable_proposal`, where only `root` with `manifest_id` was before |

**Additive.** One new operation and type, one optional query parameter. Bridge lists the branch first in the Changes picker for a Job Fleet hosts and opens on it.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves. An older Fleet ignores `session_id` and answers the checkout at rest.
