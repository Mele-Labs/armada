# Pausing a Job

**Part of:** [Job](../session.md).

**A pause gives the slot back and keeps the Job.** `pause_session` (`POST /sessions/pause`, 23.92) ends the running turn as `stop_session` does, commits what is in the Job's slot to the branch the checkout is on as a `WIP:` commit (nothing is pushed; a checkout on no branch or on the base gets a `kept/` branch), and frees the slot for the pool.
The row stays live in the list and carries `hosted.paused` (`at`, `resuming`).
It is not a state: `state` is `live` and `hosted.turn` is `idle`.
The ledger's `slot` row is given back and its `branch` row stays, since the Job still owns the branch.
It is the Job pause (`job.md`, *Pausing a Job*) for a Job, and it reuses the same park.
**A Job that holds no slot is paused too.**
It has nothing to park, so only the slot steps are skipped: its Checks and turn are stopped, a wait in the line is called off, its watches wait, and the marker is kept.
A resume then leases a fresh slot and carries on as for any pause.

**A resume takes a slot at the branch tip.** `resume_session` (`POST /sessions/resume`) leases the branch into a free slot and clears the marker.
It is the person's press, and the press of the Job that started this one through `command_started_jobs` (*A Job that started Jobs*): `agent_access` is `No`, so a Job on your words cannot call it, and a Job reaches no child but its own.
Once the Job holds its slot again it carries on (below).
**It never forces another holder out**: where every slot is held, or Jobs already wait, the Job joins the repository's line and the row reads `hosted.paused.resuming` until the first slot to free is leased to it.
A pause while it waits calls the wait off.

**Only a person's Resume lifts a pause, or the wait that made it (below), and nothing else wakes the Job.** Its process is not started by any message, its lease is not taken by any call, and Fleet's notices answer "not told" so the watch, limit, pull request and batched notices ask again after Resume.
A person's message is written to the thread at once and kept, in the order they came, in the table the start card keeps its own turns in (`held_later_turns`).
**Another Job's message is refused**, its parent's included (`a-job-fleet-hosts.md`), and **no clash is told about a paused Job or to one** (`../fleet.md`, *Write clashes* and *Claims a Job holds*): its Resume checks its writes again as if it were new.
Decided by the owner, 3 Dec 2026.
A message may land while the Resume waits for a slot; it is kept the same way.
**When the Job holds its slot again, at the Resume or when the line grants one,** the kept turns go as its next turns.
With none kept, Fleet tells it "You were paused and have been resumed. Carry on with what you were doing."
A paused Job raises no item or call on Needs you and stands idle; what it still owes comes back after Resume.

**A pause halts the Job's work, not only its agent.** Before the turn is ended and the slot parked, each Check the Job has running is stopped as a person's force stop stops it (`SessionCheckStop::Force`, heard by the run's `armada check` at its next chunk), and the pause waits up to three seconds for each to end; one that does not answer ends failed with "the Job was paused".
Its watches stay live but wait: none starts a run while the Job is paused, a command one has running is ended, and a reading that lands after the pause is dropped.
They run again on the first sweep after Resume, so none reads the main checkout for a parked branch.
A watch's notice waits like any Fleet notice and is asked again after Resume.
A watch's give-up time still runs while it waits.

| Refused | Code |
|---|---|
| Ended | 409 `fleet.session_not_pausable` |
| Paused already | 409 `fleet.session_already_paused` |
| Not paused (resume) | 409 `fleet.session_not_paused` |
| The pool or git will not park the work or seat the branch | 409 `fleet.session_pause_refused` |
| A terminal Job | 422 `fleet.session_command_refused` |

**What it does not do.** Only the slot the ledger records for the Job is parked; one a subagent of the Job leased stays held.
The marker is kept in `hosted_sessions` (`paused_at`, `paused_resuming`), so it survives a Fleet restart; a restart forgets the line, and the Job's next message joins it again.

## A wait on another Job

**A live Job can wait on another Job** (`wait_on_job`, `POST /sessions/wait_on`): until it ends, pushes a pull request, lands one, or finishes a group or task of its plan.
The conditions are a start-after wait's (*A Job that waits on another*), read by the same watcher against what Fleet observes, so nothing trusts the agent.
The person sets one from the Job's row, and a Job sets one on itself.
The record carries it as `live_wait`, with Fleet's sentence for it in `said`.
`clear_wait` drops it.

**The pause waits for the turn to end.** A Job between turns is paused at once; one mid-turn is paused where its turn ends with nothing it started still running, as a move to another Mac waits.
The pause is the one above, and the wait keeps its marker as a snooze does (`live_waits.paused_at`).
**When the condition holds, the wait is dropped and Fleet resumes the Job, but only while its pause is still the wait's**, and tells it why.
A Job the person paused, before or during the wait, stays paused for his Resume.
**His Resume drops the wait**, since his act outranks it, and Clear resumes a Job the wait paused.
A Job snoozed while the wait held it hands the pause to the snooze, which resumes it when it wakes.
Where the Job waited on ends with the condition unmet, the wait is dropped and the Job stays as it is.
Its thread says so in words that wake it, as its own work failing; a paused Job stays paused and keeps them for his Resume (owner, 10 Dec 2026).

**Refused with nothing changed:** a wait that closes a loop, where the Job waited on already waits on this one through any chain of live or start-after waits (409 `fleet.wait_loop`); one set while a walk of the Job is open (409 `fleet.wait_walked`); one whose condition holds already or whose Job has ended (409 `fleet.wait_over`); and a Job waiting on itself (422 `fleet.wait_on_itself`).
**A walk opened after the wait was set holds the pause**: a turn that ends with the walk open leaves the Job running (`standing` `held_for_walk`), and the first turn to end after the walk ends pauses it.
A hand on moves a live wait as it moves a start-after one, both the waits on the Job and the Job's own.
