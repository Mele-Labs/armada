# Installing the Claude Code mod

**Part of:** [Job](../session.md).

```
claude plugin marketplace add "$HOME/Library/Application Support/Armada/mod"
claude plugin install armada@armada-local
```

**Fleet keeps its own copy of the mod** in that folder.
`scripts/restart` copies `plugins/` into it from the tree it builds, so the mod is as new as the Fleet and a pull on the checkout changes nothing a job loads.
An installed app carries the mod too, in `Contents/Resources/mod` beside `Contents/Resources/bin/armada`, and its Fleet fills the copy from there when it starts and whenever the bundle's `armada/.claude-plugin/plugin.json` differs from the copy's, so an update to the app is an update to the mod.
The copy is made beside the folder and renamed over it, so a job never reads half of one.
A tree with no `plugins/` leaves the old copy and warns.
A Fleet that is not an app's, run from `~/.cargo/bin`, has no bundle and keeps the paths above.
Whatever compares a job's reported mod version with the installed one reads `Armada/mod/armada/.claude-plugin/plugin.json`.

**The restart then updates the installed plugin**, so a terminal job has the new mod ready to load: `claude plugin marketplace update armada-local`, then `claude plugin update armada@armada-local`.
The CLI caches the plugin by version and moves the cache only on those two commands, so a change to the mod bumps `MOD_VERSION` and `version` in `plugin.json` together.
A `claude` that is not on `PATH`, or an update that fails, is one warning line and the restart goes on; `--dry-run` prints the two commands.
A terminal job picks the new mod up when the person runs `/reload-plugins` in it, and nothing Fleet does reaches into that process ([A mod that is out of date](a-mod-that-is-out-of-date.md)).

**Fleet runs these two commands itself on request.** `install_agent_mod` (body `{"requested": true}`; `false` is a 422) fills the copy from the app's bundle, or with `scripts/sync-mod` from a served repository that holds `plugins/` when there is no bundle and the copy is missing, runs the two commands with each stopped after two minutes, and answers with the CLI's own words: `installed`, or `failed` with the step that stopped.
Nothing else starts it.
Onboarding's *Import* uses it, beside `list_import_folders` and `get_import_runs`, which read a person's past sessions (`crates/ipc/operations/`).

**A hosted Job loads Fleet's copy whether or not the person installed it.**
Fleet starts every process of a Job it hosts with `--plugin-dir` on `Armada/mod/armada`, so a Mac where nobody ran the two commands still gets the mod's task list, job id note, subagents and skills in its Jobs.
Beside an installed copy the CLI loads the mod once, this copy winning, so a hosted Job runs the mod as new as the Fleet (measured on 2.1.292, 2.1.308, 2.1.310 and 2.1.312, 29 Oct 2026).
Fleet fills the copy before the launch: from the app's bundle where it is an app's, and otherwise, where the copy is empty, with `scripts/sync-mod` from a served repository that holds `plugins/`.
**On a Mac with only the app, that is every repository.**
A person with no sign-in, no Kit and no `armada.yml` has the mod's skills, subagents and hooks in a Job, and the acts its rules name at the door ([A Job that came up without its tools](a-job-that-came-up-without-its-tools.md)).
What a person's own plugins and a repository's own skills add is theirs and is not carried over.
A launch Fleet cannot fill starts without the mod.

**Where the person enabled the official rust-analyzer plugin, a Job's process runs a quiet copy of it instead.**
The official plugin runs `cargo check --workspace` when rust-analyzer starts and on every save the agent makes; one night that cost 6,234 compile CPU seconds for 5 errors handed back.
Fleet writes `rust-analyzer-quiet` into its support folder, passes it as a second `--plugin-dir`, and turns the official one off in the process's `--settings`; the copy starts rust-analyzer with `checkOnSave: false`, which a `rust-analyzer.toml` does not do (it leaves the compile at start-up).
A Mac whose `~/.claude/settings.json` does not enable the official plugin gets no new server, and the Operator, the person's own editor and terminal sessions are unchanged.
A Job that still came up without it is marked and mended once ([A Job that came up without its tools](a-job-that-came-up-without-its-tools.md)).
A terminal job still loads only an installed copy.

**A hosted Job a restart of Fleet left running moves onto the new copy by itself.**
A process Fleet adopted across the restart keeps the mod it loaded when it started and reports it once, so no report says it fell behind.
The sweep that already walks every hosted process between turns, every thirty seconds, compares the version each Job reported with the `version` in the copy.
A Job whose version is older has its process let go, as a quiet spell lets one go, once it has no turn running, none on its way, no question waiting, and no subagent or background task working.
Its next line, from the person or from Fleet, starts the replacement, which resumes the conversation on the copy.
A Job with a turn running waits for it to end, so no turn is cut, and the sweep asks again.
A Job that is paused or waiting to be moved into a slot is left as it is, since the move and the resume start a process that loads the copy.
A Job that reported no version is left too: its process may not have said so yet, and one that came up without the mod is the mend's.
The move is once for each version of the copy, so a replacement that still reports an older one does not loop, and a newer copy is a new reason.
**Fleet starts no replacement and says nothing in the thread**, so an idle Job spends no turn on the move: a word to start one would cost every idle Job a resumed turn on each refresh.
The move reaches only a process that is still up, since the quiet spell has already let the rest go.

**The mod ships an output style, `Armada`** (`plugins/armada/output-styles/armada.md`), found from the folder with no entry in `plugin.json`, and picked with `/output-style` as `armada:Armada`.
It keeps the coding instructions (`keep-coding-instructions: true`), states the job rules and sets plain, concise replies.
A hosted job needs it no more than it needs the rules in its prompt; it is for a terminal job of a person who has no style of their own.
It ships a second, `Operator` (`plugins/armada/output-styles/operator.md`), which Fleet pins in the [Operator](../operator.md)'s launch settings as `armada:Operator`, so no Job's rules reach it through a style.

**The mod ships a fleet of subagents** (`plugins/armada/agents/`), named `armada:` and the type, so a job in any repository can hand a decided change to `armada:mechanic` on `sonnet` or a test run to `armada:test-runner` on `haiku`.
The job rules say to prefer the repository's own types first.
Each preloads the mod's skills its work needs (`plugins/armada/skills/`): `armada:reading-a-brief`, `armada:verify-before-done` and `armada:root-cause`, so a rule like "reproduce first" is written once.
The mod ships `armada:armada-mods` too, for a Mod Job in the mods folder, which reads no repository's skills; this repository's `.claude/skills/armada-mods` is a link to it.
`docs/practices/subagents.md` has the fleet, the model each runs on and the skills each preloads.

It loads in a Judge call and a scout too, since they read the person's user settings.
Fleet starts each with `ARMADA_DRONE=1`; the mod reads it and reports nothing, so only the person's own jobs reach the ledger ([spike 23](../../spikes/023-does-a-user-installed-mod-load-in-a-drone.md)).
