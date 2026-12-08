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
| Not gated | By no switch. Any Job may act on the Jobs below it |
| Apart | A start with `apart: true` writes no `started_by` or `started_to` row, so the Job is below nobody. It is for work the person asked for that is unrelated to the starter's. It is in no tree and takes no place below the starter. No `jobs_ended` gate or `all_done` of the starter waits on it, its asks stay on its own row, and it takes no plan group: `apart` with `group` is refused 422 `fleet.agent_start_apart_group`. The owner's condition, 1 Dec 2026: a Job can start a Job that is not its child |

| Act | What it does |
|---|---|
| `withdraw` | Ends a Job that has not begun, held on its start card or waiting on another Job: no agent ever ran. Its `start:<id>` item leaves the caller's Needs you. Refused 409 `fleet.started_begun` for one that has begun |
| `end` | Needs `why`, which the Job is told when it has begun (the `started_job_ended` notice), then closes it as Bridge's End closes it: the slot goes back and the work stays on its branch. A beads issue it claimed through Fleet is handed back, with a note naming the Job that ended it. Allowed for a Job that has pushed, since closing loses no work |
| `pause`, `resume` | The same Fleet acts the person's Pause and Resume run. Those two operations stay Bridge's |
| `start` | Presses Start on a Job still held on its start card, as the person's press does (`begin_session`). `delivery` is read where the Job's workflow asks how the work lands. Refused as the press is: 409 `fleet.session_waiting_unheld` for a Job that is not held |
| `stop` | Stops the Job's current turn, as Bridge's Stop does (`stop_session`). The Job stays live and its next message resumes it |
| `set` | Sets `model`, `effort` and `workflow` of a Job, each as the person's own pick does. At least one is required, and an empty string clears one. A model that is not switched on and an effort Fleet does not know are refused; a workflow is refused as `set_session_workflow` refuses it |
| `answer` | Answers a question the Job asked, put on a card or let lapse, held for the caller or in its `waiting_for`, with `choice` (an index into its options) or `text`. The item leaves the person's Needs you as if he had answered. The answer is kept as the Job's, with `by_job` naming the Job that gave it |
| `approve` | Gives the Approve a person gives to an item raised with `approves: true`, which closes a `you_approved` gate, or to the Job's plan waiting on approval (`plan:<version>`), which closes its `plan_approved` gate. The Job is told the Job above approved it, not the person. Kept as an answer with `by_job` |
| `pass_up` | Hands the person an item held for the caller: the same item waits in his Needs you on the Job's own row, and his answer goes to the Job. Refused 422 `fleet.started_not_held` for one he sees already |
| `change` | A new `condition` or `base` for a Job that waits on one Job, whichever Job that is, one that is ending included, or `waits`, the whole list of Jobs it waits on, each with its own condition and base. The Job waited on is told which Job changed it |
| `drop` | The Job no longer waits on anything. Its card stays held for the person, with its brief as the first message and no handoff from a Job it no longer waits on. Every Job it waited on is told |

> **Rule.** A Job acts on every Job below it: it starts, stops, sets, answers and approves for them as the person would, and what they ask reaches it first.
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

## Waits on several Jobs

A started Job may wait on more than one Job, and begins only when every wait holds.
`start_another_session` takes `after`, the first wait, and `also_after`, a list of the others, each `{session, condition, base, needs}`.
A start that names only `after` is a wait on one Job, as it always was.
A Job is named once, so a start that names one twice is refused 422 `fleet.wait_twice` and makes no Job.
Each wait has its own condition, and each Job waited on is told, as a single wait's Job is.

The record and `list_started_sessions` carry the first wait as `waits` and the others as `also_waits`, so a reader that knows one wait still reads the first.
The map draws an edge from every Job waited on, each with its own `met`.
`change` takes `waits` to name the whole list again: it replaces the old one, a Job that stays with the same condition is not told again, and a Job that leaves is told it no longer waits.
A single `condition` or `base` is for a Job that waits on one Job. For a Job that waits on several it is refused 422 `fleet.wait_which`, since it does not say which wait.
A wait that can no longer be met, because the Job waited on ended without what the condition needs, sends the child to its start card at once, whatever else it waits on.

## Places

At most N of the Jobs a Job started run at once below it.
N is read from the nearest of these:

| Layer | Where it is set |
|---|---|
| The Job's own | `change_places`, which a Job's agent calls for itself and the person calls for any Job, and which bridge's minus and plus call too |
| A lead's | 2, for the orchestrator of an open sub project, whose agent may not set its own |
| The project's | the `jobs_at_once` key of its `values:` block |
| Kit's | the same key in Kit's `values.yml` |
| The machine's | `limits.startedJobsAtOnce` in settings.json, where it was saved |
| Shipped | 2 |

A number is from 1 to 8, and a file or a call naming another is refused.
A Job's agent names no Job and sets its own, and may not set another's.
`get_job_map` answers the number in force as `places`, and `job_map.changed` goes out when it changes.
Lowering N stops nothing that runs, and raising it begins queued Jobs at once.

**Only a begun Job takes a place.**
A Job on its start card takes none, nor does one still waiting, one paused, or one whose pull request merged.
The map's Now band and Fleet count the same Jobs, because both read one rule.

## The queue

A started Job begins when a place is free below its starter, whether it waits on other Jobs or on none.
With none free it stays queued: the state is `queued`, and nothing runs.
A Job that waits has its edges read `met` while it queues.
A Job that waits on none reads `queued_for_place` on its record and in `list_started_sessions`, and Fleet keeps the brief it begins with.
When a Job below the same starter ends, merges or pauses, Fleet begins the queued Jobs in the order they were started, until the places are full.
The Next band numbers its Jobs in that order, so the number says which one begins first.
A parent may withdraw a queued Job as it may one on its start card, and it never begins.
A Job held for the person is not queued for a place: it reaches its start card when its waits hold, and takes a place when the person presses Start.
A start the person makes himself is not held by the places.

## Planned groups

A group of the plan written for a Job of its own shows as planned until a Job covers it.
A Job covers a group when it was handed the group, or when the group's title is the Job's title, sits inside it, or sits inside the brief the Job waits on, ignoring case and punctuation.
Any Job the plan's owner started covers it, one that ended included, because a Job that finished the work did it.
This reads titles and nothing else, so a Job titled differently from its group, that was not handed it, still shows the group as planned.

## What a parent is told, and finishing

**A parent cannot finish while any Job below it has not ended.**
`finish_up` is refused 409 `fleet.lifecycles_in_flight`, naming each one, and Fleet tells the parent when the last has ended.
Its `all_done` is taken, and each Job below it that has not ended is a row of the card the claim puts to the person.
That holds for a Job that is running, one on its start card, one waiting on other Jobs, one queued for a place and one paused.
One Job below it holds nothing: a Job that waits on the parent's own end, since that comes only after the parent finishes.
It is listed at End, and ending the parent neither ends it nor stops it starting.
End reads a child as Running only once it has begun, so a rule on `job: running` fires then and not when the child is created.

Fleet tells the parent, once each, when a child leaves its start card, ends or has a pull request merged, with a message that wakes it and a `linked` row in its thread.

Nothing is drawn in Bridge.
The thread of a child that was ended this way reads *ended by its starter* where Fleet told it why.

## A child asks its parent first

**A question or approval a started Job raises goes to the Job that started it, not to the person** (the owner, 1 Dec 2026).
The case was the night of 30 Nov: two children stopped at their plan step waiting on his Approve while he slept, though he had approved the parent's plan that listed their work, and others asked him about their own brief.

| Held for the parent | Waits on the person at once |
|---|---|
| A question the agent raised with `waiting_for`, with options, an `answer` act or none, or with `approves` | A command to run, a pull request to approve or a Job to open |
| A question on the agent's card, and one that lapsed | A permission, a walk, a sketch, a document, a draft |
| Its plan waiting on approval | Its start card, a choice of slot or of delivery, a reply that ends in a question |

While the parent is live and not paused, a held item is in `with_parent` on the child's record and in `list_started_sessions`, never in `waiting_for`.
So no Needs you row, Dock count or sound reaches the person, and the child's row does not read as waiting on him.
The parent's agent is told of each once, and settles it with `answer` or `approve`, or hands it to him with `pass_up`.
A plan held for the parent comes whole in that Job's `plan` in `list_started_sessions`, so it is read before it is approved.
**Passed up, it is the same item on the child's own row**, and it joins the starter's queue as below. His answer goes straight to the child, so there is one channel per ask.
The pass is kept, so the item stays his whoever writes to the child next.
Where the project's first mate runs, an item the parent passed up goes to the first mate next, and then to him.
The first mate holds it for its whole hold counted from the pass, not from when the child raised it, so a lead that took a while to read it still leaves the first mate time.
This is the chain for a lead's Jobs: a Job asks its lead, the lead passes up what its plan does not settle, then the first mate, then him (the owner, 3 Dec 2026).
What he writes to a lead himself is sent to the project's first mate too.
Where it disagrees with what he told the first mate, neither stands: the first mate tells the lead to hold that part and brings him the clash as one item with both.

**What the child asks in reply to him is his.** An item raised after his own message to the child, with no message from Fleet or another Job between, waits on him at once (his pick, 1 Dec 2026).
A message from Fleet or the parent after his takes the next asks back to the parent.
Its first message is the brief the parent wrote, even when he pressed Start on its card, so it is not his.
**A parent that ended or is paused holds nothing**: every item waits on him, as it would for a Job nobody started.
His own answer on the child's thread still settles a held item, as any answer does.

The message to the parent names the child and the item and says not to write to the person about it.
Nothing is written to the parent's thread as a `linked` row, and nothing reaches him through the parent.
The owner, 19 Oct 2026, stopped the earlier notice because the parent's replies piled up in its thread as messages to him.

## A child's asks in its starter's queue

**What a Job below asks him stands in its starter's queue, after the starter's own** (the owner, 1 Dec 2026).
He answers a Job's asks one at a time in one Needs you card, and the asks of the Jobs it started follow its own there, each marked with the Job that asks it.
`get_needs_you` on the starter carries them as `started`, every live Job below it in the order `list_started_sessions` reads the tree, each `{ from: { session_id, title }, item }`.
Each `item.order` follows on from the starter's own last, and its `why` is Fleet's: *A Job this one started waits on you*.
The band's rows carry the same asks after the starter's own in each section, each with `from`.

| Joins | Does not |
|---|---|
| Every item of the child's `waiting_for`, an item passed up included | What it holds for the Job above (`with_parent`): that is not his yet |
| | Its `done`, which is the child's to end and not an ask |
| | Its start card, where a Press Start item in the queue already names it |

**His answer goes to the child by the child's own path**, `answer_waiting` and the rest naming `from.session_id`, so the item closes on the child and leaves the starter's queue on the next read.
The item stays the child's own: the child's row still shows its own state, and the starter's record and `waiting_for` are unchanged, so no count, sound or To review row reaches him twice.
A starter that has ended carries none.
A Job started `apart` is below nobody, so its asks stay on its own row.

## A child started on its workflow and plan

`start_another_session` takes `workflow`, the workflow the child starts on whatever `kind` says, checked as any start's is, and `plan`, a plan in `record_plan`'s shape.
**The plan is recorded for the child and approved by the parent before its first turn**, kept as the parent's answer with `by_job`, and the child's brief ends saying the Job that started it approved it.
**Its plan step is passed, not skipped**: the child holds the plan, so its later groups, gates and tasks stand on it, and a version it records after stands on that approval unless it passes `ask_again`, which goes to the parent first.
A plan the child's `record_plan` would refuse, such as one naming a sketch it holds none of, refuses the start and leaves no Job.

