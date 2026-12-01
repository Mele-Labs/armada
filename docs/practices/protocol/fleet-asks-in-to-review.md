# Fleet's own asks in To review: `answer_fleet_ask`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 1 Dec 2026. Three things Fleet asks the person itself, of a repository and in no Job: a red main nobody is on, a disk under the hold, and a new pull request whose project names review tools.
Each is a row of To review, beside every Job's asks.
**Additive to `list_to_review`**: one field on `ToReview`, one operation, its route, one event kind and one `WaitingSource`.
There is no number to bump: the protocol ID moves with `crates/ipc/src`, the operation files and the route table.

| Where | Side | Carries |
| --- | --- | --- |
| `ToReview.fleet[]` | Fleet writes | Each `FleetAsk` that stands and is not answered, oldest first, in no group. Left out where there are none |
| `FleetAsk` | Fleet writes | `{ kind, row, why?, manifest, project? }`: what it asks, the row as a Job's question row is drawn, what Fleet read, the repository by Manifest id, and the project asked, else the first holding the repository |
| `FleetAskKind` | Fleet writes | `red_main`, `short_disk` or `new_pull_request` |
| `NeedsYouRow` of a `FleetAsk` | Fleet writes | `id` the ask's key, `source` `fleet_ask`, `text` `Main is red`, `The disk is short` or `New pull request #<number>`, `act` `answer { options, other: false }`, `dismiss` `none` |
| `WaitingSource::FleetAsk` | Fleet writes | `fleet_ask`. Never in a Job's `waiting_for`; `answer_waiting` refuses it with `fleet.session_waiting_empty` |
| `answer_fleet_ask`, `POST /sessions/fleet_asks/answer` (`agent_access = "No"`) | Bridge and Pocket send | `AnswerFleetAsk { id, choice }`; Fleet answers `FleetAskAnswered { started? }`, the Job `Start a fix` started |
| `fleet_asks.changed` | Fleet sends | Its kind alone, after a row is raised, answered or closed. A client reads `list_to_review` again |
| Phone Gateway `/api/live` | Gateway sends | `{ change: "to_review" }` for `fleet_asks.changed` |
| Phone Gateway `/api/sessions/fleet_asks/answer` | Pocket sends | Forwarded as it is; a row of a project he does not share is answered as one that does not stand |

**Why a field beside the groups, and not an item in one.** A `ToReviewItem` is a Job's: its `job`, sub project and features, and an `answer` that names an operation on that Job.
A row of Fleet's has none of them, so making `job` optional would have put a check on every client's every use of it.
A client draws `fleet` with the row it already draws for a Job's question, and sends each pick to the one operation.

**The choices and what each does** are in `crates/ipc/operations/answer_fleet_ask.toml`, and when each kind is due in `crates/fleet/src/due_asks.rs`.
**What was raised and settled is kept** in the store table `fleet_asks`, added by `20261201T1200Z-fleet_asks.table.sql`, so a restart asks nothing twice. A key stands once.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
Were a pair to meet anyway, an older client ignores `fleet` and the event it does not know.
**The event stream.** `fleet_asks.changed` is rare: a red, a shortage or a new pull request, and his pick.
Nothing here adds to what the WebSocket sink carries beyond it, so the unbounded sink is no better and no worse.
