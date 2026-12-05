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

**Codex's models are not read yet.** `codex exec` lists none, and a bare word after `codex` opens its terminal UI, so Fleet offers the built-in names, `gpt-5-codex` then `gpt-5`, with `read` saying why.
`adapters::ask_codex_models` is where a way to ask goes once one is measured.

A Job moved to a repository, and a Job's successor, keep the harness.
A fork does not: it copies the agent CLI's conversation, so it runs on the machine's own.
A Job moved to another Mac starts on that Mac's own.
Bridge-native sends the Job's harness back with each tune and draws no picker yet.
