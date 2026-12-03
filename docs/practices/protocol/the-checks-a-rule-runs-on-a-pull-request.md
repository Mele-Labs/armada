# The review tools a rule runs on a pull request: `mark_check_finding`, the `pr_checks` row and `review_checks`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 30 Nov 2026. `docs/concepts/pull-review.md`, *Agent runs*.
**Additive only**: one operation, one route, one thread row kind, one notice and the types they carry.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take.
The act itself, `run_review_tools`, is the rule's and was added with the rule files; this page is what Fleet does when it is done.

| Where | Side | Change |
| --- | --- | --- |
| `mark_check_finding` (`POST /sessions/check_findings`, `agent_access = "Yes"`) | An agent writes | `MarkCheckFinding` `{ session_id?, number, finding, fixed?, for_owner, why? }`, with exactly one of `fixed` (a commit) and `for_owner` (`true`). `session_id` is read only where the connection places no hosted session. Answers `CheckFindingMarked` `{ number, finding, mark }` |
| `SessionRow::PrChecks` (`kind` `pr_checks`) | Fleet writes, Bridge reads | `{ id, at, number, head, state, tools[] }`, one row for each set, `state` `running` or `finished`. `finished` is every tool `done` or `failed`, and does not wait on the Job |
| `PrCheckTool` | Fleet writes, Bridge reads | `{ id, name, state, failed?, findings[] }`. `state` is `running`, `done` or `failed`; `failed` is Fleet's reason, and `findings` is left out while the tool runs, where it found nothing and where it failed |
| `PrCheckFinding` | Fleet writes, Bridge reads | `{ id, text, place?, mark, why? }`. `id` is the tool's id, a hyphen and the finding's place in the tool's list from 1, so `risks-1`. `text` is the finding's title, `place` is a `ReviewPlace`, and `why` is the sentence the Job gave with its mark |
| `FindingMark` | Fleet writes, Bridge reads | Tagged by `kind`: `fixed` with `commit`, `for_owner`, or `unmarked`. **`unmarked` is what the Job has not said**, and Bridge draws it as for the owner |
| `Notice::ReviewChecks` (`review_checks`) | Fleet sends | The one word to the Job when the last tool of a set ends. A notice about code delivery, so a Job on a workflow that carries no code is sent none |

**Refusals.**

| Code | When |
| --- | --- |
| 422 `fleet.check_finding_refused` | A pull request the job has no set on; a finding id the set does not have; neither or both of `fixed` and `for_owner`; a `fixed` that is not at least seven hexadecimal characters; a `why` that is blank or past 280 characters; a `fixed` that is not on the pull request's branch as the forge lists its commits. Nothing is kept |
| 409 `fleet.check_set_running` | A tool of the set is still queued or reading. The Job is told when the last ends |

**A set is the tools one act started on one head.** The act runs on `pull_request_opened` and no other moment, so a later push starts nothing.
Each picked tool whose narrowing admits the Job starts as `start_review_run` starts it, at the head the forge says, and a run kept for that head is answered as it stands and not spent again.
Narrowing reads the Job's workflow, the files the pull request changes and the features those files belong to in the library of the Job's project.
A rule that names no tool the narrowing admits starts nothing and keeps no set.
A rule is only run where the owner saved one, and there is no fallback.

**A tool the owner starts by hand joins the set.** `start_review_run` of a tool, with no range, keeps the tool in the set of each live Job that holds the pull request, at the head the run reads and before the run can end.
A set already told is opened again while the run is going, so the Job is told once more when it ends, with every tool of the set.
A run kept for the head that answers at once tells a Job only if it was never told, and a pull request no live Job holds keeps no set.
The rule's own starts keep their set as before.

**The Job is told once.** `told_at` on the set is claimed in the store before the word is sent, so two runs ending together tell the Job once.
A word nobody heard, as when the Job is muted or waiting for a slot, gives the claim back and the next Fleet start tells it.
The word lists each tool's findings with their ids, places and a sentence of detail, names a tool that failed with Fleet's reason, and says what to do with them: fix the clear ones, commit and push, and mark each with the commit; bring the rest to the owner and mark each for him.
It is sent even where no tool found anything, and then says there is no finding to mark.

**Fleet reads what it is told.** A `fixed` commit must be one the forge lists on the pull request, or its head, which Fleet reads when the mark is made.
A mark is never made against findings still coming, and a second mark replaces the first.
The row is replaced by id each time a tool moves and each time a mark is kept, and the Job is published again.

**Nothing here holds a merge.** No gate reads a finding or a mark, and `approve_review` and `merge_pull_request` are as they were.

**A Fleet that stopped mid-set finishes it.** The store keeps each set (`check_sets`, `check_set_tools` and `check_set_marks`, migration `20261130T0300Z-check_sets.kept.sql`, new tables and nothing altered).
At start Fleet ends the runs of each untold set that nothing holds, draws the set, and tells the Job if every tool has ended.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
A Bridge that does not know `pr_checks` meets a row kind it cannot read, which is the skew refusing before it can.

**The event stream.** Untouched: the row is a `SessionRow` event and the notice is a thread message, both as every row and notice is.
