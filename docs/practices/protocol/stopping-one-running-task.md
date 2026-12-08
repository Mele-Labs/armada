# One running task stopped from its row: `stop_running`, and `id` and `pid` on `RunningWork`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 30 Nov 2026. `docs/concepts/session.md`, *The ledger*.
**Additive only**: two fields on `RunningWork` (`id`, and `pid`, which is left out where there is none), one command operation and its route, and two types; no event kind.
There is no number to bump: the protocol ID moves with `crates/ipc/src`, the operation files and the route table.
Fleet fills the fields and serves the route; Pocket and the native Bridge read them, and neither presses the stop yet.

| Where | Side | Carries |
| --- | --- | --- |
| `RunningWork.id` | Fleet writes, both clients read | The agent's own id for the work: a subagent's agent id, a background task's id. What `stop_running` names |
| `RunningWork.pid` | Fleet writes, both clients read | The process a background command's shell runs in. Absent for a subagent, and where Fleet found none |
| `stop_running`, `POST /sessions/stop_running`, body `StopRunning` (`session_id`, `id`) | A client asks, Fleet answers `RunningStopped` | Tagged `how`: `ended` with `pid` and `command`, or `asked`. 422 `fleet.running_unknown` for an `id` not running, `fleet.running_unheard` where the agent cannot be told; 409 for an ended Job |

**The turn is never interrupted.** A command Fleet finds a process for is ended as `stop_process` ends one, and what its shell started with it.
A subagent runs inside the agent's process, so only the agent can stop it: Fleet sends one message naming the task's id and what it is, and the agent stops it with its own task tool.
A command whose process Fleet cannot find is asked of the agent the same way.

**The pid is found by the task's output file.** The harness starts the command's shell with `…/tasks/<task>.output` as its standard output, so the process of the Job holding that file, and started by no other that holds it, is the command.
It is read once as the task starts and kept on the ledger row, so a listing runs no `lsof`; the stop reads it again.

**Skew.** The IDs differ, so a client and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream is untouched**, so the back-pressure risk is neither better nor worse: the pid's arrival republishes the Job's record once per background task.
The lifeboat is untouched.
