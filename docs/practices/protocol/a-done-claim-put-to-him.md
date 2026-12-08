# A done claim put to him: `WaitingItem.done`, `DoneClaim` and Yes or No

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 1 Dec 2026. `docs/concepts/session/waiting-on-the-person.md`, *A job says it has nothing left to work on*.
**Additive on the wire**: one optional field on `WaitingItem`, three types, and options on the `done` item.
**Breaking for the agent**: `all_done` is no longer refused for `fleet.later_open`, `fleet.picture_owed`, `fleet.feature_sections_owed`, `fleet.lifecycles_in_flight`, `fleet.gate_tasks_open` or `fleet.gate_merge_unopened`, and is no longer held at an open gate.
There is no number to bump: the protocol ID moves with `crates/ipc/src`.
Types live in `crates/ipc/src/done_claims.rs` and `apps/pocket/src/wire/done-claims.ts`.

| Where | Side | Carries |
| --- | --- | --- |
| `WaitingSource::Done`, id `done:<since>` | Fleet raises it on the Job's `waiting_for`, or the Job above's | Options `Yes` (0) and `No` (1), each with a line saying what it does |
| `WaitingItem.done`, a `DoneClaim` | Fleet | `goal`, the plan's headline or else the Job's title; `open`, the rows; `retro`, where the claim's retro stands. Present on a `done` item only |
| `OpenFact` | Fleet | `kind`; `text`, the thing in a line; `state`, where it stands, absent where it has none |
| `OpenFactKind` | Fleet | `later`, `pull_request`, `watch`, `job`, `ticket`, `deploy`, `other`, `gate`, `feature_sections` or `picture` |
| `ClaimRetro` | Fleet | `pending`, `written` or `failed`. Absent on a claim made before this change |
| `answer_waiting` choice 0 | Bridge sends | Ends the Job as `close_session` does. With a pull request of the Job still open, the item goes and the Job ends once none is. Refused 409 for Autopilot's answer in his place |
| `answer_waiting` choice 1, or words alone | Bridge sends | A message to the Job: `No: the goal is not met yet.` and his words. It takes the claim back |
| `list_to_review` | Fleet | A `done` item carrying `done` is answered with `answer_waiting`; one without is dismissed as before |

**Rows are read again on every read**, so one the Job settles goes from the card.
**The retro is written once the claim's turn ends**, asking the agent with a `retro_note` notice that leaves the claim standing; `SessionChanged` carries each move of `retro`.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event: the Job's `SessionChanged` carries the card.
