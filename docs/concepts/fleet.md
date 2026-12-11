# Fleet

**What it is:** The Rust daemon that hosts Jobs, leases worktree slots, keeps the merge line and reads the forge.
Everything else reports; Fleet decides. launchd-supervised, api in-process, no engineer-facing surface of its own.

---

**Kind:** Process.

Formalizes Fleet — the Rust daemon that hosts the Jobs working in a repository and keeps what surrounds them. Companion to the main Armada brief.

## What it is

The execution engine underlying everything else in Armada. Fleet hosts Jobs, leases the slots they write in, runs Checks, reads pull requests and main, and writes the ledger (see [Job](session.md)).

Fleet has **no engineer-facing surface** beyond Doctor's module status.
It is pure infrastructure; you never "go to Fleet" the way you go to the Cockpit.
Its behaviour is specified across nearly every other concept document — what this document owns is the daemon lifecycle, and a map of where the rest lives.

## Daemon lifecycle

Every number below was measured on macOS 27.0 / 26A5406e, launchd 7.0.0.

**Fleet and the API are one process.** `api` runs in-process with `fleet`; there is no second daemon.
Doctor stays readable when Fleet dies through `armada doctor --json`, a short-lived probe process Bridge spawns.

- **Startup.** Bridge bootstraps a **launchd job**, plist kept at `~/Library/Application Support/Armada/` — deliberately **outside** `~/Library/LaunchAgents`. launchd only auto-loads from the LaunchAgents directories, so a plist elsewhere is never seen at login: **"does not start at boot" becomes structural rather than configured off**.
  `KeepAlive={SuccessfulExit:false}`, `ThrottleInterval` 2, mode 644. launchd parents Fleet to PID 1 at spawn.
  `SoftResourceLimits` gives it 10240 open files, macOS's `OPEN_MAX`: launchd's own soft limit is 256, and every Check, build and sccache server Fleet starts inherits Fleet's.
- **Logs.** launchd opens `StandardOutPath` itself and cannot rotate it: on 10 Dec 2026 the native Bridge's log was 4.3 GB, and the Classic Bridge's, which nothing writes now, 2 GB.
  So each job's plist also names its log file in `ARMADA_LOG_FILE`, and the process caps it (`crates/log-file`): every 5 seconds it looks, and past 50 MB the file becomes `<name>.log.1`, an older one `.2`, the oldest is dropped and a fresh file is put under standard output and error.
  Three files at most, 150 MB; the numbers are `MAX_BYTES` and `KEPT_FILES` there and nowhere else.
  A process started with no `ARMADA_LOG_FILE`, by hand or by `scripts/dev`, writes where it was pointed.
- **Quitting the app.** Does **not** kill Fleet. Jobs keep running, independent of Bridge, because Fleet is not Bridge's descendant.
- **Bridge stops without a quit, by a crash or a kill.** launchd reopens it.
  `scripts/restart` runs it through `scripts/bridge-launch`, under `KeepAlive={SuccessfulExit:false}` and `ThrottleInterval` 10.
  The launcher exits 1 unless Bridge left the mark it writes for a quit the person meant, because a Bridge ended by a signal has no exit status to read.
  A `SIGTERM` is a kill: Bridge ended by one leaves no mark, so launchd reopens it.
  Three exits within a minute of opening, in a row, and it stays down.
- **Reopening Bridge.** **Reconnects** to the running Fleet rather than spawning a duplicate.
  Bootstrapping is per-login-session, so Bridge bootstraps every login, idempotently — with a `launchctl print` pre-check, because bootstrapping an already-loaded job and bootstrapping a world-writable plist fail with the **identical** error, `Bootstrap failed: 5: Input/output error`.
- **Fleet crashes — signal or non-zero exit.** launchd restarts it automatically.
  Doctor's row flips fail → pass with no user action.
  **There is no cap and no backoff curve** — a flat `ThrottleInterval`, forever.
- **Fleet is wedged — alive, not answering.** `launchctl kickstart -k gui/$UID/com.armada.fleet`.
  **26 ms** to a new PID.
  This is what the "Restart Fleet" button does, and it means **skip the throttle wait**, not *recover*.
- **Fleet exits 0 deliberately.** launchd leaves it down by design. Kickstarting just makes it exit 0 again. Doctor must show the **reason**, not a restart button.
- **On any restart.** Reconciles against what is live, for every repository it serves.
  The servers a Fleet left running are taken first: each whose checkout is still there is held again as it was, with its ports, and any other is ended so the ports it held are free.
  A hosted Job's agent survived in its keeper and is reattached ([Job](session.md), *What a restart does to a job*).
  A Job with a turn open and no keeper starts again, once, after reconciliation.
  A slot still held by a Job that ended is parked.
  A Scout does not outlive the Fleet reading it.
- **While it reconciles.** The listener serves first and reconciliation runs in a task of its own.
  Health and every read answer at once.
  A command waits until reconciliation finishes, and the turn loop starts after it.
  A stop during it ends the task where it stands, as a crash would, and the next boot repairs what was left.
- **Uninstall.** Must `launchctl bootout`, not merely delete the plist. A loaded job survives deletion of its own plist — verified.

Two plist keys do not mean what they read.
**`RunAtLoad=false` is a lie in the presence of `KeepAlive`** — both `true` and `{SuccessfulExit:false}` started the job the moment it was bootstrapped.
**`Crashed:true` means signal-terminated, not failed** — `exit 1` left the job down, and a Rust panic exits 101.

### Two design constraints that follow, not preferences

**Fleet must `exit 0` on a permanent refusal.** A schema newer than the binary, an unparseable Machine config file — anything that will fail identically on the next attempt.
Why: `KeepAlive={SuccessfulExit:false}` is what makes this work, and without it launchd crash-loops Fleet every `ThrottleInterval` until a human notices.

The Configuration setting *Fleet self-restart attempt limit/backoff* describes a cap and a backoff curve launchd does not offer, and is **not implementable as written** (see Open questions).

**Every agent Fleet starts is spawned with `setsid`.** launchd signals a job's whole process tree, so an agent spawned as a plain child of Fleet is **killed every time Fleet restarts** — measured, at both `kickstart -k` and `bootout`; a `setsid` child survived both.
Silently, mid-turn, burning tokens against a real repo.
A hosted Job's keeper is such a child, which is how its agent outlives a restart.

`setsid` buys protection against exactly one thing, a group-directed signal.
Fleet itself needs none, since launchd parents it to PID 1 at birth and PID-1-parented children are immune. macOS ships no `/usr/bin/setsid`, so this is a `libc::setsid()` call in `Command::pre_exec`.

**These two ship together.** Detaching agents is what makes restart safe, and it is also why a Job's agent is still alive when Fleet comes back and has to be reattached.

### Process groups and cleanup

**Whoever spawns, owns.** `checks-runner` holds the groups it spawns during a Check run; Fleet holds the ones it spawns during the startup sweep, when no Check is running and no runner is involved.
Why: the thing that started a process is the only thing that can be sure it is the one to stop it.

Neither reaches into the other, so make-a-group and kill-a-group is a utility both use rather than a service one owns.

#### `checks-runner` takes no live handle

**`checks-runner` takes injected data, never a live handle into Fleet.** It is a separate crate precisely for that, and a group handle is a live handle wearing a different name, so Fleet does not spawn on its behalf.
Why: that coupling is what made v1's runner unportable.

#### The group id is persisted

**The group id is persisted**, alongside the port claim.
A live handle cannot be the only record: if `checks-runner` dies with children still running, the group outlives its owner and nothing holds it.
With the id stored, Fleet's restart reconciliation can kill an orphaned group in the pass it already runs.

If Fleet stays up while `checks-runner` dies, nothing sweeps until the next restart. Whether that sweep runs at start, on a timer, or both is open (see Open questions).

#### Where the platform difference belongs

Process-group semantics differ across platforms, and where that difference belongs is tracked in `../contracts/adapters.md`.

## Repositories

**One Fleet serves many repositories.** A person adds each by folder, or clones one from a URL into a folder they pick, and the repository picker at the top of the Cockpit's left column switches between All repositories and their Manifests.
The rejected alternative was one Fleet per repository, which would have put a store and a listener per project in front of a person who wanted one.

> **Rule.** Two served repositories never declare the same Manifest id, and a folder already served is refused.
> Why: the id is how a Job, a record and a route name the repository, so a second holder would make that name ambiguous.

**Fleet starts with none.** A fresh install has nothing set up, so `armada serve` starts, binds and serves an empty list, and the first repository is added from Bridge ([Cockpit](cockpit.md), *With no repository*).
The working directory is not a repository by default; a folder given to `armada serve` is added as `add_repository` would add it, and refused before the bind if it will not read.
A route that needs a repository refuses plainly while none is served, and reconciliation and the agent door have nothing to act on.
`armada check` and `armada run` are about the repository a person stands in, and still read it from there.

> **Rule.** Every change to the list is published as `repositories.changed`, carrying the list whole.
> Why: a repository added in one window, or a clone that lands after its dialog closed, has to reach every open Bridge, and a delta would be a second shape to keep in step with `list_repositories`.

**A folder with no Manifest is served, for Scan to read, and a Job can start there.** It has neither an `armada.yml` nor a Kit copy, lists as a repository and not as a Manifest, and gains its Manifest when Write puts an `armada.yml` at its root or Kit keeps one for it.
Until then Fleet hosts it under an implicit Manifest: an id made of the folder's name and a digest of its path, no Check, no Command, and the default pool of eight (`setup.worktrees` unstated).
`list_repositories` carries that id as `implicit_id`, a Job started there carries it as its `manifest_id`, it leases a slot at its first write like any other, and it keeps naming the repository after an `armada.yml` is written.
Nothing gates on a Check it has not got.
The base is `main`, `master` or the remote's default, else the branch the repository is on.
A repository with no remote needs none: a lease fetches only where `origin` exists, and cuts from the local base.
**A folder in no git repository at all is started as one**: `git init` on `main` with a first commit of the folder's current files, less what its own `.gitignore` leaves out, so a slot has them (an empty folder gets an empty commit), and `.armada/` left out of its status.
Armada writes no `.gitignore` of its own.
A subfolder of a repository is still refused in one sentence naming it once and saying to choose the repository's root or clone it; git's own message goes to Fleet's log.
**`create_project` makes a new one**: a folder under a parent a person picked, refused if it exists and is not empty, started the same way and served.

**Each repository keeps its own Manifest, workflows, records, worktrees and checkout runs.** A route acting on one names it — `?manifest_id=` where it has a Manifest, `?repository=` on Scan and its proposals — and an absent name is the first added that has a Manifest, or for Scan the first added.

**Restart and adding reconcile the same way.** Fleet remembers every repository it serves and serves them again on restart before reconciling.
A remembered folder that is gone is said and stays remembered.

**Each repository's main checkout is held apart.** A Verify is kept per repository, so each run sheet shows its own, and one underway refuses runs in that checkout only; two repositories Verify at once.
A server names the repository it runs in, by its Manifest id.

**What stays Fleet-wide:** the concurrency cap and headroom, the store, and the listener.

## Limits

### Concurrency cap

**The configurable concurrency cap bounds the width of a build**: `checks_runner::CheckWidth` is read off it.
It is a Machine setting, changed from Bridge while Fleet runs, persists across restarts, and applies at the next Check; nothing already running is stopped.

### Machine headroom

**Fleet reads memory and disk headroom before each Check.** It reads CPU too, for Doctor, and never holds anything back for it: the operating system schedules CPU, and on 12 Sep 2026 other agents loading the machine to 27 on 10 cores left Fleet the only thing on it that yielded.
The memory share and the disk floor are changed from Bridge while Fleet runs, persist across restarts, and apply at the next reading; nothing already running is stopped.

**Checks share one limit for the machine, and not every Check costs the same.** How many places run at once is a further limit, changed from Bridge the same way, and every Check run waits in one line for a place, across every repository, a Job's `armada check` included.
Most Checks cost one place; a repository may declare `checks.<name>.places` heavier, so a browser suite does not cost what `format` costs and several no longer time each other out sharing the machine.
A waiting Check is passed over at most a bounded number of times — `fleet::places`.
Before each Check after the first on the machine, Fleet asks the same memory and disk; a short machine makes the next Check wait for a running one to finish, so it slows Checks and never stops them.

**Disk earns its place from a measured failure**, not from symmetry with memory: a volume filled during a parallel agent run and agents died at zero bytes free holding uncommitted work, with no warning of any kind.
It is also the one held against an absolute floor rather than a share, because what a worktree costs in disk — a checkout plus a build — is a number of gigabytes rather than a fraction of whatever volume it landed on, which is why it is a settings row of its own rather than sharing the memory threshold.

**Quota is not a third.** The agent's rate-limit event carries a window and a status and no quantity, so there is no number to hold anything back against.
See `docs/spikes/005-what-does-a-job-cost.md`.
A run the limit already refused is held until the reset, which is not a gate: [Job](session.md), *A job that hit the plan's limit*.

**A machine that cannot be read lets the Check run.** A failed reading holds nothing back: a Fleet that holds every Check for ever because a command did not answer is a Fleet that looks dead, and the concurrency cap is still the cap.

### Job proposal

**Fleet makes the [Proposer](job-proposer.md) call when a Job is dispatched**, and the Job starts as soon as the proposal lands.
What it proposes, and why it runs uniformly, are on that document.
What Fleet takes from it: a title, a workflow or none, a model and an effort.
It proposes no paths. [Job](session.md), *A Job's proposal*, has what the person can change.

### Write clashes

**Decided by the owner, 12 Oct 2026.** Two agents in one repository learn they collide from what they wrote, with no declaration needed. Nobody is paused, held or refused.

| Whose writes | Where Fleet sees them |
|---|---|
| A hosted Job | The write gate (`POST /sessions/gate`), for a call it lets through inside any slot the job holds, its subagents' included. The path is read from that slot |
| A terminal Job | The `armada` mod's `touched` fact: the path from the job's directory, never the content. Credited from the root of the worktree it lies in, wherever the job stands: one it stands in, a slot whose lease is not another's, or any other linked worktree, so a job started at the repository's root is credited what it writes in `.armada/slots/slot-N/`. A write to the main checkout is not credited, since Fleet cannot tell whose change in it a file is |

```
 write ─▶ table: path ─▶ holders             (memory, per repository)
           2+ holders on a path
              │  wait 30s, once per pair; a later write by either asks again
              ▼
 git: tree of each worktree as it stands, tree of their merge base,
      `git merge-tree`        clean ─▶ nothing is said
                              conflict ─▶ the files, to both
```

**A Job writes in every slot it holds.** Its holder is not the one slot its ledger row names: it is that slot and every other slot whose lease is the job's, leased for it by Fleet or by a subagent's `armada worktree lease`.
Every slot of one side is checked against every slot of the other, and against main.
A worktree a terminal Job was credited a write in from outside it is one of its own too, until the Job leaves the table, so `get_session_file_change` reads its change there; the table is memory, so after a restart that holds again only from the Job's next write there.
Confirmed 15 Oct 2026: two Jobs edited the same lines for hours, each in a slot its subagent leased, and neither was told while the table read only the ledger's slot.

**A pair names only files both changed themselves.** A worktree cut from a newer main carries main's changes, and git sets them against an older holder's as if they were the newer one's.
So a file git conflicts on is told to the pair only where each side's own diff since it left the base (`origin/<base>`, else `<base>`) holds it.
A conflict with main's changes alone is *Main moving*'s, told to that holder only.
Confirmed 15 Oct 2026: a Job holding a 31-hour-old branch in a second slot was told it clashed with another over files only main had changed.
**A branch cut from another live holder's carries that holder's commits**, so a side's own diff starts at the newest head, among the other holders' worktrees, that its own head was built on.
Two worktrees on the same commit both keep it, since neither was cut from the other.
Confirmed 12 Nov 2026: a Job stacked on another's branch was told it clashed over a file only the stack's commits had changed.

**Git decides, not the path.** Each holder's worktree is read as a whole tree through a scratch index, so its own index is never written and a shell write no hook saw is in it.
A file both edited in places that merge clean says nothing.
Where git will not answer, the last reading stands.

**What each side is told.** The fact git gave: the files whose lines both write, and the branch that holds the other's writes, the one checked out in the worktree that clashed.
A Job holding several slots is named by the slot whose changes conflict, not by the branch it was cut on.
A Job hears it as a held line from Fleet (`docs/concepts/session.md`, *What Fleet tells a Job*), with no instruction and no one blamed: a row now, and the head of its next turn, waking nothing (owner, 10 Dec 2026).
**Nothing is told about a paused Job, and nothing to one.** Decided by the owner, 3 Dec 2026: "Fleet shouldn't notify you about a paused job."
A paused Job is no holder: its pause takes it out of the table with its clashes, and a check that finds it paused drops it again.
Its Resume checks it again as if new: it is credited with what its worktrees changed since the base, so each pair on those files is due, and only then can a clash with it be told.
Confirmed 3 Dec 2026: a Job was told five times that it clashed with a Job paused the whole time, and the first notice told it to message that Job.
**Told once per file per peer**, main a peer of its own: a file added to the overlap is told alone, a file already told is never said again, and a cleared one is never said.
A file stays quiet here because it was told: the order two Jobs settle (*Claims a Job holds*) quiets only the claims notice.
Each file told is kept in the store (`clash_told_paths`), and a notice by its words (`clash_told`), so a restart that refills the table repeats nothing.
Confirmed 31 Oct 2026: three restarts told one Job the same clash with a paused Job three times, each time to message it.

**Main moving.** Where Fleet reads the base's head and it has moved, every standing pair is asked again, since a holder may have merged main in or the other may have landed.
Each live holder whose files main changed since their merge base is set against main's new tip, and a conflict is told to that holder only, with the commit on main that changed the file.

**A holder leaves the table with its clashes** when its Job ends. Any check also drops a holder whose worktree or branch is gone, or a terminal Job unheard for six hours.

**Memory only, filled from git on start.** A restart forgets the table.
The first pass after a start credits each live Job with the files its worktrees changed since they left the base, or the live branch they were cut from (`git diff --name-only` from there to the tree as it stands), so a pair that clashed before the restart is checked again without either writing.
`list_write_clashes` reads the standing clashes per repository, or per Job.

**Bridge marks both rows from that read.** One `swords` mark on a Job's row wherever Jobs are listed, and a line in the open Job naming the other holder and the files.
Its tooltip is `Conflicts with` the other holder and the paths; a press opens that holder, and a clash against `main` is a picture with nothing to open.
The Cockpit's map draws a standing clash as an amber hatched slab on the directory both write in, and its tooltip reads *Two drones are changing it*, or *Changed elsewhere too* where the map holds one.
The read is poll-only, since Fleet publishes no event for a clash.
Bridge asks once per served repository when Fleet connects, again 35 seconds after the board last changed (just past the 30 seconds Fleet waits before it asks git), and again every 35 seconds while a clash stands so that a cleared one goes.
A Fleet that answers 404 has none to report and is marked as having none.
`classic-final:apps/desktop/src/renderer/src/fleet-clashes.ts`.

**A file of a clash is read when a person opens it from the Bays panel.** `read_clash_file` (`GET /clashes/file?session_id=&other_kind=&other_id=&path=`, Bridge only) answers `ours`, the asking Job's change to that one path, and `theirs`, the other holder's, each what `git diff` prints from the merge base of the two sides' heads, with its `diff --git` header and `@@` hunks.
For `main`, `theirs` is main's change since the Job's branch met it.
A side that left the file as it was is an empty string.
**Asked of git at the press and kept nowhere**: a patch is too large for a table that lives in memory.
It reads the same worktrees through the same scratch indexes as the check, so an uncommitted or untracked write is in it and no index, branch or file of the Job is written, and the pair of worktrees it reads is one the check would name for that file (each side changed it itself, and git conflicts on it).
It is refused with a 409 `fleet.clash_not_standing` where the pair no longer clashes or either has left the table, and a 422 `fleet.clash_path_not_in_clash` for a path the clash does not list.
Neither is a 404, which is what a Fleet without the route answers; Bridge says so in a sentence and draws no diff.
There is no size cap on the wire and Bridge draws the first 2,000 lines.
`crates/fleet/src/clashing/file_read.rs`.

### Claims a Job holds

**Decided by the owner, 13 Nov 2026** (`.claude/decisions/2026-11-13-claims-store.md`).
A Job in a project that names a store claims there what it works on, so a Job on another Mac, or a teammate's, knows.
A project with no store sends nothing.
The store and its wire are [Central store](../contracts/central-store.md).

**Fleet works the claims out. The agent reports none.**

| Claim | Taken from | Ends |
|---|---|---|
| Tracker item | Each open issue row on the Job's ledger | The item closes, or the row is given back |
| File | The plan's paths, and each file Fleet sees the Job write (*Write clashes*). A Job that started another claims only the files it writes | A pull request of the Job's merges or closes |
| Pull request | Each open pull request the Job holds | It merges or closes |
| Failing test | A test Fleet started the Job to fix (*A test that fails the merge queue*) | The Job's fix merges and main reads green after it |

A plan group with no paths claims no file.
**A Job that started other Jobs hands its plan's paths to them**, so it is told of a file only once it writes there.
Confirmed 25-26 Nov 2026: a Job that wrote nothing was told four times that another Job "also writes" a folder its plan named, once naming its own child.
Every claim ends when the Job ends, and lapses 30 minutes after its renewals stop.

**A pass every minute sends only the difference** between what the Job holds and what the store already answered as its own.
Nothing is logged to replay: while the store is down the difference waits, the Job carries on, and its record says `claims_unsent` until a pass sends it.
A pass makes at most 40 calls a Job, so a Job that wrote many files stays under the store's 120 calls a minute.
**The last of the 40 is kept for a renewal that is due**, so a pass cut short still renews, and the claims held elsewhere are not asked for again until the next one.
A Job that makes more than 600 store calls in an hour is named in Fleet's log, once that hour.

**One call renews every claim a live Job holds, every five minutes.**
A renewal that answers `0` means the claims lapsed, say on a Mac that slept, and the next pass takes them again through the same rules as a first take.
A claim another holds is asked for again at each renewal.

| Held by | The Job |
|---|---|
| Another Job, an item | Waits. Its record carries a `claim_waits` line naming the holder's person, Mac and Job title, and the Job is told. When Fleet wins the claim, the line goes and the Job is woken to carry on |
| A person in beads, an item | Waits the same way, and no claim is made. The line ends when the item is unassigned. Autopilot never picks such an item |
| Another Job, a file | Is told the file, the other Job and its address, once, in a held line that wakes nothing, and carries on. The holder is told the same at its next renewal. **Its own parent or child is no other side**: neither is told |

A beads assignee is a person where it is a bare name; a Job claims as `<Mac>/<job>`.
Other trackers' assignees are not read.
A claim held by this Mac's own Job that ended is taken over, never waited on.

**Memory only.** After a restart the first pass claims again, and the store answers a claim its holder already has as its own.
What each Job was told is kept in Fleet's store (`claims_told`), by the item or file and the Job that holds it, so a restart tells it nothing again.
A wait that ends forgets its item, so a later wait on it is told.
Everything a pass has for one Job goes as one notice.
Confirmed 16 Nov 2026: each restart told every Job again of every file another Job writes, one notice for each.
A wait read from a Job on another Mac is told only to the Job that waits.
Who is told of a shared file is chosen in one place, `shared_told_to` in `crates/fleet/src/job_claims/pass.rs`.
`crates/fleet/src/job_claims.rs`.

**The two Jobs settle which lands first. Fleet does not.** Decided by the owner, 27 Nov 2026: Fleet detects the shared file and tells both Jobs; no lead agent orders them and Fleet pauses neither.
The notice reads `<Job> also writes <files>. Message it at <address> to agree which of you lands first, record that with settle_clash, and call raise_conflict if you cannot agree.`
**A Job is never told to message a Job it cannot write to.** Where `message_job` would refuse the other Job, as one on a Mac that does not share it, the notice reads `<Job> also writes <files>. It cannot be messaged from this Job.`
**Nothing is told while either Job is paused.** The pass holds the shared file back unsaid, and tells it once neither is paused, while the other Job still holds the file.
Decided by the owner, 3 Dec 2026.

| What happens | What Fleet keeps |
|---|---|
| The two agree by message, and one calls `settle_clash` with `with`, `files`, `first` (`me`, `them` or `both_go_on`) and `why` | The pair's order for those files, `agreed`. Neither Job is told of those files again, a folder covering the files under it. The other Job is sent nothing |
| They cannot agree, and one calls `raise_conflict` naming files | Those files, `waiting`, and a `clash_order` item on that Job's Needs you asking `Which lands first, "<A>" or "<B>"?`. Its `job_conflict` item is not listed: one ask, one item |
| He chooses one | Those files, `ruled`, with the one he chose first. Both Jobs are told his choice as a claims notice |
| Either Job was started with `yields: true`, to land last by design | The pair's order for those files, `agreed`, the other Job first, kept as the yielding Job's `settle_clash` with `first: them` would keep it. Neither Job is told |

**A Job started to land last settles its own clashes.** Approved by the owner, 30 Nov 2026: a broad sweep that rebases on fresh main has nothing to agree, so `start_another_job` with `yields: true` marks it on its `started_by` row, and the claims pass keeps the order itself instead of telling the two.
A clash he ruled, or one waiting on him, stands, and the pair is told as before.

**An order a file**, in Fleet's store (`job_clash_orders`): a pair keeps one row for each order it has, the Job that lands first, both go on, or waiting on him, and a file is in one of them.
A later settling or raise between the same two moves its files to its order, joined to the files that order holds, and an order left with none goes.
Two Jobs that agreed one order for one file and the other order for another keep both (armada-y9u6).
Both Jobs' records carry it in `clashes`, and a feature's board draws a row for each clash among its Jobs: `Two Jobs write <files>`, then `They agreed: "<A>" waits until "<B>" lands.`, `They agreed: both go on.`, `You chose: ...` or `Waiting on you`, with the why in its tooltip.
Only a Job this Mac keeps can be named: a clash with a Job on another Mac is refused as `raise_conflict` refuses it.
`crates/fleet/src/session_host/clash_order.rs`.

**The claims list on a project's page is grouped by who holds each claim** (`GET /projects/project/{project}/claims`).
Each holder carries its person, Mac and Job title, when it last renewed, its claims and what each of its pull requests waits on.
A claim's item, file or test is named only where this Mac has the repository and its hash matches; a teammate's claim in a repository this Mac does not have carries the Job title alone.
`crates/fleet/src/claims_list.rs`.

### A test that fails the merge queue

**Decided by the owner, 13 Nov 2026** (`.claude/decisions/2026-11-13-claims-store.md`).
When the merge queue throws a Job's pull request out, Fleet reads which tests failed from the run's log and judges each, at most three, in this order.

| The test | Fleet | The Job |
|---|---|---|
| Is claimed by the Job itself, its pull request the fix | Keeps no wait and starts no Job | Is told the queue still fails its fix, and makes it pass in its branch |
| Fails on main too | Keeps a wait on main's own fix | Waits, and its pull request is queued again once main is green |
| Is claimed by another Job | Keeps a wait on that claim | Waits, told the holder's person, Mac and Job title |
| Is not reached by the pull request's changed files, or failed the queue for another pull request in the last day | Calls it a flake, claims it and starts one Job titled "Fix the flaky test …" holding the claim | Waits on that Job |
| Is reached by the changes | Claims nothing | Is told its change reaches the test: it fixes its own code, or calls `call_test_flaky` with the log line that shows the flake, and only then does Fleet claim the test and start the fix |

**A test map that never saw the test cannot say a change misses it**: with no edge of the test at all, the Job is asked.
The fix Job starts whatever the Autopilot switch says, and the claim is taken before it is briefed: **the first claim wins**, and a Fleet that loses the race closes the Job it started and waits on the winner.
A Job waiting on a test is not queued by anything else while it waits.
The claim ends when the fix Job's pull request merges and main reads green after it; each waiting Job's pull request is then asked for auto-merge again and the Job is told.
A project with no store keeps the claim on this Mac alone.
`crates/fleet/src/flaky_tests.rs`.

### The territory

**What the flight deck's map is drawn over** ([Cockpit](cockpit.md), *The map*): each served repository's directories, and where each agent has changed it.
Two reads, both Bridge only, both git's and neither an agent's word.

| Read | Serves | From | Kept |
|---|---|---|---|
| `list_repository_areas`, `GET /repository_areas` | Each served repository's directories one and two names deep, with the files at or under each, and the first 100 file names of each directory that has no directory listed inside it | `git ls-tree -r --name-only` of the base branch's head, counted and named | Against the head it was read at: an unchanged head asks git for the head alone |
| `list_slot_touches`, `GET /slot_touches` | For each hosted Job holding a slot, the paths changed in it, by repository | `git diff` of the slot's work tree against its merge base with the base branch, and the files `git ls-files` finds untracked, with optional locks off | 20 seconds, as a whole |

**Areas are capped at the 40 largest** by files, counting each top directory and each directory inside one, and the answer says how many were left out.
A top directory sorts before the directories inside it, so none is listed without its top.
A file at the top of a repository is in no directory.
What git does not track, and what `.gitignore` names, is not in the tree.

**A slot's changes are everything its branch holds that the base does not**: what it committed since it met the base, what is edited or deleted and not committed, and what is not tracked yet.
What the base changed since the slot was cut is not the holder's.
The slot's own index, branch and files are never written, which is why the read goes through a scratch copy of the index as *Write clashes* does.
A holder is listed with at most 200 paths, sorted, and the count left out.

**Who holds a slot is `list_worktrees`' answer**, so these add no pool read.
A slot held by a process Fleet does not host, a free one, a stranded one, and a subagent's slot are not read, and a holder with no change in its slot is absent.
A slot git cannot read is left out of that read, not reported as unchanged.

**Memory only.** A restart reads again.
Bridge reads both when Fleet connects, again 35 seconds after the board last changed, and again every 35 seconds while any holder has changed something, so a holder that stops goes.
A Fleet with neither route answers 404 and Bridge takes it as none.
`classic-final:apps/desktop/src/renderer/src/fleet-territory.ts`.

### What a Session calls outside the repository

**A call that leaves the repository is one `session.called` entry on the timeline, one for each call and not a burst** (17 Oct 2026).
A `gh` command, a page fetched, a web search, or a tool of an MCP server that leaves the machine.
The entry carries `call.service` (`forge`, `tracker`, `web`, or the server's own lowercase name), `call.name` and `call.line`: the act (`gh pr view`, a page's host, `search`, a tool's name) and never an argument, a query, a path or a body.
`crates/ipc/operations/get_fleet_timeline.toml` has the entry's fields; `docs/practices/protocol.md`, *The Fleet's timeline*, has how it is kept.

**Classification is the adapter's** (`crates/adapters/src/outside.rs`): the tool names are the harness's words and the commands the forge's, so Fleet carries the `Reach` it is handed and names no service.
Armada's own servers and `gitnexus` never leave the machine and enter nothing.
A `gh` command is `session.called` and not `session.ran`, so it is in no burst.

**A terminal Session's `gh` commands are seen, its MCP and web calls are not yet.** The mod tells a command through its `ran` fact (`docs/concepts/session.md`, *What the mod tells*) and has no fact for the others.
The Cockpit draws what these entries hold as outposts ([Cockpit](cockpit.md), *Outposts*).

**One hosted Job's message to another is one `session.messaged` entry**, written when Fleet puts it on the receiver's thread: the sender is the subject and `to` the receiver, so either Job's Field finds it (22 Oct 2026).
A person's message and a terminal Job's are not entered; `docs/practices/protocol.md`, *The Fleet's timeline*, has why.

### What Fleet knows after the merge, and what it does not

**Armada opens pull requests, and the decision to merge stays a person's.** A person's press on a Job's pull request is Fleet's own act ([Job](session.md), *Acts on a pull request*); a merge made on the forge is found on a later read of main.

**The repository is fast-forwarded or left alone, and never anything in between.** A checkout on some other branch, a working tree carrying somebody's uncommitted change, a repository with no remote, and a history that will not fast-forward are all refusals — this is the one thing Fleet writes into the repository a person is standing in, and `--autostash` is not on offer because nobody asked for a rebase.

**It is also caught up whenever main moves, whoever merged.** The reading of main (*What Fleet knows about main's CI*) compares main's tip on the forge with the base the checkout has, in process (the checked-out commit on the base, the local base branch on any other), and fast-forwards on the same refusals when it lacks it.
**A checkout on another branch is not a refusal here**: its local base branch is fast-forwarded with nothing checked out moving, and nobody is told.
The owner is called only for uncommitted work on the base and for conflicts: a file main also changed to something else, or a history that will not fast-forward.
**A file that is main's own content, byte for byte and in mode, is not a conflict** (a file deleted here and on main is the same): once the change an owner was keeping uncommitted has reached main by another road, the pull over it takes nothing from anyone, so where every uncommitted file is either untouched by main or main's own, and at least one is main's own, Fleet runs `git pull --ff-only --autostash` itself under the merge end, after reading the hold again, and raises no call.
It is never run over a file that truly clashes, never forced, and a pull git refuses leaves the hold standing.
Files main never touched alone stay the owner's call, with the card's Run or Pull request below.
Jobs and the merge queue land most pull requests, and a catch-up that waited for a merge Fleet performed itself left the owner's checkout days behind in October 2026. A checkout it would not move is kept in memory with what holds it: the branch it is on where that is not the base, its uncommitted tracked files and which of them main also changed, and how far it is behind and ahead.
It is served on the merge line's `hub` as `checkout`, and cleared once the checkout has main's tip.

**The one pull a held checkout is offered is Fleet's to run, and Fleet checks it again.** Where the checkout is on the base, carries uncommitted tracked files, none of which main also changed, and is ahead of nothing, `git pull --ff-only --autostash` cannot lose a file or stop on a conflict, and the card offers it.
Run on that card is `catch_up_checkout`, which names the repository by its Manifest and no command: Fleet reads the hold again as it is now, refuses with a code and a sentence unless it is still that one, then runs the pull under the merge end, as its own catch-up does, and answers with git's exit code and words.
The checkout is read again afterwards so the hub's `checkout` clears.
Copy puts the same command on the clipboard, for a terminal.
A stash git could not put back is not a success even though git exits clean for it: the answer is code 1, the files are in conflict, and the stash stays where git left it.
Fleet never drops, pops or applies one.

**The uncommitted files can go up as a pull request instead, and the checkout is not touched.** Under the same gate as the pull (on the base, ahead of nothing, an uncommitted file, none that main also changed to something else), `checkout_to_pull_request` names the repository by its Manifest and no path.
Fleet reads the hold again, refuses with the pull's own codes, and makes a commit from objects: its parent is the tip `origin` holds of the base, its tree is that tip's with each listed path's working-tree content (a file gone from the working tree is removed), and it is pushed to `armada/checkout-<hex>` and opened as a pull request titled by the path or `<n> files`, with auto-merge on.
The working tree, the index and `HEAD` are only read, under the merge end so a pull's stash cannot hide a file from the commit.
The commit itself refuses a path main changed to something else since the hold was read, and leaves out a path that already equals the tip.
The answer comes once the hold has been read and lists files to send, with nothing in it.
The commit, the push and the pull request finish after it; the hold carries the pull request's number and whether the forge took auto-merge (a forge that refused it still has the pull request open), and a send that fails is `act.failed`.
Fleet keeps the number in memory beside the hold and serves it as `checkout.pull_request` until the hold clears; the files stay listed, because here they are still uncommitted.
A second press is `fleet.checkout_already_sent` (409).
Once the pull request is on main, the catch-up above finds every file main's own and pulls by itself.
A restart of Fleet forgets the number, and the hold then offers the press again until the pull request lands.

**An uncommitted file's change is read by Fleet, for a file the hold lists.** `checkout_diff` names the repository by its Manifest and a path, and answers the unified diff of that tracked file against HEAD in the served checkout (`git diff HEAD -- <path>`, the path taken literally, never as a pathspec).
Fleet reads the hold it keeps from the sweep, the same list the card was drawn from, and refuses any other path: `fleet.checkout_not_held` (409) where there is no hold, `fleet.checkout_path_not_held` (409) for a path the hold does not list, `fleet.repository_not_served` (422), and a 500 `fleet.checkout_diff_unread` with git's words where git would not print it.
A file that no longer differs answers an empty diff.
**Fleet bounds the answer**: the first 2,000 lines and 256 KiB of it, whichever comes first, cut at a line end (`CHECKOUT_DIFF_LINES` and `CHECKOUT_DIFF_BYTES` in `crates/fleet/src/catching_up.rs`).
A cut answer carries `cut: true`, and the card ends its diff with `First N lines`, N being the lines drawn.
Git still prints the whole change into Fleet; the bound is on what is sent and drawn.

**A form's save to the Manifest never lands in that checkout.** It is committed from objects on top of `origin/<base>`, pushed to `armada/manifest-<id>` and opened as a pull request with auto-merge on, and the checkout's tree, index and `HEAD` are not read or written.
Fleet keeps that edit in memory, one per repository: a second save commits on the same branch, the live keys and the reading a form is drawn from follow its text, a save of the raw file stacks on that branch too, as a commit of the whole text that must load as a form's edit must, and it is dropped once the checkout has its commit, or the forge reports the pull request merged and the checkout has main's tip (a squash or rebase merge makes a different commit, so its own commit never arrives), or the forge reports it closed unmerged, which the reading of main checks.
A push whose pull request will not open deletes the branch it pushed.
Where the forge would not turn auto-merge on, Fleet keeps that on the pending edit and marks the pull request's row on the hub `merge_by_hand`, which Bridge draws as a call, a glyph on the merge queue's chip and a line under the form's Save, each with Merge and Review pressed by repository and number (`merge_pull_request_by_number`, `review_pull_request`), since no Job holds the pull request; the mark goes when the forge stops listing the pull request as open.
A tracked file only: an ignored or untracked `armada.yml`, a repository with no `origin` and a Manifest with no base are written to disk as before.
An edit left uncommitted in the checkout was what blocked the catch-up on 14 Oct 2026.

**A Job's Auto land flag turns auto-merge on and off for its pull requests.** `set_session_auto_land` keeps the flag per Job in Fleet's store.
While it is on, Fleet turns auto-merge on for each pull request the Job opens or claims, and for the open ones when the flag is turned on.
**Fleet answers once the flag is kept, and asks the forge after**, because a Job holding five pull requests made some twenty-five forge calls and Bridge stopped waiting at twenty seconds (4 Nov 2026).
A forge refusal reaches the Job as the Auto land refused notice, and the flag stays as the person set it.
Turning it off runs `gh pr merge --disable-auto` on the Job's open pull requests, and a merged or closed one is left alone (`crates/ipc/operations/set_session_auto_land.toml`).
**Fleet merge-tests a pull request against the ones ahead of it before it turns auto-merge on** (`crates/fleet/src/session_host/queue_guard.rs`).
It runs `git merge-tree` of the pull request's head against each pull request ahead of it in the base's merge queue; against the base itself it keeps the forge's own conflict flag.
On a clash Fleet does not turn auto-merge on: it holds the pull request and tells the Job, once per head commit and blocker, which pull request it waits on and the files that conflict, in the existing Auto land refused notice.
A held pull request is re-tested on every pull reading and asked for auto-merge once the test is clean, because the blocker merged or left the queue or the Job pushed a resolution; it is never marked as asked, so the once-a-commit rule does not strand it.
**A pull request that passed and is neither on auto-merge nor queued after Fleet asked is asked once more, then the Job is told**, each once a commit: the forge drops the request when it queues the pull request, and a merge queue that drops it between two readings leaves nothing to merge it.
A commit seen only on auto-merge is not counted as asked.
A hold at attach, or when the flag is turned on, is told on the next pull reading, not at once.
A pull request already queued is re-tested against the entries ahead of it when the queue changes, and one that now clashes is taken out of the queue and off auto-merge and held the same way.
That ends a loop: a pull request queued behind one it conflicts with is marked unmergeable by the forge, leaves the queue and is queued again.
**The guard fails open.** Where the queue, git or the pull request's head cannot be read, Fleet turns auto-merge on as before.
A repository with no merge queue has nothing ahead, so only the base check applies, and a Manifest with no base is not guarded.

### What Fleet knows about main's CI

**Fleet reads whether `main` is green or red on the forge's CI, for every repository it serves that names a `base:`.** It goes on the forge's facts, so it works on a repository whatever its CI: the failing job's name as the forge reports it, that job's log, and the merge that turned main red.
A repository whose Manifest names no base is not read, since Fleet would be guessing which branch main is.

**It adds Check meaning only where a CI job maps to a Check.** A job maps when its name is a Check's name, or when that Check lists it under `ci_jobs` ([Configuration](../contracts/configuration.md), *Which CI jobs a Check answers for*).
A job that maps to nothing is the ordinary case and is kept under the forge's name alone.
A failing test is read out of the job's log by the same nextest and vitest reading the gate uses, and where the log names none there is no test.

| What Fleet asks | When |
|---|---|
| Where main stands on the forge | One ref lookup per repository per minute, one repository a reading, rotating. The reading has a loop of its own, so a Job's Checks never hold it up |
| Whether the checkout has main's tip | Every reading, in process. A `git pull --ff-only` only where it lacks it, and one `git fetch` of the base when that is refused |
| The jobs that ran on that commit | When the head has moved, and again while any job has not finished. A settled commit is not asked again |
| A failed job's log, its last 256 KiB | Once per failed job per commit |
| The pull request that merged the commit | Once per commit while this process lives, and only for a red |
| The repository's open pull requests, each with its `ci` | One listing a visit, the newest 100, on the same loop and rotation |
| The pull requests merged into the base | One listing a visit, beside the open ones, the newest 30. Recently landed shows five |
| The CI run on the head and the newest five merge commits, and on older ones only until one has finished | One ask a commit, then again only while a job is unfinished, or while nothing has run on a merge under ten minutes old; a settled run is kept in memory and not asked again. Five asks the first visit after a start, usually none after |

**Main's state is the newest commit whose run has finished.** Fleet reads the run on the head and on each of the newest merged pull requests' commits, in first-parent order and back as far as the first one that has finished, and the first one that is red or green decides.
Newer commits still running do not: a green on an intermediate commit clears a red even while later ones run, and says so as `checking` on a green.
A red's failed jobs are the deciding commit's, **one entry a job name**: a commit the merge queue ran and main then ran again has each job twice, and the forge adapter keeps the newest run of each, so a job the queue's run failed and main's run passed is not a failure, and "Broke in" names the oldest red commit before the last green that failed what the deciding one fails.
A commit nothing ran on proves nothing either way, and where nothing in the window has finished a known red is kept, held.

**A red is held while a newer commit's CI is running.** A fix may already be in that run, so Fleet keeps the red's facts and the commit they were read at (`red_commit`), names the running commits and their pull requests (`checking`), refuses `fix_main` with `fleet.main_checks_running`, and does not pick the red up.
When the run ends green everything clears.
When it ends red on the jobs the red already had, the red is back and the pickup runs; on a job it did not have, it is a new red naming the newer merge.

**The reading is kept, so a restart loses nothing.** One row per repository holds the commit, green, red or running, when Fleet first read it red, the failed jobs, and the merge.
The merge is the pull request's number and the Job that held the pull request or its branch in the ledger, in any state, given back included; a direct push has neither, and the forge's silence leaves both empty rather than guessed.
When main goes red or green again Fleet says so on the turn it read it (`Turned::main_changed`), and acts on it in the same turn: a green ends every take of it.
A red whose pull request a Job merged is claimed for that Job and the Job is told, or, if it cannot be, for a fork of it, and the take is recorded so the hub names it and no second fix is started while it holds.
A red no Job took gets one Job titled "Fix main" at once, **whatever the Autopilot switch says**, once a red commit; the red is claimed for it before it is briefed, so of two Macs racing for one red the first claim wins and the other starts nothing (owner's ruling, 13 Nov 2026).
`git show ecfffb2c1ebd:docs/capabilities/merge-line.md`, *When main goes red* and *When a Job's pull request turns main red*, have the ways a red is taken.

**It is served as the merge line's `hub`**, protocol 23.41, 23.42 and 23.44, with the open pull requests: a pull request is `waiting_on_main` when every check that failed on it also fails on main, and its own failure otherwise.
`git show ecfffb2c1ebd:docs/capabilities/merge-line.md`, *The hub*, has the shape and what Bridge draws.
The open pull requests are held in memory, listed again on a repository's next visit after a restart.
A failed job's log is not kept: it is asked of the forge when a person presses the job, through the merge line's Check log.

**A forge that does not answer keeps the last reading, and the hub says how old it is.** Each repository's visit makes five asks: the head, the open pull requests, the merge queue, the merged listing and the runs on the commits it decides main from.
`forge_read_at` is the instant of the last visit in which all five were answered, which `main.read_at` is not: that moves only when the head does.
`quiet_since` is the instant of the first visit in which any of them was not, kept until a visit is answered whole, and absent while the forge answers.
`quiet_reason` beside it says why, as of the latest unanswered visit, from the latest call GitHub refused (`adapters::forge_tally`).
It is `rate_limited` where that refusal was GitHub's rate limit, with `until` from its `Retry-After`, else from the reset of a window it spent, and with none where it named no time, as a secondary limit may not.
It is `not_answering` for anything else.
Both are in memory and a restart forgets them.
The first unanswered visit of a quiet spell writes one line to Fleet's log, naming the repository, the latest call GitHub did not answer and what it said; the rest of the spell writes none.
A repository whose forge has never answered since the start is served as a hub holding `quiet_since` alone.
A log or a culprit asked only after main changes is not one of the five.
Every visit moves `forge_read_at`, so the merge line is published once a visit.

### Telling the owner of a pull request

**Nobody watches a pull request for failures. Fleet reads each open one once an interval and tells its owner when any of these happens.** One call a repository returns, for each open pull request, its checks on the newest commit with their log addresses, whether it conflicts with the base, whether it is a draft or approved, and where the merge queue holds it.
The merged pull requests are the listing already read for the hub.

| Happened | Fires when |
|---|---|
| A check failed | A check failed on the newest commit while a check that gates the pull request is still running; told once a commit, and the Job may look now or wait |
| Checks failed | The check that gates the pull request (`ci` where there is one, else every check) failed on the newest commit and none is still running |
| Conflicts | The forge says it cannot merge into the base |
| Left the queue | It was in the merge queue at the last reading and is not now; it names the checks the queue's last run failed, with the end of a log. A drop for want of a runner is not told: *A stuck merge queue* |
| Unmergeable | The merge queue marks its entry unmergeable |
| Merged | It merged in the last six hours |
| Auto-merge on | Someone asked the forge to merge it once its checks pass; told once a pull request. A place in the queue is nothing to say by itself |
| Ready to merge | The forge's review rule is met, the deciding checks passed, and it is not a draft, conflicting, queued or on auto-merge; told once a commit, to an owner whose Auto land is off |
| A reviewer commented | A human reviewer wrote or edited a comment; a bot's and the owner's own are filed without a notice |

**A held pull request is read by its number when the list leaves it out (decided for #2459, 16 Oct 2026).** Each list stops at 100 (the pull reading's the 100 updated last, the hub's the 100 created last), and a repository can have more open.
So after each list Fleet reads, by number and one call each, every pull request that has a standing claim in the repository and is not in it: a standing `pr` row of a Job.
It is added to the list as one entry, so a pull request in both is told once, and the hub shows it in Bridge.
A pull request nobody holds is never read by number: paging every open one costs two or three calls a round to read pull requests nobody owns.

**An open pull request a Job holds is also read when the forge says it changed.** Fleet subscribes to the forge's event stream for each, and any event reads that one pull request again through the same path as a person's Refresh, so each notice is still told once.
Several events for one pull request within two seconds are one read, and a stream that attaches or reattaches reads it once, because nothing is replayed after a disconnect.
A subscription lasts a day: Fleet makes it again an hour before it ends, ends it when the pull request merges or closes, and holds at most 100, the newest first.
**A pull request whose stream is attached is left out of the pull reading (25 Nov 2026).** The pull reading still lists every repository each interval, which is how a new pull request is found, but it asks nothing by number of one heard live: not its checks, review, page or comments.
Its events read it, and Fleet reads it in full every ten minutes besides, because no event says a plain comment was written and a stream may miss one.
The owner chose ten minutes.
An event's read files and tells its comments as the pull reading does.
A stream that drops, a refused subscription and a pull request past the 100 are read by the pull reading every interval, as before.
An account the forge has events off for (a 403 that says so) is not subscribed at all: Fleet holds nothing, says so once in its log, and asks again every six hours.

**A job that hung is not a failure.** One that ended cancelled after about the whole 45 minutes a job is given is started again once for that commit, through the forge adapter, and nothing is said.
Hung again, it is told like any failure.

**Each notice is told once, and a restart does not repeat it.** The store keeps (pull request, commit, cause, recipient) and the merge queue's last reading.
A new commit that fails is news; the same one read again is not.
**A rerun that fails the same checks is not news (2 Dec 2026).** Each failure is kept with the names of the checks that failed, so a run again at the same commit that fails the same checks is told nothing, and one that fails another check is told.
This replaces the rule of 31 Oct 2026, under which any rerun's failure was told again.
**A check word Fleet does not know is a check still running**, never a failure.
**A drop is news each time it happens (#2649, 20 Oct 2026).** A pull request queued again clears what was told of its last drop, so a second drop at the same commit is told.
The queue tests a commit of its own, and a pull request's run can skip what the queue runs, so its own checks read green while the queue fails it.
The drop names the queue run's failed checks and the end of a log, read from the newest queue run for that pull request.
The next push to it runs those Checks on the pull request itself, so a fix is answered before it waits in the queue again (`docs/practices/ci.md`, *What runs when*).
**A recipient that cannot be told now is asked again at the next reading** and nothing is kept for it: a terminal Job whose mod is not asking.

**Every comment is filed where the Job reads it (decided 3 Nov 2026).** For each held pull request, the same reading asks the forge for every comment once, with its edit time and whether a bot wrote it.
Fleet writes them oldest first to `comments-<number>.md` in the owner Job's scratch folder, rewritten whole when anything changed.
Each comment is a heading line of its id, author, `bot`, `path:line`, `resolved` and when it was written and edited, the fields it has, then its link, then its body quoted.
The store keeps each comment told with its edit time, so a comment is told again only once it is edited.
A Job with nothing kept for the pull request is taking it on, and hears `#N already has 6 comments, in <file>` once.
A bot's comment and the owner's own are kept at once without a notice; the owner's is the pull request's author's, or any login that is the person's.
The listing carries no `updatedAt`, so a held pull request costs one call each reading whether or not it moved.
`.claude/decisions/2026-11-03-pull-request-comments-reach-the-job.md`.

**An owner is the Job whose `pr` row holds the pull request's number, else the Job holding its branch.** `docs/concepts/session.md`, *What Fleet tells a Job*, says what it receives.

**A Job counts only where the pool agrees (decided for #2239, 13 Oct 2026).** Among the Jobs, the owner is the one the pool confirms works the branch: it stands in a slot whose lease is its own, the branch is checked out there, and the branch row stands.
Where several are confirmed, the one whose `pr` row holds the number.
Where none is, the Job whose standing `pr` row is oldest, else the one whose standing `branch` row is.
One Job, not every row: a Job that read the pull request from a directory in a slot it had left was told its checks failed while another Job worked it.
`docs/concepts/session.md`, *Whose slot it is*.
**News is the exception (decided 28 Oct 2026).** A merge, and auto-merge turned on, are told to every Job whose standing `pr` row holds the number, the owner first: a Job asked to see a pull request merge holds it from another branch than the one it was opened on, and was told nothing.
A failure or a conflict still goes to one.

**A Job's wait on a merge is not the owner's, and `waiting_for` refuses it.**
An item is a merge wait when its `approve_pr` act names a pull request of the Job that is queued, has auto-merge on or has merged, or when its words name that pull request's number (`#12`, `PR 12`, `pull request 12`) or its link.
Fleet refuses it as the agent writes it (`fleet.session_waiting_merging`, `session_host/merge_waits.rs`): a merge wait is not a Needs you item, and Fleet tells the Job when the pull request merges.
**Fleet never takes a kept item off for a queue or auto-merge**, and an item kept before the rule, or written again unchanged, stands.
Only a merge, a fact, takes off an `approve_pr` item that names the merged number.
The job note tells agents not to state it.

**An ask to try a Job's own change is the Ready to try card's, and `waiting_for` refuses it** in a repository with a preview (`fleet.session_waiting_look`, `session_host/look_asks.rs`).
An item is one when its `approve_pr` act names one of the Job's pull requests, or its words name one of them or a branch it offered and it is marked `approves` or opens with *Try*, *Look at* or *Test*.
A kept one comes off Needs you once the Job's branch is on the preview list.

### A stuck merge queue

**On 25 Nov 2026 four pull requests cycled in the merge queue for hours** because the macOS job got no runner or ran past its time limit.
Each failure rebuilt the groups behind it, and the queue's runs that no entry stood behind kept holding the runners.
The owner decided Fleet handles this itself, from the forge and never an agent's word.

**A queue run no entry stands behind is stopped, each visit, and told to nobody.**
It is a run not yet finished on a `gh-readonly-queue/<base>/pr-<n>-…` branch whose pull request has no entry in the queue, or whose entry stands at another commit than the run tests.
The runs are listed before the queue is read, so an entry made in between is never taken for a missing one.
**Nothing is stopped when the queue would not answer, when the runs would not be listed, or when the queue is as long as one read holds**, because the entry may be past the cut.
Stopping a run is the only forge write besides queueing; Fleet posts nothing.

**A drop for want of a runner is put back, once for each time `limits.queueRequeuesPerCommit` allows, and told to nobody.**
The drop is read as infrastructure when the queue's run for it has failed jobs and every one has an annotation saying no runner took it or it ran past its time limit.
GitHub marks a job no runner took as cancelled, so a cancelled job counts when its annotation says so, and a cancel that says nothing else is no failure.
A job that failed only after a runner or time failure had ended waited on it, as the `ci` gate does, and is set aside.
**A job that failed in its own code makes the drop the Job's**, told as above, and so does a drop with no failed job or a run the forge would not read.
Each put-back is kept under the pull request's commit, so a new commit starts the count again.

**The queue is stuck when a pull request drops for infrastructure with its put-backs spent, or an entry waited more than twice the forge's estimate and at least an hour since it joined.**
The merge line then shows `queue_stuck` for the repository, with why, the failed job and its page where there is one, and the pull requests that wait: the dropped ones first, then the queue's.
The owner gets one line on Needs you, on the Job that holds the first of them, such as *The merge queue is stuck: native got no runner*.
Nothing is told to any Job: stuck is not their code.
It is a call as a Fleet rule's is, so the owner can dismiss it, and it is kept across a restart.

**It clears when a pull request merges after it began, or nothing waits**: the queue is empty and no dropped pull request is still open outside it.
The line comes off the Job's list then.
An entry that waited before it cleared is not read as past its estimate again, since the queue has moved.
Stuck is kept in memory and read again from the forge after a restart.

### Telling the Jobs that read a wire type

**No agent relays a wire change. Fleet tells every other live hosted Job whose branch reads a type a pull request changes.**
It reads the pull request's patches from the forge when it enters the merge queue, and again once it has merged.
The changed types are the `pub struct`, `pub enum` and `pub type` items under `crates/ipc/src` with an added or removed line in their body; a patch under `crates/ipc/src/tests` and a changed comment are not the wire.
Where the lines are fields or variants, the notice names them as added, removed or changed.
A Job reads a type when a file its branch changes, against its merge base with main, under `crates/bridge-native`, `apps/pocket` or `classic-final:packages/protocol` names the type as a whole word.
In a Rust file the word must be the wire's type: a path through `ipc::`, a `use ipc::{..}` or `use ipc::*` import, or an import through a `pub use ipc::..` re-export.
`std::cell::Cell`, a local type of the same name, or another module's path is not a read.
A file the branch did not change is not read, however many times it names the type.
The notice gives at most three `path:line` for each type.
**The pull request's own Jobs are not told.**
**Each notice is told once a pull request, cause and Job**, kept in the store beside the pull request notices.
A Job told at the queue is told in one line at the merge; a Job the queue did not reach is told in full at the merge.
The notice at the queue is a held line, which rides the Job's next turn, and the notice at the merge is a row that wakes nothing (owner, 10 Dec 2026).
The notice kind is `wire_changed`, and a person mutes it as any other.

### Standing rules

**A standing rule is a sentence the person or a Job wants every Job to follow, and Fleet keeps it in its own store.**
`add_standing_rule` keeps one, `retire_standing_rule` ends it, and `list_standing_rules` reads the active ones.
Fleet tells each live Job each rule once, as a held line that rides its next turn and wakes nothing, a notice of kind `standing_rule`.
**A rule is told once for each (rule, Job)**, kept in the store beside the pull request notices.
Every new Job is given the active list as it starts, and is not told again the rules that list held.
A retired rule is never told.
Nothing is built and no message is sent per Job.
The first rule held is that a Job searches beads before it reports a fault, attaches or files, and never asks who fixes it.

### Watches

**A watch is a command Fleet runs for a Job, so no agent has to poll.** It is for what a pull request's reading cannot see: a deploy, an environment, a pipeline another branch's push starts.
Fleet runs due watches on a timer of their own and keeps every reading in the store.
It tells the Job when one turns failed, ends passed, gives up or breaks, once for each change (`docs/concepts/session/what-fleet-tells-a-job.md`).
`docs/concepts/watch.md` owns what a watch is, its recipes, its limits and how the agent weighs one.

### Whose pull requests Fleet reads

**Fleet tells, checks and draws a call for the person's own pull requests, and for no one else's.** Mine is the pull request's author login equalling, in any case, either the GitHub login Armada is signed in as for the repository (the profile bound to it, `SigningIn::login_for`) or the login the forge's command line is signed in as on this machine (`gh api user`, asked until it answers and then kept).
**Where neither login is known every pull request is mine**, and so is one whose forge named no author: a rule that cannot be read does not go quiet.
Fleet puts the result on each open pull request in the hub as `mine`, absent meaning mine.
**The hub's list also asks the forge for each known login's open pull requests**, one call a login after the list answers, and adds those the list left out.
In a busy repository the 100 created last, or 25, can all be other people's, and the merge line would show none of the person's.
A forge silent on that call keeps what the list gave.

| Pull request | Merge line | Call cards | Messages to owners, merged notices | Timeline |
|---|---|---|---|---|
| Mine | As ever | As ever | As ever | As ever |
| Not mine, in the merge queue | Shown quietly: its place, a neutral tone, never the ask or bad tone | None | None | None |
| Not mine, not in the queue | Not shown | None | None | None |

**The queue is where a team shares a line, so it stays whole.** Someone else's pull request in the queue is a fact about when yours lands.
Outside it, it is theirs to watch.
The pull reading reads every open pull request with its author on one call, so the rule costs it no second ask.

### The pull requests waiting on a person

**`get_review_lists` (`GET /review_lists`) reads five lists from the forge when somebody looks, and nothing polls them.** Bridge asks when the Reviews tab opens and on Refresh, and Armada does not watch other people's pull requests between.
**Fleet keeps the lists it last read, for each project, in its store (`review_lists_kept`)**, so they survive a restart of Fleet and a preview build.
Where lists are kept the ask answers them at once, with their `fetched_at` and `refreshing` set, and reads the forge behind them.
A row is marked again from Fleet's own record when it is served, so his seen head, inbox state, holder, written reviews and `reviewing` are current: Mark as seen shows at once.
**When that read ends Fleet publishes `review_lists.changed`**, carrying the fresh lists whole, or the failure (`code`, `said`, `until`), which leaves the kept rows as they were.
One read a project is in flight, and the event is not replayed: a client that reconnects or sees a gap asks `get_review_lists` again.
With nothing kept the ask waits for the read, and `refreshing` is absent.
Bridge draws the kept rows at once under their age, and swaps the fresh ones in without moving the selection or the scroll.
The lists are review asked of the person by name, asked of a team they are on and not of them by name, assigned to them, and opened by them.
The fifth, `reviewing`, is the open pull requests the person ran a review tool on in Armada that are on none of the four, read by number in one forge call from the pull requests Fleet keeps a tool, explanation, change-set, overview or practice run of.
Every row of every list says whether he ran one, as `reviewing`.
Every one is searched for the person's login, the first of *Whose pull requests Fleet reads*, across every served repository at once: **one forge call a list, whoever opened the pull request and whether or not a Job holds it**.
**The five are read at once**, so a person waits on the slowest and not on the sum.
For a repository on `github.com` they go over GitHub's API through one pooled client every forge call shares, and so does every other forge read and write.
Four stay `gh`'s: reading the token, `pr merge`, an issue, pull request or milestone a source names for a Job to read, and any call about a repository on another host.
**A refusal for GitHub's rate limit holds every call of that client** until GitHub's `Retry-After`, else the reset of a window it spent, else three minutes that double for each refusal that follows a hold, up to fifteen.
A held call is not made: it fails at once, as a forge that did not answer, and a person reads that GitHub is rate-limiting us.
Each hold has up to a quarter more added at random, at most a minute, so the callers it releases do not all ask in the same second.
A row of a repository Fleet does not serve is dropped.
`?project=<id>` asks only the repositories that project holds, a folder member counting as its repository; an unknown project is a 404 `fleet.no_such_project`.
A pull request on several lists is a row on each, and a team row names the first team asked that the person is on.
**A row of the requested and team lists says when the person was last asked**, as `asked_at`: the forge's latest review request naming them, or a team they are on, among each pull request's last ten.
Where the forge kept none, a request by name is dated from when Fleet first told the person of it, which is as late as the next look after the ask.

**A list is capped at 50, newest-updated first, and a list at 50 has more behind it.** A list the forge would not answer is empty and named in `silent`, so one failure does not blank the others and Bridge keeps what it last held for that list.
All four of the forge's own lists silent, or no login known, is a 500 `fleet.review_lists_unreadable`.
A read by number that fails names `reviewing` in `silent` and fails nothing else.
**GitHub's rate limit** is its own answer: with the lists kept, those are shown with `rate_limited` set (`until`, RFC 3339 with milliseconds, absent where GitHub named no time) and `fetched_at` their time, and Fleet asks nothing until `until`, or for three minutes where none was named; with none kept it is a 500 `fleet.review_lists_rate_limited`, `fields.until` the same time.
The hold itself stays in memory, so a restart of Fleet forgets it and the next ask reads the forge again.
No token and an unanswering GitHub are `fleet.review_lists_unreadable` with a sentence that says which.

**`resolve_review_thread` (`POST /review_threads/:repository`) resolves a conversation on a diff, or opens it again.** It is the forge's own act, taken at once and seen by everyone watching, so it is a person's press and never part of the pending review.
A 409 `fleet.review_thread_refused` carries the forge's sentence, and a repository Fleet does not serve is a 422.

**A page carries its `head`, its `body` and its `threads`, and a write with `comments` is one review.** `get_pull_request_detail` reads the threads in a second forge call, the first 100 with their comments; a page whose threads the forge would not give is a 500 and not a page without them.
`write_pull_request` with `comments` opens a pending review at the commit the person read, adds each line, file and reply comment, and submits it with the verdict, so the forge sends one notification.
A comment the forge refuses deletes the pending review and posts nothing: a 409 with the forge's sentence.

### Agent runs about a pull request

`docs/concepts/pull-review.md`.
**`start_review_run` (`POST /review_runs/:repository`) asks an agent, read-only, about one pull request, and answers at once.** The reply is a kept result as it stands, the run already going for the same key, or a new run still `queued` whose work goes on a task of its own, so a caller that stops waiting does not stop the run.
`get_review_runs` reads every run kept or going for a pull request, and `review_run.changed` carries a run whole each time its state moves.
A name no definition has, of the wrong kind, is a 422 `fleet.review_unknown_tool`, and a blank question a 422 `fleet.review_blank`.

**One engine serves every kind.** It reads the definition (Kit's over the repository's, which is over Armada's) or takes the question, reads the pull request's title, description, head and diff from the forge, leases a bay of the repository's pool with the head fetched from the forge's ref and checked out on a branch of the lease's own, makes one model call with the read tools only (`Reading::checkout` on the bay: no shell, no edit, no network), and gives the bay back, forced clean, whatever happened.
The call is the Judge's client on `models.review` and the proposer's wait, since a run reads a repository and writes a long answer.
**A bay at a different commit than the one the forge named at the press ends the run unread**, since a result is kept for the commit it read.

**A result is kept per commit in Fleet's store** (`review_runs`), keyed by manifest, pull request, head, kind and name, with the cost the vendor billed.
The cost is the run's own.
A failed run is kept with its reason and is never answered as a result.
Rows the store says are going that no task of this process holds are ended failed, and their bay given back, the first time anyone asks about that pull request.

**Definitions are read from the folders every time** (`list_review_tools`), so what a person saved is what the next press asks.
`save_review_tool` writes one file into Kit's folder or the repository's `.armada/review-tools/`, refusing a blank name or prompt, a name with no words, and an id the scope already defines unless asked to overwrite.
It is `On your words` for agents: what is written decides what every review asks an agent.

**Each listed row names the Job that holds the pull request**, from *Who owns a pull request*, so Bridge can send a note there.

### Telling jobs the build they now run

**One person restarts Fleet and Bridge, from one job, and every other job that asked for the same restart still thinks it is waiting.** Fleet reads the build on file once an interval and, when it is a commit this process has not settled, writes the jobs that care a row, which starts no turn (owner, 10 Dec 2026).
The commit is `restart-commit`, which `scripts/restart` writes after the new Fleet answers, so it is read on the sweep and never at boot.
Nothing is said while `restart-build.status` says `running`.

| A live job in a served repository | Told |
|---|---|
| Holds a branch the build newly holds, holds newer commits of, or dropped after it was told it was in | The build, and those branches only |
| Holds a branch the preview left out, named with why in `Armada/preview-left-out` for this commit | The build, and `<branch> is not in it: <why>.`, even when it was never told the branch was in |
| Anything else: a branch where it was at the last notice, a branch git cannot place in this build | Nothing |

**A rebuild that leaves a job's branches where they were says nothing.** Every branch-holder was told on every rebuild until 15 Oct 2026, and the notice arrives as input, so each job spent a turn answering "no action needed", in other repositories' jobs too.
What each job was last told of each branch is kept in `build_branch_notices`: the newest commit of it the build held, or `out`.

**A wait to run a restart is never settled by the build moving.** Fleet tells the fact, to a job holding a branch of it, and the item stays the person's: reading `scripts/preview --restart` or `scripts/restart --main` as an answer was a guess.

**A branch is in the build, not in it, or in it up to a commit.** Counted from the branch's own commits past `origin/main`, so a newer main merged into it is not counted as its own: all of them in the build, none, or some, naming the newest the build holds and how many since it are not.
`main` and a branch with nothing of its own are not mentioned.

**A left-out branch that moves is no longer offered a refresh.** Fleet raised a Needs you item of source `preview_offer` for it until 13 Nov 2026; the Jobs' own offers, below, replaced it.
A moved branch is still marked on the Fleet panel's left-out row (`Moved since it was left out`), beside Refresh preview.
Fleet never starts a restart the owner did not press for.

**Each notice is told once per build, and a restart does not repeat it.** The store keeps (build commit, job).
A job that cannot be told now is asked again at the next reading and nothing is kept for it, and its wait stands until it is.

### Telling a job which build answered

**A job can ask which build of Fleet it is talking to.**
`get_health` carries `build` with the commit, when the process started, and when the executable on disk was last modified.
The debug report prints the same three lines in its `Install` block, as `commit`, `started` and `binary built`.
The commit is what `restart-commit` held when the process started, kept while the file's modified time has not moved.
`scripts/restart` writes that file after the new Fleet answers, so a file rewritten after the start is the restart that began this process and is read again.
The commit is absent where the file is missing or is not a full object name.
A `binary_built_at` later than `started_at` means the binary on disk is newer than the process, and a restart would run it.
Connected Bridges are not listed with a build, since neither the handshake nor the connected-client record carries one.

### Telling jobs a preview did not build

**A preview that fails to build is told to the Jobs it names, not only drawn on the Fleet panel.** Until 25 Nov 2026 a failed refresh was a red line on the panel, and no Job heard, so the owner had nobody to hand it to.
Fleet reads `Armada/preview-broke` (`docs/practices/running-locally.md`) once an interval, while a restart is still under way too, since a round can fail while the script goes again.
For each failed commit, each live Job holding a branch the block names is told once: `The preview at <commit> did not build: <error>.`, then `<branch>: <what>.` for each of its branches named.
When the block names branches other Jobs hold, it adds `Also told:` with their addresses and asks them to message each other and agree which of them fixes it.
A clash of two branches that build alone is not one Job's fault, and they are the ones who can settle it.
A Job that could not be told is asked again on the next reading.

### Offering a branch for the preview

**A Job says which branch is ready to be tried, and Fleet checks the offers together before the owner refreshes.** `offer_preview` keeps one offer a (Job, branch) at the tip the branch stands at, with one line on what it holds (`about`, at most 120 characters, required on the first offer and kept on a re-offer).
`withdraw_preview` takes it back, and with it every Ready to try card of the branch the owner has not answered.
It does so for a branch that merged and left the list too, and Fleet withdraws such a card itself once its offer is gone.
Without a `branch`, the call names the one branch the Job holds a slot on.
It is refused, 422, for a Job holding no branch and naming none, a branch the repository lacks or that is not ahead of main, an `about` missing or too long, and a `look` or `steps` that do not read (below).

**A repository with no `scripts/preview` tries in the Job's own slot.** Only this repository has a preview, so a Job of any other offers into the slot it works in: its tip and its distance from its repository's own base (the Manifest's `base:`, else `main`) are read in its own checkout, nothing merges or compiles the branch, and the offer is `ready` as it is made.
It is never on the preview list or the Refresh row, the sweep reads it in the Job's checkout against that base, and its Ready to try card says `in_slot`.
His answer on such a card goes from either Mac, since there is no build to hold its branch: only Try it is off on the Mac that does not hold the Job.
Where the holder cannot be read and this Mac can tell the repository has no preview, the answer is queued and the holder gates it; for any other card it is refused at once, as it always was.
A `request` step sends with the `server:<name>` environment of the last `server` step above it on the card.
The card's Try it runs the steps there (`try_ready_to_try`): one press runs every step in order, stops at the first that fails, and the next press starts from the failed step.
A `run` line is typed into a new terminal tab of the Job, followed by a `printf` of a marker with `$?`, since a Job's terminal is an interactive shell with no exit status of its own; Fleet reads the code from what the terminal printed.
Where each step stands is kept in memory against the card, so a restart of Fleet forgets it.

**An offer also says what the owner should look at and how to get there.**
`look` is one line of at most 300 characters.
`steps` are at most 9, because Bridge binds the keys 1 to 9, each a `say` of one line and at most 120 characters and an `act` where one takes him there.
An `act` is an id in `crates/core-model/domain/actions.toml` as the offered tip holds it, since that is the tree his preview build runs, so an act the branch adds counts; Fleet falls back to the copy built in where the tip's cannot be read.
A step that names an act the registry lacks is refused (`fleet.preview_look_invalid`, `fleet.preview_steps_invalid`, `fleet.preview_step_act_unknown`).
**A step does at most one thing besides its `say`**: an `act`, or a `run` line of at most 500 characters, an `open` address or file in the slot, a Manifest `server`, or a saved `request` named `Collection / Name`.
Each is checked as it will be used, and a step in a try that runs in the slot may carry no `act`.
`feature` names the slugs of the features the try serves, kept with the note.
An offer kept with no `look` is told so in its Job's thread, as `build_moved`, and asked to offer again with one.
A re-offer that leaves `look` or `steps` out keeps the ones it had, an empty `look` clears it and an empty list clears the steps.

**One check at a time, for the whole Fleet, in one kept worktree** at `<checkout>/.armada/preview-check`, made once and moved onto each merged commit.
Triggers that arrive during a check run it once more afterwards.
The check runs on an offer, a re-offer, a withdrawal and a move of `origin/main`.
Each offer is merged on the side with `git merge-tree`, main first and then each tip in the order offered; a conflict fails the offer that brought it in, with the files.
What the merged tree changes against main decides what is compiled:

| Changed | Compiled |
|---|---|
| `crates/` outside `bridge-native`, `xtask/`, a `Cargo.*` | `cargo check --workspace` |
| `crates/bridge-native`, `crates/ipc`, `packages/tokens` | `cargo check` of the native Bridge |
| `apps/`, `packages/` | the TypeScript typecheck (`pnpm typecheck`) |

All the offers are tried at once.
Where that fails they are tried one at a time, each on top of main and the offers that passed, and only the offer that breaks is `failed`, with the first compiler error as `why` and the files the errors name.
Every compile runs at utility priority.
A merged tree already compiled is answered from what was kept, by its tree id and what was compiled (the `rustc` version too, for the cargo checks), without a checkout or a compile; a compile that was stopped at its time limit, or never started, is not kept.

**The Job is told a result once a (branch, tip, state)**, in `told_news_by_fleet`'s voice and as `build_moved`: on the list at a tip, off it with why and the files, or that its tip moved so it is off it.
A pass is a row that wakes nothing, and a result that puts the Job's own offer off the list wakes it (owner, 10 Dec 2026).
Fleet drops an offer on the sweep when its branch moved (the Job is told), its tip is on main, or its Job has ended (nothing is said).

**`Armada/preview-offered` is what `scripts/preview` reads.** Written whole and renamed into place each time the set of ready offers changes: a line `<branch>`, `<tip>`, `<session id>`, `<about>` separated by tabs for each ready offer, oldest first, and an empty file for none.
**A refresh starts from what the owner is on.** Before the offers come the branches the running preview holds, at the tips it holds them and in the order it merged them, then the branches he picked for a build (`Armada/preview-picked`) that it does not hold, at their tip here or on origin.
Their session and about are the note of that (branch, tip), and empty where none here has one.
A ready offer of the same branch brings its own tip in place of the held one.
A held branch leaves the refresh only where its Job withdrew that tip with `withdraw_preview` (kept in `preview_withdrawn` until the branch is offered again), or where `scripts/preview` cannot take it, which it names: already on main, a conflict, or not building.
**It holds the ready offers of every Mac, not only this one's.**
Each Mac shares its own ready offers with its paired Mac (`share_preview_offers`, held as `FromMac::PreviewOffers`), and each offer carries the Mac it lives on.
The line a partner's offer adds is the same four fields, and `scripts/preview` merges the tip where it holds it and fetches origin for one it does not.
An own offer is shared only once its branch is on origin: Fleet pushes the tip to `refs/heads/<branch>` when the check passes, never forced, and a push that fails keeps the offer ready here and tells the Job once.
Where the same branch is offered on both Macs, this Mac's own wins.
**One check runs both Macs' offers together**, ordered by when each was offered and then by branch name, so the later of two that clash fails with its files and its Job is told.
Both Macs run the same rule and reach the same answer, which relies on their clocks being close.
Every linked Mac counts, asleep or on another build, since a wire that differs does not stop a branch building here.
An offer of another Mac that cannot build here is named in `left_out` with a sentence of why, and the Refresh line says so: one whose tip is neither here nor on origin, or one the check failed.
**`get_preview_offers` is what Bridge draws**: every offer with its state and its Mac, one Refresh row while a ready offer or a pick is not in the running build, and `left_out`.
The row's `branches` are what Refresh brings in, and its `keeps` the branches of the running build it carries forward, each with the title of the Job that held it last.
`in_build` is true where the running build commit's own merges hold the branch at that tip (`Armada/preview-held` where the commit shows none), or where the tip is already under the build commit, as when the branch landed on the main the build was cut from.
Git is asked once per build commit and tip.
The row's id hashes the ready set, `skip_preview_refresh` keeps it, and a different set brings the row back.
`preview_offers.changed` carries the answer whole.

**A note of each offer outlives it.**
On every accepted offer Fleet keeps one note a (branch, tip) in `build_notes`: the Job, its `about`, `look` and `steps`, when it was offered and when the owner looked.
A re-offer at the same tip updates the note and keeps the mark, and a new tip is a new note that is not looked at.
Fleet drops an offer when its Job ends or its tip lands, and the note stays, because the build the owner loaded still holds the branch.
**`get_build_notes` is the build's side of what Bridge draws**: the note of each (branch, tip) the running build holds, read from its commit's merges and from `Armada/preview-held` where it shows none, in the order the branches were offered, with the Job's title (its id where it has none), `job_ended`, `looked_at` and `verdict`, and the build's commit.
Off the preview it answers no notes and no commit.
`build_notes.changed` carries it whole, when a note is marked, when a Job whose note the build holds ends, and when the running build changes.
Fleet looks for the last two on the sweep that reads `main`, so a Job's end reaches Bridge within one sweep.
The owner has two acts on a note, each refused to a Job: `mark_build_note_looked_at` keeps the mark so the next build shows only what is new, with his verdict, `good` or `needs_work`, and `send_build_note_feedback` sends his words on it.
The first mark and each change of verdict tell the note's Job, where it is live, as `build_moved` news: `The owner says your preview note "<about>" on <branch> at <tip> is good.`, or `… needs work. His words on it follow in a message: wait for them before you change it.`
A mark with no verdict says `The owner looked at …`, and one that changes nothing tells it nothing.
Where the note's Job is live, the words reach its thread as his message, led by `On your preview note "<about>":`.
Where it has ended, Fleet starts a new Job in the same repository, running at once because the press is his, whose request carries his words, the ended Job's title, the note's `look` and `steps`, and the branch and tip.
A note, a mark or a tip Fleet does not know is a 404, `fleet.build_note_unknown`, and empty words are a 422, `fleet.build_note_words_empty`.

#### Ready to try

**Each note is also a Ready to try card in the thread of the Job that offered it**, so he answers the work where the Job talks to him.
The card is a `ready_to_try` item of `get_job_thread`, id `try:<branch>@<tip>`, drawn at the offer.
Bridge draws a card as one line at the offer once it is settled; while it is open or put off the thread draws no card of its own for it, so the first card holds it while it is the Job's first ask, and Needs you and its review sheet hold it always.
It carries the note, `in_build`, and what the offer gave the card beside the note.
`approved` is the sketch or page he approved that the branch builds, named by the offer as an artifact id or title, at a revision (the newest where none is named), with its title, form and when he approved it.
An artifact the Job does not hold is refused, `fleet.artifact_not_held`, and so is a revision it does not have, `fleet.preview_approved_revision_unknown`.
`pictures` are at most four shots of the built work, picture files resolved against the Job's checkout, which `get_repository_file` reads wherever they are (`fleet.preview_pictures_invalid`).
`words` are his words that asked for the work, at most 2000 characters, until the request record carries them (`fleet.preview_words_invalid`).
A re-offer that leaves any of the three out keeps it, and an empty list or empty words clear it.

**His answer on the card is the note's answer**, `answer_ready_to_try`, refused to a Job.
Looks good keeps the verdict `good` and tells the Job, where it is live, `The owner tried <branch> at <tip> in his preview and says it looks good: "<about>". Land it.`
Needs rework sends his words as `send_build_note_feedback` does, then keeps `needs_work`.
Remind keeps the instant Bridge worked out from his Later choice, and the card waits until then.
The notice loop brings it back at that instant, open again and drawn there, at the end of the thread.
A mark on the note from his build answers the card, since the verdict is one.

**A card's state is read in one order**: `answered` where the note has a verdict, `withdrawn` where the Job withdrew the offer, `replaced` where the Job offered the branch again at a newer tip, `later` while a reminder is ahead, else `open`.
Only an open or later card takes an answer: any other is a 409, `fleet.ready_to_try_settled`.
A card the Job's thread does not hold is a 404, `fleet.ready_to_try_unknown`, and a reminder time that has passed or does not read is a 422, `fleet.ready_to_try_remind_past`.
An offer made again at the tip it was withdrawn at opens its card again.

**A Job with an open card has one row in Needs you**, however many builds it offered, so a card in the thread reaches him as a reading page does.
The item is `ready_to_try`, derived on every read: id and `artifact` `try:<session_id>`, text `Ready to try`, since the oldest open card, so a client opens the Job's Ready to try list.
It goes once no card is open, each answered, withdrawn, replaced or held by a reminder, and it comes back when a reminder comes due.
It is answered only on the cards: `answer_waiting` refuses it, dismissing it puts away only the cards open then, so a card offered later raises it again, and `answer_items` passes it by.

### The train

**While `features.train` is on, the offered branches are cars on one train, and Fleet builds the train by itself into a kept snapshot.**
The setting ships off, and it does nothing unless the Check bay is on for the repository whose preview this Fleet builds (`manifest.md`, *The Check bay*).
Nothing here swaps: the owner swaps onto the snapshot as he swaps onto any.

- **A car boards at the commit the bay passed.** A push to an offered branch goes to the bay, and a pass moves the offer to that commit, keeping its `about`, `look`, `steps` and what it gave its card.
  The preview check then checks it with the other offers on main, as an offer is checked.
  A push that names no branch, or a branch the Job did not offer, boards nothing.
- **A moved branch stays on the list at its last passed commit.** Off the train, the sweep drops an offer whose branch moved; on it, the offer waits for the bay's verdict on the new commit.
  A red verdict leaves the car where it was, and the Job hears the errors from the bay.
- **The train is built a couple of minutes after its cars last changed**, once per set of cars, while no check runs and no car is still being checked.
  The cars are `Armada/preview-offered`, the file a Refresh reads, so the train holds what the running preview holds and what he picked as well.
  Fleet starts `scripts/restart-build train` detached at utility priority, which runs `scripts/preview --restart --keep-only --train` and keeps its record in `Armada/snapshot.status`, as a snapshot of his picks does.
  A build that cannot start while a restart, a snapshot or a swap is under way is asked for again on the next sweep.
- **A red build leaves out the car its errors name and goes again**, as a preview's does, and `--train` writes `Armada/preview-broke`, so that car's Job is told the errors (*Telling jobs a preview did not build*).
- **A car's tests run in their own lane, one car at a time.** A car is queued when it boards and when its Job offers it, and a newer tip of the same car replaces the one still queued.
  The lane runs in its own warm worktree, `.armada/test-lane`, so it never moves the bay's tree or the gate's.
  The tests are the ones the Job chose with `offer_preview`'s `tests`, else the ones the test map suggests for what the branch changed since main, as `armada check test --changed` reads them.
  A car with no test chosen and none suggested passes.
  The verdict, `waiting`, `running`, `passed` or `failed`, is kept on the build note of the car's (branch, tip), with the tests that failed and the suggested ones the Job left out, and its note and card carry it as `lane`.
  The Job is told once a verdict at a tip: the tests that failed, and the suggested tests it left out.
- **His approval does not wait for the tests, the landing does.**
  His Looks good on a car's Ready to try card is kept at once, and closes the Job's `you_approved` gate, whether or not the lane has passed the car at that tip.
  The Job lands only once the lane passed the car at that tip.
  Where it had not, the Job is told he approved the look and it lands once its tests pass, and is told to land when the lane passes the car.
  A failed lane tells it nothing to land.
  Keep on a build he swapped onto does the same for a branch whose tests have not passed at the tip the build holds: its approval is kept and its note takes his verdict.
- **He switches a car off the train**, with `switch_off_car`, which a Job cannot call.
  It takes the car off as its Job's `withdraw_preview` would: the offer goes, its open cards are withdrawn, and its tips are kept withdrawn, so the next build leaves it out.
  Its Job is told, and offers the branch again to put it back.

### Restarting Fleet

**Restarting Fleet is a `launchctl` call from Bridge, not an API command.** `restart_fleet` cannot be served by the process being restarted.
Bridge already owns bootstrapping the launchd job, so it owns restarting it, and the operation is a `child_process` call rather than a protocol operation.
It is the Restart Fleet button on the notice that says Fleet and Bridge do not match: `kickstart -k` restarts the job onto whatever `armada` is installed, hosted Jobs are reattached at boot, and a Fleet whose pid launchd does not hold is refused rather than doubled.

**A Job's item that asks him to restart settles itself once Fleet runs a build made after the item was raised.**
Fleet reads `built_at` of the kept build its own process came from, which the runtime file names, and not of whatever `builds/current` points at, and takes off a live Job's `run` item whose command is `scripts/preview --restart`, `scripts/restart` or `scripts/preview` and whose `since` is earlier, and tells the Job as a dismissal does.
An item raised on or after that build stays.

**`armada fleet start` starts the Fleet launchd holds, from whatever state it is in.** It loads the job from `<support>/<label>.plist` when launchd does not hold it, starts it when it is loaded and stopped, and leaves a running Fleet alone.
It refuses while `restart.lock` names a live restart, which starts Fleet itself.
It is the one way both Bridges start a Fleet that is down.
Fleet writes the kept build it runs as `build` in its runtime file, absent when it runs from a tree, so a Bridge can tell which side of a mismatch is off `builds/current`.
launchd runs it from one copy at `Armada/fleet/`, which no build folder names, so there it reads the build from `Armada/fleet/build`, written as the copy was placed (`docs/practices/running-locally.md`, *Kept builds*).

**Restarting onto another build is an API command, and the restart is not Fleet's.** `change_fleet_build` starts `scripts/restart-build` detached from Fleet and answers 202; `get_fleet_build` reads the outcome from the files the scripts leave.
The Fleet panel's Select and button are it (`docs/practices/running-locally.md`, *Restarting from Bridge*).
It is a different act from the one above: that one restarts the installed binary and builds nothing, and this one builds `main` or the preview and reopens Bridge.

**`kickstart -k` does not bypass the throttle.** Issued inside a live crash-restart window it returned immediately, but the new instance took 19.0 s to appear at the 10 s default.
`ThrottleInterval` 2 brings that to 2.6 s.

### The local language model

Fleet keeps a small sentence-embedding model for reading what agents write, shared by every reader
that needs one. Only while a reader in force reads with it, it is fetched once into
`~/Library/Application Support/Armada/models/` and loaded on a blocking thread after start, never
before it; with none, Fleet fetches and holds nothing. Offline or failed, Fleet says so once, keeps reading
by rules, and tries again every half hour. The model and its revision are pinned in
`adapters::language_model`, since the fine-tune on top of it is only valid for those weights: a
201 KB adapter with one head per reading, compiled into the binary from
`language_model/tuned.safetensors`. `docs/spikes/reply-asks-classifier.md` has the choice and the
fine-tune measured.

## Worktree slots

**A repository keeps a pool of permanent, warm worktrees and leases them out**,
to agents, so a build starts from the last one's
`target/` instead of from nothing. Each slot is a checkout at
`.armada/slots/slot-<n>`, beside `.armada/worktrees/` and never inside it, and
the Manifest's `setup.worktrees` says how many there are — [Manifest](manifest.md), *How many
worktrees a repository leases* — until a person changes the pool on this machine.

> **Rule.** The pool is the cap. With every slot held, a lease waits and says
> so; it never cuts another tree.
> Why: on 2 Oct 2026 twenty-six agent worktrees each built the workspace cold
> on a machine already loaded past 20 on 18 cores.

| Act | What happens |
|---|---|
| Lease | Takes the first free slot and points it at the branch. **A branch that exists here, or on `origin`, is checked out at its own tip and never moved**; a name nothing has is cut from the freshly fetched base with no upstream. Removes everything untracked except `target`, `node_modules`, `.gitnexus` and whatever `setup.seed.paths` names. Each `setup.seed.paths` entry the slot lacks is cloned from Fleet's warm build of the base where one is ready, copy-on-write where the volume does it — [Manifest](manifest.md), *Seeding a worktree's build* |
| Release | `armada worktree release` is refused while the tree has anything uncommitted, or HEAD has commits the lease's branch, the remote and the base all lack. A commit on the branch is enough and a push is optional: HEAD is detached where it stands and the branch keeps its commits. Where a warm build of the base is ready, the `setup.seed.paths` folders are moved out for the next lease to clone afresh; otherwise the build stays. Every build folder left is trimmed to the build output ceiling |
| Merged | When the pull request from a branch a slot is leased on merges, Fleet marks the slot free and tells the holder nothing, since the merge word already woke it (owner, 10 Dec 2026). **When that Job's turn then ends with nothing queued, Fleet gives the slot back** if HEAD is still the merged branch, or detached on a commit the base has, the tree is clean and every commit is on a remote or the base. Another branch checked out is new work, and the slot stays. So does a branch the base does not hold whole, whose name was reused for the next pull request: that slot is not marked free either. A dirty tree or commits on no remote or base keep it too, and the holder gets one row for each, naming it, which wakes nothing. The branch is never deleted. Kept in the store, so a restart repeats nothing. Only a hosted Job's slot is given back |
| Park | Commits everything uncommitted, untracked files included and ignored ones not, to the slot's branch under a `WIP:` message, then releases. Never pushes. A clean slot is only released. Never refused for where HEAD points: a checkout on another branch than the lease names is committed there, and one on no branch or on the base, holding files or commits no branch has, gets a `kept/slot-<n>-<holder>` branch cut at HEAD (a number after it where the name is taken); a clean one holding nothing is only released. Refused while a take or release is under way. It answers with the commit and the paths it took |
| Lease an existing branch | Puts a slot on a branch that exists, at its tip, so work parked there continues. Waits while every slot is held, as Lease does. Refused for a branch that does not exist here or on `origin`, and for one another checkout already has, naming where. A slot whose holder is gone and which is clean is taken back for its own branch; one holding uncommitted files is not. `armada worktree lease --existing <branch>` |
| Status | Every slot, the branch checked out in it, who holds it and for how long. **The branch is the one git has checked out, not the one the lease was cut for**: where a job moved off it, both are said (`follow-up (leased as feature)`), and `detached` stands for a checkout on no branch. Bridge's Cleanup draws the same reading as one tile per slot, with whether every `setup.seed.paths` entry is on disk in it (warm) and how many commits the base has that it does not |
| Add | One more slot, numbered lowest-unused and not made until a lease makes it |
| Remove | The slot named, and only a free or unmade one, never the last. A made one's checkout goes by `git worktree remove`, which refuses one holding anything uncommitted; held, stranded and busy slots are refused by name. The other slots keep their numbers |
| Rescue | On a stranded slot only, on a person's press or on Fleet's own where the last holder is gone: starts a Scout that reads the slot's checkout, and keeps its Finding against the slot. Then the person chooses Scrap or Stash below |
| Scrap | Discards the uncommitted files, puts the checkout back at the base and frees the slot. Bridge's confirm names the uncommitted files and the commits that exist only in the slot. The branch is deleted only where the base holds every commit on it; otherwise it is kept, and the answer says so |
| Stash | Commits the uncommitted files to the slot's branch, pushes the branch to `origin` under its own name, and frees the slot. Refused on a checkout on no branch or on the base, and where there is no `origin` |
| Close, open | A closed slot is never leased until it is opened. A holder keeps one closed under it until its lease ends, and it stays closed after |

**Bridge's Cleanup list is kept from file events, with a deadline.** Fleet keeps the list and
reads it again behind Bridge's asking: for the slots the file system named (a slot's git
directory, its lease record, the base branch's ref, the work tree of a free slot, never a held
slot's, whose builds write thousands of events a minute), and for every slot every 10 seconds.
**The list is never wrong for longer than 10 seconds**, which is the owner's bound (15 Oct 2026);
a change an event announces shows in under three. What no event announces is a holder dying,
another process changing the pool's size, and a branch deleted from under a free slot's commits.

**A lease takes the slot's branch first and writes its record last** (16 Oct 2026). A made slot
read in between has files and no record, so it would read as stranded with no holder: a reading
made while a take or a release holds the slot's lock says busy instead. The record is watched so
the read after it is corrected, and a slot lease or release Fleet enters on the timeline is
answered from a read begun after it: Bridge reads the list again on that fact and on nothing
else, so a list from before it would stay on the screen.

**The 10-second read asks `git status` of a free slot only where the watch cannot vouch for
the last answer** (16 Oct 2026). `git status` was the expensive part of it: about four a minute
per repository here, and up to 71% of a core each in a large work repository. HEAD, the refs and
the record are read in process every time. A free slot's status is asked again where its work
tree was not watched before this read, or its watch heard it, or events were lost (an error, or
a rescan flag), or the stream restarted (a slot was added to it or let go of, and the events of
that moment are the ones it drops), or something changed under `target`, `.gitnexus` or
`node_modules` that the repository does not ignore, or the repository's `info/exclude` changed,
or this adapter acted on the pool. A pool the file system would not be watched for asks every
time. Nothing is asked on a timer beyond these, so a watch that silently stopped reporting would
leave a free slot reading as it did until one of them; the global ignore file is not watched.
`docs/spikes/032-what-moves-when-a-slot-changes.md` has the measurements.

**An agent's lease is held for a process, recorded beside the slot as its pid
and start time.** The command that leases exits at once, so a lock held open
could not be the holder; the `flock` on `slot-<n>.lease` only makes one take or
release at a time. The holder is the first process above the command that is not a shell
— an agent's job, or the terminal a person typed in — so a subshell or a
pipeline between the two does not become the holder. **A job Fleet hosts is
the exception**: Fleet ends and resumes its process when it moves slots, so
`armada worktree lease` there holds for the job's id, read from
`ARMADA_SESSION`, and is given back when the job closes.
**A terminal agent's lease also records the agent job it ran under**, read from the environment the agent sets in each command it runs, so the pool says which Job holds a slot a process holds.
A lease taken by hand, or before this was written, names none.

**Every lease and release is also written to the slot's history**, `slot-<n>.history` beside the record, by the pool in whichever process writes or clears the record, so one an agent took with `armada worktree lease` is in it though Fleet never heard.
It is kept thirty days, and `get_slot_history` serves it with the checkouts the slot's own `HEAD` reflog holds (`docs/practices/protocol.md`, *A bay's history*).

**Fleet reclaims build output on its own, well before the disk is full.**
A build folder is any directory named `target` within three levels of a checkout that holds the `CACHEDIR.TAG` Cargo writes or sits beside a `Cargo.toml`, so `crates/bridge-native/target` is swept like `target`.
Cargo writes the tag only into a folder it creates, so a workspace's target is found from its `Cargo.toml` too (armada-1grm).
The checkouts are the main one, the slots, the bases, the land trees, the preview, the Job and agent worktrees, and every worktree git lists for the repository, wherever it sits.
Every build sweep trims all of them, and a free slot also sheds by age: its incremental caches after two hours unbuilt, the whole folder after a day.
**Dead object files go first, on the hourly trim and before any pass under pressure.**
A debug build on macOS keeps its debug info in the loose `.o` files in `deps/`, and every incremental rebuild links its code-generation units under new names that nothing removes: in one slot, 48,062 of 48,830 were named by no binary, 110 GiB in one folder.
Fleet reads the symbol table of each binary of a profile (`nm -ap`, the N_OSO entries) and removes the objects none names, in every build folder of every checkout, held slots, the main checkout and the preview included, since a dead file is dead whoever holds the slot.
It leaves a profile alone where any binary cannot be read, where it has no binary, or where a build holds cargo's lock; and it skips a profile whose `deps/` has not changed since the last prune.
`armada disk reclaim` and the Vitals page's Cleanup (`clean_disk`) do the same, and the Cleanup then runs the pass below whatever the free space, stopping at the floor plus twenty gibibytes.
At start and every minute after, Fleet reads free space under each served root, and under `limits.diskReclaimFloorGib` (100 GiB) it drops, until free space is twenty gibibytes over the floor: incremental caches of folders not built in the last hour, oldest first; whole folders of checkouts whose HEAD the base already has; whole folders of free slots; whole folders of held slots unbuilt for six hours.
The main checkout's and the preview's folders lose only their incremental caches, since the running Fleet and Bridge come from them, and a folder a build holds the lock of is never touched.
The hold floor, `limits.diskFloorGib`, is thirty gibibytes: measured on 13 Nov 2026, free space fell 50 GB an hour at the peak, and ten was ten minutes of runway.
When free space falls under it, Fleet writes a row on the thread of the Job holding the most slots, saying which of them are clean and pushed, once a shortage, for the person to give back; it wakes nothing and nothing is given back for it (armada-mo5v; owner, 10 Dec 2026).
The owner's decision of 13 Nov 2026, `.armada/documents/disk-reclaim-policy.html`.

> **Rule.** A slot whose holder is gone is taken back only when its tree is
> clean and every commit on it is on its branch, the remote or the base. Otherwise it stays held, and a lease
> waiting for a slot names it.
> Why: a slot is reused, and reuse must never be what throws work away.

> **Rule.** A lease never moves a branch that exists, here or on `origin`,
> away from its work: it checks the branch out at its own tip, and only a name
> nothing has is cut from the base. **The one move is forward**: the lease
> fetches the base first, and a branch whose tip the base already holds is
> fast-forwarded to it, so an agent never has to update a slot it was leased.
> Why: resetting a branch to the base orphans its commits, and on 13 Oct 2026
> a lease did exactly that to a pushed branch in a slot whose holder was
> gone. It survived only because it was pushed.

**A person's changes to the pool are this machine's, and outlive Fleet.** Add,
remove, close and open write `.armada/slots/pool` beside the slots' own
records, which is never committed; `armada worktree lease` and Fleet both read
it. Once a slot is added or removed, that list stands in for `setup.worktrees`,
which stays the size a fresh machine starts at. Bridge's Cleanup offers each act
in the panel of the slot's tile, and `change_slot_pool` is the act on the wire.

### Cleaning up from the grid

**Cleanup is one grid of tiles, and a press on a tile opens the panel that manages that worktree.** A bay is a tile.
There is no list below the grid and no act on more than one tile: `armada clean --everything` is the one bulk act, and nothing on a screen reaches for it.

| In the panel | Offered |
|---|---|
| What it holds | One row per reason Fleet holds the worktree, in git's words: uncommitted changes, unmerged commits with what they are not on and their tip, a locked worktree, an unknown base branch, a failed `git status`. A worktree holding nothing shows no row |
| Release | On a slot an agent job holds, which offered only Close slot before. The confirm names the holder, with its pid on a tooltip, and the branch, then commits the uncommitted files to the branch as a WIP commit, releases the slot and keeps the branch (a detached or base checkout gets a `kept/` one, and the receipt names it). The holder shown is sent, and a slot re-leased since is refused with `fleet.slot_holder_changed`. The job's process is not touched. **A bay a Job Fleet hosts holds is released the same way, with the Job's id as the holder** (`HostedSession` in the bay's reading): Fleet parks it as a close does, which ends everything still running in the slot, so a Job whose turn is running is refused with `fleet.slot_session_working` (*Pull Request Panel Design is working*) and nothing is ended. An idle Job's process is let go as a tune lets it go, its slot and branch rows on the ledger are given back, and its next message resumes it without a bay. A Job Fleet does not host is not this path |
| Close, Reopen, Remove, Rescue | A bay's own, as above. Its Finding, and Scrap, Stash and Pick up, are in the same panel |

**What an act did, and what Fleet refused, is said in the panel and never on the tile.**
A tile says its state and its figures, each named on hover.

### Rescuing a stranded slot

**A stranded slot is work its holder left and nobody has looked at.** Rescue
sends a [Scout](scout.md) to read it, and the bay offers a way into what it
found, which opens in Bridge's trailing sheet. Scrap, Stash and Pick up are in that
sheet, and are Fleet's acts, run on the press that asks. The Scout has no tool
that writes, so it never does any of them.

> **Rule.** A Scout reads a stranded slot on a person's press, and on Fleet's own
> once a stranding where the last holder is gone and none could be told. Its
> Finding is kept against the slot, not a Studio.
> Why: a stranded slot's holder is gone, so nothing else owns the Finding, and
> it has to survive a Bridge reload to be there when the person decides. The
> owner decided on 13 Oct 2026 that a gone holder is not waited on for a press.

> **Rule.** A stranded slot's last holder gets one row, when it is a Job
> that is still open, and no Scout reads the slot over it. The row wakes
> nothing, so the slot waits for his Rescue press (owner, 10 Dec 2026).
> Why: that Job knows the work and can commit, push and release it, which
> a Scout's reading cannot.

A Job that turns the tell down in prose is meant to reach the owner as a `refused:` item. That
reader is built and not in force (`docs/spikes/tell-refusal-reader.md`), so today a refusal in prose
raises nothing.

**The last holder is the Job the slot was held for.** A Job's lease names it by id. A slot a
process held names the Job whose process tree that process was in, which
Fleet wrote on the lease record while the process lived. A holder the record
cannot name, as a terminal Fleet does not host, leaves none.

**Gone is every holder that is not an open Job.** That is a Job that
ended, a Job Fleet no longer holds and a slot with no last holder. A Job
Fleet cannot reach counts as gone.

> **Rule.** Fleet acts on a stranding once, and a Fleet restart does not repeat
> it.
> Why: a second message to a Job that is already finishing, or a second
> Scout for the same work, spends a turn and decides nothing.

**One Scout reads at a time.** Fleet starts the next stranded slot's Scout when
the one reading ends, so a Fleet that comes up on several does not start a model call
for each at once. What Fleet did is kept in `slot_strandings`, one row a slot for the
stranding it names (its branch and when its lease began), and the bay shows when its
holder was told.

> **Rule.** No act runs while a Scout is reading the slot, and a Finding
> is of the commit the slot was at. A slot that has moved off it shows none.
> Why: the Finding describes one state of the work, and an act on another
> would be decided on a description of something else.

**Each commit on the slot's branch says where else it exists.** Fleet asks git per commit: on a
remote branch (`git branch -r --contains`), else on the local base (`git merge-base
--is-ancestor`), else only here. The Finding lists the ones that exist only here first, and the
Scrap's confirm names those.

**Pick up starts a Job on the work.** It stashes as Stash does, which commits the
uncommitted files to the slot's branch and pushes it, and frees the slot. Fleet then
starts a Job titled `Continue <branch>` in the repository and sends it a first
message of the branch and the Finding's items, in the voice of Rescue.

> **Rule.** Pick up is offered on an Unfinished Finding, or one with no verdict, and
> Fleet refuses it on Scraps.
> Why: leftovers have nothing to continue, and a Finding with no verdict is one the
> person cannot tell.

`armada worktree` and its forms are in `../practices/running-locally.md`,
*Leasing a worktree*.

## Ports

Each repository's main checkout claims a contiguous span of ports, held while Fleet runs; servers draw from it. Fleet's own listener claims a single port the same way, out of the same range.

**A workspace Verify claims a span of its own, sized from that workspace's `armada.yml`, for the life of the Verify.** Its commands resolve `${port.NAME}` against that span laid over the main checkout's: a name the root alone declares is the root's number, and a name both declare is the workspace's.
The span is kept under a key naming the workspace's directory that no repository's own key can equal, so a repository served at that same directory keeps its span through the Verify, and a row a crashed Verify left is reconciled at boot, released at shutdown, and replaced by the next Verify of that workspace.

> Why its own span, not the root's grown: a span is contiguous, so growing one re-picks it, and that moves a port a server in the main checkout is already bound to.

### The range

`Port range base` and `Port range ceiling` are settings.
The ceiling is **detected at daemon start from the platform's ephemeral port floor, minus one** — `net.inet.ip.portrange.first` via sysctl on macOS, `net.ipv4.ip_local_port_range` in `/proc` on Linux — with `32767` as a fallback if the read fails rather than as the value.

A constant stores the answer instead of the rule.
`32767` is one below Linux's ephemeral floor; on macOS, whose floor is 49152, it reserves roughly sixteen thousand ports the only supported platform will never use.

**Never guess high.** A ceiling above the real floor hands out spans the kernel will also assign, which is the collision class the ceiling exists to prevent.
Detection supplies the default; an explicit setting still wins, so a lower cap survives and Doctor has a value to show.

This is the first place Armada reads a kernel parameter. Where that dependency belongs is tracked in `../contracts/adapters.md`.

### Claiming

A claim names a checkout or Fleet's own listener, so who holds which span is a query rather than an inspection of directories.

**A bind-and-connect probe gates every hand-out**, and it is load-bearing rather than defensive.
Why: teardown that silently failed, teardown never declared, and a process outside every tree are indistinguishable to the store.

### Fleet's own listener

**Fleet claims the port it serves on.** It was a constant, and the constant is why two Fleets could not run on one machine: both bound the same number and the second stopped at `Address already in use`, which is what stopped a development Fleet running beside the owner's.

> **Rule.** Fleet claims its listener port before it binds, and publishes the port read back from the bound listener.
> Why: the claim is what stops a second Fleet taking the same number, and reading the port back from the listener rather than from the claim is what stops the runtime file naming a port nothing is listening on.

> **Rule.** The claim is taken after Fleet has refused a repository it cannot serve, and given back when Fleet stops.
> Why: a claim taken before a refusal would have to be given back, which is the reason the bind already happens after it.

**Two Fleets on one machine are two homes, so neither can read the other's claim.** A store is found through `HOME`, so what keeps their ports apart is the probe rather than a row either of them can see.
A Fleet starting over a claim its own crash left behind takes that port up again where the probe agrees nothing is on it, and gives the row back and picks another where something is.

Starting a second Fleet over a **live** one is a different act and stays refused; the runtime file is what refuses it, and this section is about two Fleets with different homes and different stores.

### Servers

Fleet holds a Manifest's server Commands — the ones with `serve`, which [Manifest](manifest.md) defines. A person starts one from Bridge; a Job starts one through Fleet's MCP tool.

> **Rule.** Fleet runs at most one instance of each server Command per checkout, and hands a second request the running one.
> Why: the agent that asks second must not start another on the same port.

A server runs in a checkout of the repository `?manifest_id=` names — its main checkout, a worktree of it that `start_server`'s `checkout` names, or a Job's slot — and uses **that checkout's own span**.
A Job's agent that names no `checkout` is served on the slot its Job holds, read from Fleet's record of the lease; with no slot yet it gets the main checkout. A Job's slot is never named by path.
It stops on Stop, when it exits, or when its slot is given back; Fleet stopping does not stop it.
When Fleet stops, the span of a checkout with a server up is kept, so the next Fleet holds the server's ports; every other span is released.

> **Rule.** A port span is claimed per checkout, never per repository.
> Why: a repository has more than one checkout and each declares the same `ports:`, so one span between them is the number two servers bind.
> On 22 September 2026 a worktree took the main checkout's port and the address kept answering, with another branch's app behind it.
**A server outlives Fleet.** It leads a session of its own, so a restart — launchd booting Fleet out and in again — leaves it serving on the same port, writing the same log.
Fleet holds its servers in memory, so beside each running server's log it keeps a record of its process group and of the row it showed, removed when the server stops.

> **Rule.** When Fleet next starts, it holds again each server a Fleet left running whose checkout is still there, with the same id, ports, links and log, serving, and ends the rest.
> Why: the Job sees the server it started, and a server nobody holds keeps its port with nothing to stop it.

> **Rule.** Fleet never ends or adopts a process without confirming it is still the one it recorded.
> Why: a pid the system has since given another process must never be killed.

A server whose record was written before its `ready` passed is held starting, and `ready` is asked again as for a fresh start.
Fleet is not the parent of a server it took back, so it cannot wait on it.
It asks after the process every two seconds, and a group that is gone is a server that ended, as an exit is.
Stop ends the group as it does for any server.

#### Which checkout answers, and how far behind it is

Every answer that names a server says which checkout serves it — its path, and its branch where Fleet can read one.
A name and a port are not enough: another checkout of the same repository declares the same number, and before each took a span of its own the address answered whichever bound first.
On 22 September 2026 five agents were told to watch one address and one of them photographed another branch's app.

> **Rule.** A held server carries the checkout it runs in on every answer and every event.
> Why: the failure is not the collision — it is that the address keeps answering, so nobody looks.

When Fleet brings the main checkout forward, every server held on that checkout is told how many commits landed under it, and says so.

> **Rule.** A server whose checkout moved on says how far behind what it serves is, and is never restarted for it.
> Why: restarting under somebody mid-look is worse than telling them. Telling is the floor; pressing is theirs.

A server that falls over on its own leaves its address behind, and the next binder takes it within a second.
Fleet probes the port as the server ends and says on the row where something else is answering there now.

**A Fleet holds the Manifest it resolved at startup.** A server added to `armada.yml` since is declared by the repository and unknown to this process, so the refusal names when Fleet last read the file and whether `commands` changed in that read — the list on its own reads as the repository's answer when it is this process's memory of it.

### Runs

A run is several servers Fleet already holds, started through the one server path above, so a run's ports, logs, `server.*` events and stops are every server's.
It adds the grouping and nothing else: its process output is `observe_server`'s, addressed by `server_id`. There is one instance per checkout and run, which follows from one per checkout and server.
The wire is `docs/practices/protocol/a-repositorys-app-run-from-bridge.md`.

**A run is re-read from the tree's `armada.yml` with Kit's copy laid over it each time it is listed, started or stopped**, so a run saved a moment ago starts with no Fleet restart.
Only runs, their servers and ports come from that read; Checks and workflows stay as booted.
A Job's worktree reads its own file, so a Job that adds a server can run it.

**A draft run is made from the repository's remembered dev servers, its `package.json` and a uvicorn app.** Saving it goes into Kit's copy only ([Kit](kit.md), *A repository's armada.yml*).

**Names the booted Manifest did not know widen the checkout's port span.** It widens in place where the ports after it are free, else moves when nothing is up, else refuses.
Booted names keep their offsets, and a port a live server is on is never handed to another name.

**Fleet finds where a process expects a sibling's port**, a `localhost` port in its folder's config or a refused connection in its log, and remembers it as a link.
A person can pin the port, and a pinned server starts on exactly that number or is refused where something holds it.

### Compose

Armada resolves the repo's compose files, rewrites every published port into the claimed span, and feeds the whole document on stdin, never to disk. The Docker adapter does the rewrite.

**Refuse any published port Armada did not place.** Rewriting is what makes refusal possible. Under environment interpolation Armada never parses the document and so can refuse nothing.

Two failures follow — a service nobody parameterised binds its base port in every worktree and reads as flakiness rather than as a missing line, and a correctly parameterised file still collides, because the fallback value *is* the collision port and fires whenever the variable is absent.

Traps, all measured: compose overrides append rather than replace, and the fix is silently ignored below Compose 2.24.4, which is why the resolved document is transformed in memory.
Container-side ports must be distinct across services.
Unknown, unparseable and range-valued published entries are all `bad_config`.

### Teardown, then release

Teardown is partitioned by process tree rather than offered as alternatives.

| Covers | Mechanism |
| --- | --- |
| Anything Armada spawned that stayed in its tree | Process-group kill. No declaration, no adapter |
| Containers | The Docker adapter |
| Anything handed to another supervisor | A declared Command, on the Manifest |

In-tree means a `setup.run` that backgrounds a dev server, a Check that leaves a child, a Command that forks. Another supervisor means `launchctl`, a systemd unit, or a deliberate double-fork.

A group kill cannot reach containers: `docker compose up -d` returns immediately and the containers are children of the Docker daemon, a different tree.

**Release is gated on teardown.** An undeclared supervisor-held process holds its port past release, the probe refuses that span, and the range loses it.
How a person learns the range is degrading is open (see Open questions).

## Where Fleet's behavior is actually documented

Each piece of Fleet's behavior lives where it is specified:

- Memory and disk resource gating before a Check — Limits, above
- A Job's state, ledger rows, plan and rail — [Job](session.md)
- A Judge's reading of a Job, on the person's press — [Judge](judge.md); a workflow's steps as a soft rail — [Workflow](workflow.md)
- Secrets brokering (an agent never holds secrets directly) — [Kit](kit.md), [Manifest](manifest.md), Secrets
- VCS push, pull request and merge, the sole actor touching Git credentials — [Job](session.md), *Acts on a pull request*
- Schema migrations applied on startup — `../contracts/system-architecture.md` section 5, [Kit](kit.md), Upgrade
- Structured JSON logging — `../contracts/system-architecture.md` section 4
- Own health status — [Doctor](doctor.md), Fleet module
- What a repo may declare about ports, Check timeouts and teardown — [Manifest](manifest.md)

## Open questions

- **[fleet-checks-runner-sweep-timing]** Does the sweep for orphaned process groups left behind by a dead `checks-runner` run at Fleet start, on a timer, or both?
  If Fleet stays up while `checks-runner` dies, nothing sweeps until the next restart under the current design.
- **[fleet-time-limits-on-a-loaded-machine]** Should a Check's budget stretch with load?
  Measured 20 Nov 2026: a Check was stopped for time three times while it was still compiling, at a load over 28 on 12 cores.
  Since then a loaded machine lets one Job's builds run and holds the others stopped, and never holds a Check's, so a Check's budget counts only time it runs and it competes with one Job's builds instead of every Job's ([Manifest](manifest.md), *Builds take turns on a loaded machine*).
  What is left: whether one Check beside one Job's builds still outruns fifteen minutes, which the next loaded afternoon will show, and if it does, whether the answer is a longer limit or one that stretches with load.
- **[fleet-port-range-degradation-visibility]** How does a person learn the port range is losing spans?
  An undeclared supervisor-held process holds its port past release, the probe refuses that span, and the range loses it — nothing currently surfaces that degradation.
- **[fleet-self-restart-limit-setting]** What happens to the *Fleet self-restart attempt limit/backoff* setting, given that launchd cannot implement a cap or a backoff curve?
  The setting describes behavior the supervisor does not offer.
