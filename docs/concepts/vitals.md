# Vitals

**What it is:** The machine as Fleet reads it every few seconds, kept for a day, beside every limit that holds it back.
Any Job or the owner may change a limit, live, and every change is logged with who, when, from and to, with Undo.

---

**Kind:** Concept.

**Built:** the reading, the store, the wire and `change_limit`.
The native page is drawn on fixtures in `crates/bridge-native/src/vitals/`, and its seam to Fleet is `wire.rs` there.
The wire is `docs/practices/protocol.md`, *The Vitals page*.

## Why it exists

On 28 Nov 2026 Checks stalled for an hour behind a load limit, then seven started at once into a machine already short of memory.
Nothing showed which limit held them, what the machine read against it, or who had last changed it.
The owner's words: every load knob is a setting he or an agent can tweak, live; the graphs keep 24 hours, in the store; any Job may change a limit, and every change is logged with Undo.

## A reading

`fleet::vitals` takes one every `timeouts.resourcePollSeconds`, five seconds as shipped, read again after each one.
It is taken off the async workers, and each figure the machine would not give is left out, never a zero.

| Figure | Read from |
|---|---|
| Load over 1, 5 and 15 minutes, memory pressure | `checks_runner::machine_reading`, the reading the Check gate takes |
| Cores busy | The `%cpu` column of one `ps`, summed |
| Memory in use, compressed, swap used and total | `adapters::machine_vitals::memory`: `hw.memsize`, `vm.swapusage` and `vm_stat` |
| Disk free | The volume of the first repository Fleet serves, where its slots are |
| Fleet's own CPU | Fleet's row of the same `ps`, its CPU time since the reading before |
| Check slots in use | The machine's slot files some process holds locked, `checks_runner::CheckSlots::standing` |
| Checks waiting, longest wait | Each waiting ask's `waiting-` file in the same directory, and the asks in Fleet's own line |
| Compiler tokens in use, pool | The pool's size less the tokens waiting in its fifo, read without taking one |
| Drones working | Agents with a turn running |
| Compile CPU by who started it | Every compiler's CPU time since the reading before, put to who started it |
| CPU, memory and work by Job | Every row of the same `ps`, its `%cpu` and `rss`, put to a Job, Fleet or other apps |

**Memory in use is what Activity Monitor calls used**: apps' own pages, wired pages and what the compressor occupies.

**Compile CPU is put to the nearest starter up a compile's ancestry**: an `armada check`, Fleet itself, rust-analyzer, or anything else.
A compile under an agent's keeper stops at the keeper, so an agent's own `cargo` is counted as bare cargo and not as Fleet's, though Fleet started the agent.
A compile `sccache`'s server runs is walked up from the client that asked for it, the `sccache` process with the same crate name and `-C metadata` on its line, so it is put to that client's starter, Job and work; one no client asks for is bare cargo.
A compile that started and ended between two readings is not seen: under `sccache` its time goes to the server when it ends, which no starter owns.
The By Job tile is where that compile is put to its Job.

## By Job

**Every process is put to the nearest process up its ancestry that names a Job**, itself first; else to Fleet, where the walk reaches Fleet's own process; else to other apps.
So the Jobs, Fleet and other apps add up to the cores busy.

| Names a Job | How Fleet knows |
|---|---|
| Its agent's keeper | The socket on its line: `<job id>.sock` for an agent's, the Job's hash for a terminal's |
| Its agent, and each walk of it open | The pids Fleet holds for them |
| A Check bay car | `ARMADA_CHECK_FOR`, which the car's Commands carry, read off the process's environment |
| A walk build | `ARMADA_SESSION` beside `ARMADA_FLEETS_BUILD`, which every walk build and play carries |

Only what Fleet started is read for its environment, once a process, and only a live Job is named.
A pre-PR Check Fleet runs for a Job carries no Job yet, and is counted as Fleet's.

Each share is cores, the summed `%cpu` as the cores busy are, and resident memory, the summed `rss`; a page two processes share is counted in each, so the memory column adds up to more than the Memory tile's in use.
**What a Job is doing** is the work its processes put the most CPU into, a work with a process up and no CPU counting, so a build held in its turn still says so:

| Doing | Its processes |
|---|---|
| cargo check | A compiler whose nearest `cargo` checks, lints or documents |
| cargo build | A compiler whose nearest `cargo` builds, runs or installs |
| Tests | A compiler under `cargo test` or nextest, a test binary under a `target` folder, nextest itself |
| Walk build | Anything under a walk build Fleet runs for it |
| Agent | None of those, while its agent's turn runs |

It is blank while the Job waits and builds nothing.
The shares ride on each reading as `by_job`, a Job's title as it stood, so the graph keeps a day and is thinned as the rest are.

**The count is timed and has a budget** (the owner, 4 Dec 2026).
Each reading records how long the per-Job pass took, whole milliseconds on a monotonic clock, as `by_job_ms`: the process-to-Job lookup and the shares together.
The pass runs in the blocking task that reads the machine, so the reading on the async worker only copies its result.
A pass that takes longer than `BY_JOB_BUDGET_MS`, 50 ms in `crates/fleet/src/vitals.rs`, is not cut off.
Its result is dropped: the reading keeps no shares, says `by_job_skipped`, and the next reading counts again.
What Fleet learned of each process's environment is kept either way, so a slow pass leaves the next one less to read.
The tile's header tooltip says `Counted in N ms` for the newest reading.
Where the newest reading was skipped, the rows and the graph stand on the last reading that was counted, and a muted chip beside the name says `Skipped: took N ms`.

**A Job keeps its colour while the page is open**: the first chart hue no Job in the span holds, the first time the page sees it.

## Kept a day

Each reading is one row of the store's `vitals_readings`, and a row a day older than the newest is dropped as it is written.
`get_vitals` answers a span of 15 minutes, an hour, 6 hours or a day, thinned on a long span to one reading a minute or one in five, so a day weighs about what an hour does.
`summary=true` answers the newest reading and the gate alone, which is what a project's first mate reads unless it asks for more: a span's every reading weighs more than an agent's answer may.
Each reading is also told as `vitals.changed`.

## The limits

The page draws sixteen settings, each a whole number, each live:

| Tile | Settings |
|---|---|
| Load | `limits.loadLimit`, `limits.loadWindow` |
| Memory | `limits.memorySparePercent`, `limits.memoryPressureLevel` |
| Checks | `limits.checksAtOnce`, `limits.checksWhileShort`, `limits.checkStartSpacingSeconds` |
| Compiler | `limits.compilerCoresKeptBack` |
| Drones | `limits.dronesAtOnce` |
| Disk | `limits.diskFloorGib`, `limits.diskReclaimFloorGib` |
| The rest | `limits.queueRequeuesPerCommit`, `limits.slotBuildTrimAfterDays`, `limits.slotBuildCeilingGib`, `timeouts.buildSweepSeconds`, `timeouts.resourcePollSeconds` |

`get_vitals` lists each as `get_settings` does, so `default` is what ships and `saved` what settings.json holds.
It also says why the Check gate holds Checks now, memory or load, read off the newest reading against the limits in force.

**Three were read only at start until the page made them live**: the sweep reads the trim age, the build output ceiling and its own interval at each minute's look.
**The cores kept from the compiler were a constant**, `HEADROOM`; a save now resizes the pool at once, and a smaller pool takes back what is free and the rest as builds return it.
**Fleet's fetch of the whole of origin reads the gate's load limit**, in its window, and never waits where the limit is off, as it is shipped.

## Changing a limit

`change_limit` sets one of the sixteen, or undoes a logged change by its id, putting its key back to what it changed from.
**An Undo of a change made over what ships drops the key from settings.json**, so the shipped value is in force again and follows a later default; one made over a saved value writes that value back.
It writes settings.json as `save_settings` does, so a value out of range is refused and nothing is written or logged.

| Called | Logged as |
|---|---|
| Through a Job's door | That Job, with its title as it stood |
| Through a door Fleet cannot place | An agent |
| Through no door | The owner, from Bridge |

**Any Job may call it**: the owner's decision of 28 Nov 2026, since every change is logged and he can undo it.
The keys are the machine's load knobs only, and none names a program Fleet starts, which is why `save_settings` stays a Job on your words'.
An Undo is itself a change in the log, and marks the change it undid.
