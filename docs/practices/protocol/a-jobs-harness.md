# A Job's harness

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

**A Job picks the agent CLI it runs on, as it picks its model and effort.** Before this, `harness.agent` chose it for the whole machine.
It is now the default, and only a Job that names no harness runs on it.
Every field is additive and optional, so a Bridge that sends none gets what it got before.
Since 5 Dec 2026.

| Field | On | Says |
| --- | --- | --- |
| `harness` | `StartSession` | The agent CLI the Job runs on, by the name `runs_on` gives it. Absent or blank is `harness.agent` |
| `harness` | `TuneSession` | The same, sent with every tune. **Absent moves the Job back to the machine's own**, as an absent model does, so a tune echoes `hosted.harness` unless the person picked another |
| `harness` | `HostedFacts` | The person's pick, as kept. Absent where he picked none |
| `runs_on` | `ModelChoices` | Each harness a Job may name, the machine's own first: `name`, `installed`, `default`, its `models` and whether they were `read` |

**Refused before anything is made.** A start or a tune naming a harness Fleet does not know is refused 422 `fleet.session_harness_unknown`, and one this machine has not installed 422 `fleet.session_harness_not_installed`.
The message names the harness and says to install it or pick another.
A Job whose harness was uninstalled after it started is not started again: the message that would have started it gets the same sentence back.

**A switch is a fresh start.** Neither CLI resumes the other's conversation, so a tune to another harness ends the process once its turn is over.
The next message starts a new process on the new harness, and that process is not resumed.
It is told where the Job ran and handed the Job's handoff (`handoff_of`): its title, slot, branch, pull requests and the last of its thread.
The ledger's `harness` moves to the new one, and the change is kept as a restart of kind `harness`, its detail `<old> to <new>`.
A switch back to the agent CLI first sets its old transcript aside (`<id>.jsonl.set-aside`), since it refuses a new conversation under an id it holds one for.

**A model is one harness's.** A Job's model goes to its process only where that harness takes it.
Otherwise the agent CLI gets the Session model, and Codex gets no `--model` and runs on its own default.
Switching off a model on the Models page moves no Job that is on Codex.

**Codex's own models are not read.** `codex exec` lists none, and a bare word after `codex` opens its terminal UI, so Fleet offers the built-in names, `gpt-5-codex` then `gpt-5`, with `read` saying why.
`adapters::ask_codex_models` is where a way to ask goes once one is measured.
Signed in through a proxy, Codex's models are the proxy's own list, read from its `/v1/models`: [a harness installed and signed in](a-harness-installed-and-signed-in.md).

A hosted Codex Job keeps a single App Server connection for the life of its keeper.
The keeper stores the thread ID so a replacement process can resume it.
Codex can start another turn on an active goal without an incoming prompt.
Fleet reports that turn and keeps queued messages for their own prompted turns.

A Job moved to a repository, and a Job's successor, keep the harness.
A fork does not: it copies the agent CLI's conversation, so it runs on the machine's own.
A Job moved to another Mac starts on that Mac's own.
Bridge-native sends the Job's harness back with each tune and draws no picker yet.

## Reviews and the Judge on another harness

**A review run and a Judge press can be asked of either harness**, so work one agent wrote can be read by the other.
`StartReviewRun` has two more optional fields, `harness` and `model`, by the names `runs_on` gives.
Absent, a run takes its tool's front matter, then its project's `values.review_harness`, then `models.reviewHarness`, and `models.review`.
A repository in two projects that name different agents takes `models.reviewHarness`.
A Judge press takes `models.judgeHarness`, and has no field of its own yet.

| Field | On | Says |
| --- | --- | --- |
| `harness` | `StartReviewRun` | The agent this run is asked on. Absent is the tool's, else the project's, else `models.reviewHarness` |
| `review_harness` | `ValuesSet` | The agent a project's review runs are asked on. A project's alone: Kit's values refuse it, 422 `fleet.project_values_refused`, as they do a name Fleet does not know |
| `model` | `StartReviewRun` | The model it is asked on. A model of the agent CLI's is not given to Codex, which runs on its first |

A run naming either runs again, whatever is kept.
A harness Fleet does not know is refused 422 `fleet.review_harness_unknown`, and one this machine has not installed 422 `fleet.review_harness_not_installed`, before a bay is leased.
On Codex the call is `codex exec --json --sandbox read-only` in the bay, with the question on stdin.
Signed in through a proxy, the call goes through it as a Job's turns do: [a harness installed and signed in](a-harness-installed-and-signed-in.md).
It has no `--restricted`, so it can read the whole disk, and no refusal of `.armada/` and no turn cap, where the agent CLI has all three.
That is read from Codex's documentation and not measured. Codex is not installed where it was written.

## A Job an agent starts, on a harness

Since 6 Dec 2026. `start_another_session` could not name an agent CLI, so a Job's agent always started its Jobs on the machine's own.
**Three optional fields join `StartAnotherSession` and `StartAnotherSessions`**, at the top and on each entry of `jobs`: `harness`, `model` and `effort`, with the meaning and the refusals `StartSession`'s have.
No operation, route, event kind or error code moves.
The protocol ID moves with `crates/ipc/src` and the operation file, and there is no number to take.
The agent sends them and Bridge never does, so Bridge's half is nothing, and Pocket's generated types do not carry the type.

| Field | Side | Says |
| --- | --- | --- |
| `harness` | Agent sends | The agent CLI the new Job runs on, by a name `runs_on` gives. Absent is the machine's own. Refused 422 `fleet.session_harness_unknown` or `fleet.session_harness_not_installed`, by the check `start_session` makes, before anything is made |
| `model` | Agent sends | The model it runs on. Absent is the machine's own default. It stands over the proposer's reading of the brief |
| `effort` | Agent sends | The effort it runs at. Absent is the CLI's own |

**The harness is checked before the start goes to a first mate**, so the Job that asked is refused at once and not told later that starting it was refused.
The fields ride on the start a first mate holds, so one it allows, or one that lapses, begins on them.
**A batch refuses each Job as a call of its own would**, and a refused one leaves the others started.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
The event stream is neither better nor worse: a Job started on Codex publishes what any Job does.
The unbounded sink and the missing resync message are untouched.
