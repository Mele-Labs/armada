# A Job that started Jobs

**Part of:** [Job](../session.md).

A Job that started other Jobs reads where each stands and acts on them through `armada job`.
The case was 4 Nov 2026: a parent started eleven Jobs, could not see their state without reading transcripts, and stopping eight took eight steps by hand.

| | |
|---|---|
| `list_started_jobs` | Every Job below the caller, the ones it started and the ones those started in turn: each child is followed by its own descendants, oldest first at each level. Each is its summary line (id, title, state, branch, pull requests) with `started_by`, the Job that started it, and: whether it is held on its start card or paused; the workflow step it is on and what that step waits on; what it waits on the person for, the items Needs you shows for it, Fleet's own `unsent:<id>` among them; the Job it waits on before it starts, if any; and, once it ended, why and what its agent said with `all_done` |
| `command_started_jobs` | A list of entries `{session_id, act, ...}`, each done as a call of its own would be, in order. A refused entry leaves the others done, and each is answered in the order given: the child as it now stands, or the refusal |
| The caller | Placed by its connection, as `start_another_session` places it. **No body names it**, so a Job cannot read or command another's children. A call that places no hosted Job is refused 422 `fleet.started_unplaced` |
| Whose | A child is a Job the caller's own `started_to` link names. **The read walks the whole tree below the caller; the acts do not. Every act refuses any other Job with 422 `fleet.started_not_yours`**, a grandchild, a sibling and the caller's own parent included. A fork is not a child |
| Not gated | By no Operator switch. Any Job may act on its own children |

| Act | What it does |
|---|---|
| `withdraw` | Ends a child that has not begun, held on its start card or waiting on another Job: no agent ever ran. Its `start:<id>` item leaves the caller's Needs you. Refused 409 `fleet.started_begun` for one that has begun |
| `end` | Needs `why`, which the child is told when it has begun (the `started_job_ended` notice), then closes it as Bridge's End closes it: the slot goes back and the work stays on its branch. A beads issue it claimed through Fleet is handed back, with a note naming the Job that ended it. Allowed for a child that has pushed, since closing loses no work |
| `pause`, `resume` | The same Fleet acts the person's Pause and Resume run. Those two operations stay Bridge's |
| `change` | A new `condition` or `base` for a child that waits on one Job, whichever Job that is, one that is ending included, or `waits`, the whole list of Jobs it waits on, each with its own condition and base. The Job waited on is told which Job changed it |
| `drop` | The child no longer waits on anything. Its card stays held for the person, with its brief as the first message and no handoff from a Job it no longer waits on. Every Job it waited on is told |

> **Rule.** A Job acts only on the Jobs it started, and `held`, `workflow`, `model` and `effort` of a child stay the person's.
> Why: the parent knows what it asked for and when that stops being wanted, and the person's picks are what the child will do once he presses Start.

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
A single `condition` or `base` is for a child that waits on one Job. For a child that waits on several it is refused 422 `fleet.wait_which`, since it does not say which wait.
A wait that can no longer be met, because the Job waited on ended without what the condition needs, sends the child to its start card at once, whatever else it waits on.

## Places

At most N of the Jobs a Job started run at once below it.
N is read from the nearest of these:

| Layer | Where it is set |
|---|---|
| The Job's own | `change_places`, which a Job's agent calls for itself and the person calls for any Job, and which bridge's minus and plus call too |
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
`all_done` and `finish_up` are refused 409 `fleet.lifecycles_in_flight`, naming each one, and Fleet tells the parent when the last has ended.
That holds for a Job that is running, one on its start card, one waiting on other Jobs, one queued for a place and one paused.
One Job below it holds nothing: a Job that waits on the parent's own end, since that comes only after the parent finishes.
It is listed at End, and ending the parent neither ends it nor stops it starting.

Fleet tells the parent, once each, when a child leaves its start card, ends or has a pull request merged, with a message that wakes it and a `linked` row in its thread.

**It also tells the parent's agent, and no one else, each question or approval a child raises**, once for each item: the item the child's agent set with `waiting_for`, its question card, a permission, a question that lapsed, or a plan waiting on approval.
The message names the child and the item, says to answer it with `command_started_sessions` using the act `answer` or `approve` if the parent's brief or plan already settles it, and otherwise to leave it, and says not to write to the person about it.
**The item stays the child's own.** The person sees it on that Job's row, nothing is written to the parent's thread as a `linked` row, and nothing reaches him through the parent.
The owner, 19 Oct 2026, stopped the earlier notice because the parent's replies piled up in its thread as messages to him.
This word asks the parent not to write to him, and what it answers is the child's.

Nothing is drawn in Bridge.
The thread of a child that was ended this way reads *ended by its starter* where Fleet told it why.
