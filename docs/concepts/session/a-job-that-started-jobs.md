# A Job that started Jobs

**Part of:** [Job](../session.md).

A Job that started other Jobs reads where each stands and acts on every Job below it through `armada job`.
The case was 4 Nov 2026: a parent started eleven Jobs, could not see their state without reading transcripts, and stopping eight took eight steps by hand.

| | |
|---|---|
| `list_started_jobs` | Every Job below the caller, the ones it started and the ones those started in turn: each child is followed by its own descendants, oldest first at each level. Each is its summary line (id, title, state, branch, pull requests) with `started_by`, the Job that started it, and: whether it is held on its start card or paused; the workflow step it is on and what that step waits on; what it waits on the person for, the items Needs you shows for it, Fleet's own `unsent:<id>` among them; the Job it waits on before it starts, if any; and, once it ended, why and what its agent said with `all_done` |
| `command_started_jobs` | A list of entries `{session_id, act, ...}`, each done as a call of its own would be, in order. A refused entry leaves the others done, and each is answered in the order given: the Job as it now stands, or the refusal |
| The caller | Placed by its connection, as `start_another_session` places it. **No body names it**, so a Job cannot read or command another's children. A call that places no hosted Job is refused 422 `fleet.started_unplaced` |
| Whose | A child is a Job the caller's own `started_to` link names, and a Job below the caller is a child, a child's child, and so on. **The read and every act reach the whole tree below the caller. Every act refuses any other Job with 422 `fleet.started_not_yours`**, a sibling and the caller's own parent included. A fork is not a child |
| Not gated | By no Operator switch. Any Job may act on the Jobs below it |

| Act | What it does |
|---|---|
| `withdraw` | Ends a Job that has not begun, held on its start card or waiting on another Job: no agent ever ran. Its `start:<id>` item leaves the caller's Needs you. Refused 409 `fleet.started_begun` for one that has begun |
| `end` | Needs `why`, which the Job is told when it has begun (the `started_job_ended` notice), then closes it as Bridge's End closes it: the slot goes back and the work stays on its branch. A beads issue it claimed through Fleet is handed back, with a note naming the Job that ended it. Allowed for a Job that has pushed, since closing loses no work |
| `pause`, `resume` | The same Fleet acts the person's Pause and Resume run. Those two operations stay Bridge's |
| `start` | Presses Start on a Job still held on its start card, as the person's press does (`begin_session`). `delivery` is read where the Job's workflow asks how the work lands. Refused as the press is: 409 `fleet.session_waiting_unheld` for a Job that is not held |
| `stop` | Stops the Job's current turn, as Bridge's Stop does (`stop_session`). The Job stays live and its next message resumes it |
| `set` | Sets `model`, `effort` and `workflow` of a Job, each as the person's own pick does. At least one is required, and an empty string clears one. A model that is not switched on and an effort Fleet does not know are refused; a workflow is refused as `set_session_workflow` refuses it |
| `answer` | Answers an item in the Job's `waiting_for` that asks a question, with `choice` (an index into its options) or `text`. The item leaves the person's Needs you as if he had answered. The answer is kept as the Job's, with `by_job` naming the Job that gave it |
| `approve` | Gives the Approve a person gives to an item raised with `approves: true`, which closes a `you_approved` gate. Kept as an answer with `by_job` |
| `change` | A new `condition` or `base` for a Job that waits on another Job, whichever Job that is, one that is ending included. The Job waited on is told which Job changed it |
| `drop` | The Job no longer waits. Its card stays held for the person, with its brief as the first message and no handoff from a Job it no longer waits on. The Job waited on is told |

> **Rule.** A Job acts on every Job below it: it starts, stops, sets, answers and approves for them as the person would.
> Why: the parent knows what it asked for, when that stops being wanted and what each Job below it needs to carry on, and the person decided a parent has full control of its tree (30 Nov 2026).

**An answer is marked as the parent's, never as the person's.**
The person's own answers are kept as they were. An answer from a Job carries `by_job`, the id of that Job, on the answer the Job's thread card draws.
No decision of the owner is filed for it, and an `answer` or `approve` reaches only items that ask a question or for approval: not a permission, a handoff or a Fleet card.

**Withdraw leaves nothing behind.** The child ends, its slot is not leased because none was, and its `start:<id>` item leaves the caller's list on the same read, as any end takes it.
**End hands an issue back only while its Job holds it.** The release is `bd unclaim --if-assignee`, so an issue another machine has since taken is never taken from it, and it is synced at once.
The link from the issue to the Job stays, so a merge of the child's pull request can still close the issue it was for.
A backlog that would not take the release is said in the caller's thread, and the end stands.

**`get_job_map` reads the same tree as one card.**
It sorts each Job into Now, Next, Later or Done, gives it its step track, its activity line, its pull request and the question it asks, and draws an edge from the Job waited on to the Job that waits, amber where the Job waited on waits on the person.
A plan group written for a Job of its own and not yet handed to one is a Later node.
The map is worked out on every read, and `job_map.changed` says to read it again.

Nothing is drawn in Bridge.
The thread of a child that was ended this way reads *ended by its starter* where Fleet told it why.
