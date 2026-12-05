# A review run stopped: `stop_review_run` and `stopped`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 4 Dec 2026. `docs/concepts/pull-review.md`, *Agent runs*.
One command operation and its route, its body `StopReviewRun`, and a fifth value of `ReviewRunState`, `stopped`.
There is no number to bump: the protocol ID moves with `crates/ipc/src`, the operation file and the route table.
Fleet serves the route; the native Bridge presses it from a tool's row in the pull request panel's Review tab.

| Where | Side | Carries |
| --- | --- | --- |
| `stop_review_run`, `POST /review_stops/:repository`, body `StopReviewRun` (`number`, `kind`, `name`) | Bridge asks, Fleet answers `ReviewRun` | The run as it ended. 422 `fleet.review_run_unknown` where no run of that kind and name was ever kept |
| `ReviewRunState::Stopped` | Fleet writes, both clients read | A person stopped the run. No `result` and no `failed` |

**`stopped` is a state of its own, not `failed` with a reason.**
A failed run is drawn red and raises a toast, and a stop is his own press: nothing went wrong.
A rule's check set counts a stopped tool as failed, saying it was stopped, since the tool gave the Job no answer.

**The run's own task ends it.** The stop sets a flag the task holds.
A queued run gives up between asks for a bay, never during one, so no lease is half taken.
A running run's model call is ended with its process, as a stopped Job call is.
The task then gives the bay back, keeps the run `stopped` and sends `review_run.changed`, as every run's end does.
The route waits up to five seconds for that and answers the run as it ended.
A run that ended before the press is answered as it stands.

**Skew.** The IDs differ, so a client and a Fleet either side of this change refuse one another and the lifeboat serves.
A reader matching on `ReviewRunState` has a fifth arm: the native Bridge draws a stopped tool as one never run, and raises no toast.
**The event stream is untouched**: a stopped run sends one event where it would have sent its end.
The lifeboat is untouched.
