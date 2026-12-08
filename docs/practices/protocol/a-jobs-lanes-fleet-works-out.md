# A Job's lanes, worked out by Fleet: `SessionRecord.lanes`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 11 Nov 2026. Fleet works out the lanes a Job draws, and every client draws what it serves.
Bridge worked them out in TypeScript: `lanesOfJob` in `classic-final:packages/screens/src/session-lanes.ts` read what the Job holds, and `jobLanes` in `LaneCanvas/build.ts` drew lanes and edges from it.
The native Bridge and Pocket read this instead.
**Additive only**: one field on an existing type and the types it carries; no operation, route, event kind or error.
Electron Bridge keeps its own TypeScript reading, so `get_job_lifecycles` and `job_lifecycles.changed` are as they were.
The protocol ID moves with `crates/ipc/src` and `classic-final:packages/protocol/src`, and there is no number to take: `armada need` has nothing to order.
The Rust half is `crates/ipc/src/job_lanes.rs`; the reading is `crates/fleet/src/job_lanes.rs` with `read.rs` and `draw.rs` under it, and `crates/fleet/src/lane_keeping.rs` hands it what the store holds.
Bridge's half is `classic-final:packages/protocol/src/job-lanes.ts`, written by hand, field for field.

| Where | Side | Carries |
| --- | --- | --- |
| `SessionRecord.lanes` | Fleet writes, Bridge reads | `JobLanesView`, absent for a Job that has ended and for one that holds nothing and follows no workflow |
| `JobLanesView` | Fleet writes | `{ workflow, at, working?, skipped?, job, lanes, rules }` |
| `JobLanesView.job` | Fleet writes | `JobLanesHeld`: `{ copy, instances, fired, changes, waiting? }`, what a Job holds and what its rules did, for the panels |
| `JobLanesView.lanes` | Fleet writes | `LaneView[]`: the workflow's lane first where the Job follows one, then a lane for each instance it holds, each with its `LaneNode`s |
| `JobLanesView.rules` | Fleet writes | `LaneEdge[]`: a rule that fired, or one still waiting, between two nodes |

## Why a field, and not a route with an event

The lanes stand on the Job's record: the step it is on, the steps it skipped and when each began, what its step waits on, and whether the agent is working.
The record is published whole on every change, so a field is current wherever one of those moves, and no new place has to remember to raise an event.
A route with its own event would have raised it from each of those places and from every move of what a child Job holds, and kept a memory of the last lanes sent that every other publish of the record would have made stale.

## What Fleet reads

The reading is a port, branch for branch and in the same order, and `crates/fleet/tests/workflow/job_lanes.rs` holds the cases of `session-lanes.test.ts` on the same inputs.
A change to one side is a change to the other until Electron reads this field too.

| Input | Read from |
| --- | --- |
| What the Job holds | `JobLifecycles`, as `get_job_lifecycles` serves it |
| The workflow, its steps and the step the Job is on | `workflow`, `workflow_copy`, `workflow_step`, `workflow_visits` and `skipped_steps` of the record; a workflow Fleet does not hold has a name and no steps |
| What the step waits on | `workflow_waiting_on` |
| The rules | the Job's copy (`JobLifecycles.rules`), else those `list_lifecycle_rules` serves for its repository |
| A ticket handed to a Job it started | that Job's `JobLifecycles`, and the issue titles the Job and the Jobs it started hold |
| Working | the hosted turn is working, and Fleet names the Job's step |

**Workflows off drops the workflow and keeps what the Job holds**, as `features.workflows` does in the TypeScript.
A Job that holds nothing and follows no workflow with a step has none, and so does a Job that ended.

**A ticket handed to a Job this one started has no lane here**: an ended ticket that a `job` instance links to is on that Job's lane, in the state the Job reads it in.
Fleet republishes the record of the Job that started a Job whenever a lifecycle of the started one moves, since the parent's lanes draw that state.

## Where it departs from the TypeScript

- **A time is an instant, never a clock.** Fleet knows no time zone. `LaneFired.at`, `LaneFiredAct.at` and `LaneEdge.fired_at` are instants, and the client words them, as the lanes' chips word them.
- **An edge says what it waits for apart from when it fired.** The TypeScript put either in one `meta`. `waits` is set while a rule has not fired, `fired_at` once it has, and never both.
- **What no real Fleet sets is not on the wire.** The mock's `triage`, a fired rule's `needs`, an instance's `assignee` and `says`, a step's `endsOn` (so no `wait` or `document` node kind), and a rule's `ifs`, `does` and `scope`.
- **`inFlight` is not here.** `SessionRecord.in_flight` is that list, and Fleet reads it from the store: [a Job's in-flight list](a-jobs-in-flight-list.md).

## The event

`SessionChanged` carries the record, so it carries the lanes; no new event.
The step, the turn and what the step waits on move on paths that already publish the record, and what a Job holds, its rules' acts and the changes to its copy publish it from `job_lifecycles_published` for a Job that holds an instance.
A Job that holds none and changes its copy has its record published by the path that changed the copy, and not by this one.
**Fleet publishes the record again when what a Job it started holds moves**, from the same place that publishes `job_lifecycles.changed`.

## Cost

Every record built for a live Job that holds an instance or follows a workflow reads `JobLifecycles` for it and for each Job it started.
A Job whose copy holds no rule also reads its repository's rules from the pieces on disk, as `list_lifecycle_rules` does; nothing is cached.
**This is unmeasured.** A lane tree is a few KB for a Job with a ticket and a pull request, and it rides every `session.changed` and every Job in a list.

## Skew and the event stream

The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**This makes the unbounded sink worse, and does not bound how much.**
No event is added, but each `session.changed` of a Job with lanes is larger, and a started Job's move now publishes its parent's record as well.
The sink is still unbounded from the application side, and a client that missed events reads the Job's record again on the resync after `Missed`.

## A workflow's lanes, for its editor: `get_workflow_lanes`

Since 12 Nov 2026, for native Settings › Kit › Workflows. The Electron Bridge's Workflows page keeps its own TypeScript reading (`editorLanes` over `workspaceOf`).

| Operation | Route | Side | Carries |
| --- | --- | --- | --- |
| `get_workflow_lanes` | `GET /workflows/lanes?workflow=&scope=&manifest_id=` | Fleet answers | `JobLanesView`, with no Job standing in it |

**The same type a Job's lanes ride on**, so one canvas draws both.
`at` is -1, `job` holds only `copy` (the steps, every lifecycle the tab draws, and the rules drawn that some place keeps), which the forms that add a step, a lifecycle or a rule pick from, and every edge is `waiting` with no `waits`.

The reading is `crates/fleet/src/job_lanes/`: `workspace.rs` ports `workspaceOf`, `levels.rs` ports `levels.ts` and the level helpers of `LaneCanvas/model.ts`, and `editor.rs` ports `editorLanes`.
Fleet reads what Bridge's `readPieces` reads: the projects that hold the repository (`list_holding_projects`), then `list_lifecycles` and `list_lifecycle_rules` for it and for each other member Fleet serves.
A member whose pieces do not read is left out; the repository asked about refuses with its own refusal.
A lifecycle merges the states and moves of its pieces at every level, widest first, and lays its columns out over all of them.
A rule is drawn from its piece at the widest level that keeps one, where it lands on a node, belongs to this workflow and has both ends drawn.
A rule that is off is drawn.

### The tabs

`scope` is the tab: `default` (or absent), `workspace:<id>` for a project that holds the repository, or the Manifest id of a repository read with it.
**Each tab reads its own level, as Fleet runs it**: a repository reads its own piece, else the Workspace that sets one, else the default's, and a Workspace reads its own, else the default's.
A state is named by the nearest level that names it, and a state the tab's own piece leaves out is not drawn: what led into it leads to what it led to.
A rule reads as the nearest level that keeps a piece of it, and is drawn on a Workspace's tab where the default, that Workspace or a repository it holds keeps it, and on a repository's tab where a level it reads keeps it.
The columns are the same on every tab, laid out over every level's states.

### The marks

| Field | On | Carries |
| --- | --- | --- |
| `differs` | `LaneNode` of a state, `LaneEdge` | the names of the levels below that differ: a Workspace's project name, a repository's folder name |
| `clash` | `LaneNode` of a state, `LaneEdge` | `Web and Mobile differ`: two Workspaces tie for the repository, so it reads the default's |
| `proposed` | `LaneEdge` | a rule only a keep draft holds |
| `pending` | `LaneView` of a lifecycle, `LaneEdge` | `keep` while a keep draft of it waits on Approve; `removal` is never set by Fleet |

Each is left out when empty.
A state differs at a level that names it otherwise, reads it as other tracker words, leaves it out of its own piece, or adds it.
A rule differs at the level it applies at alone, and at each level below that keeps a piece saying something else.
On the default's tab every level that differs is named; on a Workspace's, the repositories it holds that differ; on a repository's, only that repository.
Only a repository's tab marks a clash: a repository in two Workspaces that set one piece at one place runs neither, and reads the default's.

**The proposed rules are those of open keep drafts** (`list_keep_drafts`) that no repository keeps, read from the text Approve would save.
A lifecycle only a draft holds is drawn as the repository's own.
A workflow change waiting on Approve carries a workflow's text and no rule, so it draws nothing here.
**A pending removal is the client's to draw**: the Electron Bridge remembers the pull request it opened in the window that opened it, and Fleet keeps no record of one.

### Where it departs from the TypeScript

- A proposed rule is drawn only where it belongs to this workflow and both its ends are drawn, as a held rule is.
- A move a left-out state is stepped over by is drawn once, where the TypeScript could draw it twice.
- A step names no level that differs: the pieces carry no step layers, so the Electron Bridge marks none either.

## The lifecycles with no workflow: `get_lifecycle_lanes`

For native Settings › Lifecycles, which draws the Deploy, Job and Pull request lifecycles and the rules that belong to no workflow.

| Operation | Route | Side | Carries |
| --- | --- | --- | --- |
| `get_lifecycle_lanes` | `GET /lifecycles/lanes?scope=&manifest_id=` | Fleet answers | `JobLanesView`, with no workflow lane and no steps |

It answers as `get_workflow_lanes` does, from the same reading, with two differences.
There is no workflow lane, `workflow` is empty and `job.copy.steps` is empty.
**The only rules drawn are those whose `workflow` condition is absent**: a rule that names a workflow is drawn on that workflow's tabs and not here, proposed rules included.
`scope` takes the same levels and refuses another with the same `fleet.no_such_lanes_level`.

| Code | Where |
| --- | --- |
| `fleet.no_such_lanes_level` | a `scope` that is not `default`, a Workspace that holds the repository, or a repository read with it |
| `fleet.no_such_workflow_definition` | a `workflow` this repository does not run |
