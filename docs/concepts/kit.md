# Kit

**What it is:** The tool set you bring — Skills, MCP servers, sub agents, Agent files, Plugins, Commands, the allowlist, the models list. Holds defaults a Manifest may extend or restrict.

---

**Kind:** Entity.

Defines Kit — the tool set you bring. Companion to `../contracts/configuration.md`.

**Guild is retired from the lexicon.** It was two concepts wearing one name, split into Kit and [Machine](machine.md).

## What it is

The tool set you bring: Skills, MCP servers, sub agents, Agent files, Plugins, Commands, the allowlist, the models list.
Settings **plus** onboarding, not an occasional-visit config screen.
Kit is where your tooling gets set up in the first place (Init), and where you return to edit it afterward.

**Two tiers.** Kit holds your defaults; a [Manifest](manifest.md) holds its own version; they merge with a strategy and a resolution order. **Kit rows are the only ones with a Manifest tier.**

**Kit sets defaults a Manifest may extend or restrict — not a ceiling a Manifest may only narrow.** Nothing above the Manifest constrains anything; the config direction rule is withdrawn.

## Scope

The machine's AI tool set and defaults, and everything in `../contracts/configuration.md` tagged "Kit only" or "Kit → Manifest."

Resources, timing, interface and notification routing are **not** here — those are [Machine](machine.md).
Setting up your *first project* is also out of scope: a Job starts on any folder, and [First-run onboarding](../journeys/first-run-onboarding.md) is the journey that opens one.

## Kit's two homes

**Kit has two homes and says which is which, decided with the owner on 18 Sep.**

| Home | Whose | What Armada does with it |
| --- | --- | --- |
| The harness's own — `~/.claude` for the first adapter | The person's. It is what every other tool they use reads | **Reads it**, to show it. Writes only what the person brings from the shared home ([The shared home, retired](#the-shared-home-retired)); an edit made in Kit writing into it is [not built](#push-to-claude) |
| `~/.armada` | Armada's own | Makes it, reads it, writes it. Workflows, and since 5 Oct 2026 the allowlist (`allowed-commands`); and anything with no counterpart in a harness |

**Neither is authoritative over the other's idea of anything**, which is what makes two homes survivable where the issue that raised this feared they would not be.
Nothing in `~/.armada` overrides a skill; nothing in the harness's home names a Workflow.
A row Kit draws is labelled with the home it came from, so a person can always tell what they are looking at and where to go to change it.

**One home was the alternative and was refused.** Putting everything in the harness's home would mean Armada writing into a directory it does not own for things that are Armada's alone rather than only for a person's own edits.
Putting everything in `~/.armada` would mean copying a setup that already exists — the drift the owner refused when he decided write-back, because two copies drift the moment either is touched and nobody can then say which a Job ran against.

**Workflows are the first thing read from `~/.armada`.** Fleet makes the folder, with `workflows/` inside it, when it starts.
A definition in `~/.armada/workflows/` replaces the one Armada carries and a repository's own `.armada/workflows/` one with the same `workflow_id`, in every repository on this machine, and says so where it hides a repository's that differs.
**One kept for a single project goes in `~/.armada/workflows/projects/<project-id>/`**, applies to the repositories that project holds, and replaces Kit's own for every project, so yours leads and the narrower of yours leads among yours.
[Workflow](workflow.md) holds the rule. #425.
**A definition added to the folder while Fleet runs is read without a restart**, whether a person wrote it there or a Job on your words saved it for them with `save_workflow`; Kit's scope is what such a Job writes when you ask for a workflow every repository on this machine should have.
Bridge's Workflows page lists a Kit file under Yours, beside the carried and repository ones, and writes one the same way, with scope Kit.

**Review tools are the second.** `~/.armada/review-tools/` holds one `.md` file for each review tool or explanation a person defines for every repository on this machine: front matter naming `kind` (`tool` or `explanation`) and `name`, then the prompt.
Kit's replaces a repository's own `.armada/review-tools/` and Armada's of the same id (the name lower cased, words joined by a dash), and says so where it hides a repository's that differs.
A file that does not fit is left out and named, and the rest stand.
Bridge's Add sheet writes one with scope Kit or the repository; a definition added to the folder while Fleet runs is read by the next press.
`docs/concepts/pull-review.md`, *Review tools*.

### Flight controls

**Flight controls are the third.** `~/.armada/flight-controls.toml` holds the Cockpit's tiles as a person arranged them, since 18 Oct 2026: their order, which are hidden, what a built-in sends, and actions of their own.
It has a `version` and two lists, `[[job]]` for the tiles while a Job is open and `[[deck]]` for those with none.
Which instrument stands in which bay of the console is not in it: that is the window's own (`docs/concepts/cockpit.md`, *The rack*).
A built-in tile a list does not name is appended by Bridge in Armada's order, so a file that says nothing is Armada's own.
A tile's `kind` marks an action of the person's own: `words` or `command` sent to the Job, `shell` run in the Job's bay, or `page` opened.

**A missing file is the defaults; a file that will not read is not the defaults.**
`get_flight_controls` answers `not_read` with why for a TOML error, a key Fleet does not know, a version other than 1, or a broken rule.
A person shown their tiles reset would save over the file that held them.
`save_flight_controls` takes the whole file, refuses a repeated `id` or `key` in one list or a key that is not a digit, a letter or a chord such as `⌥R`, and names the field.
A `key` is the keymap's spelling ([Key bindings](key-bindings.md)); what a chord may be, and which the Cockpit already answers, is Bridge's to refuse.
It writes `flight-controls.toml.writing` and renames it, one writer at a time, and comments typed into the file by hand are not kept.

**Fleet does not know the built-in ids.**
They are Bridge's, and a copy in Fleet would drift from them.
Checking that a `kind` sits only on an id that is not built in, and that `on_text` and `off_text` sit only on the land tile, is Bridge's.

**A person can keep their own actions in one repository only.**
They are the person's alone, and reach collaborators only as a copy the person commits ([Commit to repository](#commit-to-repository)) or a package they send ([Share](#share)).
`get_repository_flight_controls` and `save_repository_flight_controls` read and write them where that repository's Armada configuration is kept ([What a repository runs](#what-a-repository-runs)):

| Place | Kept in |
|---|---|
| On this Mac | `~/.armada/flight-controls/<owner--name>.toml` |
| Synced | the same layout under the synced folder |
| Cloud, a bucket | the object `<prefix>/flight-controls/<owner--name>.toml` |
| In the repository, or Armada's store | on this Mac, as above |

**The last row holds because a save never writes the repository, and Armada's store keeps only runs.**
Every tile in such a file carries a `kind`; built-in tiles stay machine-wide.
Bridge draws them after the person's own tiles and before Pause, and Edit's action sheet offers *Only in* the repository's name.
`get_repository_flight_controls` also answers `in_repository`: the repository's own `.armada/flight-controls.toml` as committed, read from the tree of the Job the read names, or from the checkout with none.

**A shell tile the repository committed asks before it runs.**
A press of a tile from `in_repository` is refused until this Mac has approved its command, and the refusal carries the command so Bridge can show it.
Fleet reads that command from the repository itself, from the Job's tree where the press names a Job, and runs it: the command text a press sends is not used, and a tile id the repository does not hold is refused.
`approve_repository_tile` keeps a hash of the exact command in `~/.armada/approved-tiles/<owner--name>.toml`, by tile id, on this Mac only and never in the store or a synced place.
A tile whose command changes asks again, and an approval of an old command cannot approve the new one, since it names the hash it was shown.
`get_repository_flight_controls` marks each such tile `approved` or not, so the ask shows before the press.
A person's own tiles, and ones imported from a package, never ask.
`docs/design/who-sees-each-piece-of-configuration.md`, *A tile a teammate committed asks before it runs*.

**Bridge draws the repository's committed tiles after the person's own for it**, read from the open Job's tree.
A tile of the person's with a committed tile's id runs in its place, and where the two differ it carries the eclipse glyph, its tooltip naming the tile it hides.
A committed shell tile not approved here opens an ask showing its command, and Run approves that command by its hash, then presses.
A press of a committed tile sends `repository_tile`, so the command Fleet runs is the repository's.

**A shell action runs where the Job's work is.**
`run_session_shell` runs the line with the person's shell in the worktree slot the Job holds on the ledger, and refuses a Job that holds none, so it never reaches the main checkout.
It answers when the line has ended, with the exit status and the last 64 KiB of output, standard output and error in the order they arrived.
A line still running after 120 seconds is stopped.
The press is the person's own, so no allowlist prompt asks about it, and the Job is told what ran as it is for a block run from its thread.
`docs/practices/protocol.md`, *Flight controls*.

**A folder a person can see and sync**, apart from the store, the runtime file and [Machine](machine.md)'s settings: Kit travels and the Machine does not.
Everything else this page lists arrives in one of the two homes under #41.

### Requests

**A person's collections of saved requests and environments are the fourth, kept per repository as the tiles are.**
`get_requests` and the saves read and write `requests/<owner--name>.toml` where that repository's Armada configuration is kept ([What a repository runs](#what-a-repository-runs)):

| Place | Kept in |
|---|---|
| On this Mac | `~/.armada/requests/<owner--name>.toml` |
| Synced | the same layout under the synced folder |
| Cloud, a bucket | the object `<prefix>/requests/<owner--name>.toml` |
| In the repository, or Armada's store | on this Mac, as above |

**A secret's value is in none of them.** It is in the Keychain, and the file keeps its name and `secret = true`.
The repository's committed `.armada/requests.toml` is read beside the person's own, which wins by collection `id` and environment `name`.
[Requests](requests.md) holds the rest.

### Commit to repository

**Commit to repository copies one of a person's own pieces into the repository by a Job of its own**: its own slot and branch, one commit adding the piece, and a pull request for that alone.
It works with no Job open, and the piece never rides in another Job's pull request.
The owner decided on 19 Oct 2026 that committing is an option on a piece, and never where a piece is kept: `docs/design/who-sees-each-piece-of-configuration.md`, *Commit to the repository is an option on a piece*.
He decided on 21 Oct 2026 that it starts a Job of its own: `.claude/decisions/2026-10-21-commit-starts-a-job-of-its-own.md`.

| Piece | Copied from | Written to |
|---|---|---|
| Tiles, chosen by id | the person's own for the repository, above | `.armada/flight-controls.toml`, beside the tiles main already holds |
| A workflow | Kit's `~/.armada/workflows/` | `.armada/workflows/`, under the Kit file's own name |
| A review tool | Kit's `~/.armada/review-tools/` | `.armada/review-tools/<id>.md` |
| A judge type | Kit's `~/.armada/judges/`, or `~/.armada/judges/projects/<project>/` for one project | `.armada/judges/<id>.md` |
| The person's `armada.yml` for the repository | Kit's `manifests/<owner--name>.yml`, at the place the tiles are kept | `armada.yml` at the workspace root |

**Committing copies.** The person's own piece stays where it is kept, and nothing of theirs is moved or deleted.
**Never the checkout.** The checkout is read and never written.
**Refused before any Job is made.** Every refusal is decided against main's tree in the checkout, so a refused commit leaves no Job behind.
An id main already holds is refused unless the person chose to replace it.
An `armada.yml` main already holds is refused the same way, and a Kit copy that is not a whole Manifest is refused.
A piece main already holds exactly as it would be written is refused, since its pull request would carry nothing.
**The Job.** Fleet starts a Job titled for the piece, such as *Commit the tile Run tests*, and leases it a slot and a branch as any Job's first write does.
No agent runs in it.
The files are written in its tree and committed alone on its branch, with a message saying what was added.
The branch is pushed and a pull request opened into the base through the forge Fleet delivers every Job through.
From there the pull request is the Job's, and is watched, merged and reported as every Job's is.
**A pull request that does not open loses nothing.** The Job keeps its branch with the commit on it, and the answer says why no pull request opened.
Bridge offers Commit to repository on a tile kept for the repository, in its sheet in Edit; on a saved Kit workflow open in the Workflows stage; and on a Kit review tool's results.
After the press it shows the Job Fleet started and its pull request, or that the branch was pushed and the pull request did not open, and a refusal is said in Fleet's words.
`commit_to_repository`; `docs/practices/protocol.md`, *Commit to repository*.

### A repository's armada.yml

**A person can keep a repository's `armada.yml` in Kit**, as `~/.armada/manifests/<owner--name>.yml`.
It is the Manifest where the repository has none, and replaces the repository's Checks and Commands by name where it has one.
**It is kept in the place the repository's tiles are kept in.**
A place that cannot be read reads as no copy, and the Manifest's summary says so.
[Manifest](manifest.md), *Kit's copy*, holds the rule.

**Kit's copy can carry servers, `runs`, a server's `dir` and ports**, merged by name like Checks and Commands, so a person's own app run needs nothing committed.
**A run saved from Bridge goes into Kit's copy and never into the repository's `armada.yml`.** A name the repository's file already declares is refused, because Kit's copy would win over it.
Pinning a port writes `fixed` on it into Kit's copy, and unpinning removes the key ([Manifest](manifest.md), *Ports*).

### Share

**Share makes one file, `<name>.armada.toml`, from pieces a person picks, and Copy puts the same text on the clipboard.**
It is built at the Fleet end: `share_package` makes the text, and Bridge writes the file and the clipboard.
The owner decided on 19 Oct 2026 that sharing is a package a person sends, and never a place Armada keeps: `docs/design/who-sees-each-piece-of-configuration.md`, *Share is a package*.

The package is a `version` key and one table per piece.
Each holds the piece's kind, the piece exactly as stored, and the remote of the repository it is kept for.
It names no path, user name, machine, Kit place or time.

**A colleague drops the file, or pastes the text, and reads before anything is written.**
`read_package` lists every piece and every shell command it would run, the repository each would land on, and whether their Kit already holds the id.
**Add is the one ask**, and `add_package` writes the pieces where the colleague's own pieces live: a repository's tiles beside their own, `~/.armada/workflows/` and `~/.armada/review-tools/`.
What is added becomes theirs and runs like their own.
An id already present is refused unless the colleague chose to replace it, and a tile the package does not hold is never touched.
A workflow or review tool is kept once for every repository, so a package holding one id of either for two repositories is refused when read.
Everything that would be refused is found before the first piece is written; only a file that cannot be written leaves the pieces written before it written.

**A person's own `armada.yml` for a repository is a piece too**, and Share carries it as it is written, with the repository's remote.
Reading it lists every Check and Command line it would add, and adding it writes it to the place the colleague's Kit keeps their own `armada.yml` for that repository ([Manifest](manifest.md), *Kit's copy*).
One the colleague already has is refused unless they chose to replace it, and a place that will not answer refuses the add before anything is written.

**A piece lands on the one repository whose remote is its own.**
A remote that names none of the repositories Fleet serves waits unbound on this Mac until the colleague chooses a repository once, as [Account](account.md) keeps a repository no profile owns.
`share_package`, `read_package`, `add_package`, `list_unbound_pieces` and `bind_unbound_piece`; `docs/practices/protocol.md`, *Share*.
Bridge offers Share and Copy beside Commit to repository on a piece, and a package file dropped on its window, or its text pasted, opens Import.

## What a person already has, read to be shown

**Armada reads the harness's own home to show what is in it** — `#1491`.
Somebody arrives with a way of working already built: skills they wrote, plugins they installed, a global file saying how they want an agent to behave, servers they connected.
Kit opened on *Nothing in your Kit yet* with all of it one directory away, and **see** was the verb the build was missing.

**An adapter per harness**, decided with the owner on 18 Sep.
Which folder, which file and how one harness spells a skill are `crates/adapters`' to know, and a second harness is a second adapter with nothing above it moving.
`get_kit_inventory` is the read and `adapter_traits::HarnessSetup` is the seam.

**Every kind but one is read**: Skills, Plugins, Agent file, Output styles, Sub agents, Commands, the servers a person connected, and, since 5 Oct 2026, the allowlist, read from `~/.armada` rather than from the harness's home ([Kit's allowlist](#kits-allowlist)).
The models list is not in this read: it is asked of the agent itself and served by `list_models` ([Kit's models](#kits-models)), so this kind still answers *not read yet, and why*.
**A kind is never drawn as empty when nothing looked**, which is the defect this read exists to end rather than repeat one row along.
An allowlist file that is there and will not read is `not_read` with the reason, never an empty list.
A plugin's skills, sub agents and commands are read from where it is installed, beside the person's own, and each row carries `plugin`, the plugin's name without its marketplace.

**The servers are read from four places, and a server configured in two is two rows.**
The person's own user file lists their servers with no mark.
That file's local scope for a project lists a project's servers, each carrying `server` with `from` `project` and the project's folder.
Each served repository's `.mcp.json` at its checkout root lists the repository's, each carrying `server` with `from` `repository` and its root.
Each installed plugin's `.mcp.json` lists the plugin's, read at the version the plugin list names and never at every version the cache keeps, each carrying `plugin` as the plugin list spells it, `name@marketplace`.
A plugin's file may list its servers at the top or under `mcpServers`.
A server a plugin names inside its own manifest is not read.
Every row is redacted the same way: the program's file name or the host, and nothing after either.

**Reading is not granting, and no part of it is a control.** What is read carries a name, the thing's own words for itself and where it came from.
A server a person connected carries **the program's own file name, or the host it is at** — the owner's decision, 18 Sep: enough to tell two servers apart and to spot one pointing somewhere wrong.
What follows either is where a key sits and is never carried: no argument list, no query string, no userinfo, no environment.
So what is on the screen could not start the server it names, and a server connected outside Armada is visible here while reaching no unattended agent.
That is `../scope.md`'s one confinement, kept where an import would have broken it.

**The adapter cannot hold a credential rather than being careful not to draw one.** A program is kept as its file name and a URL as its host, by a reader that allocates only that much; the argument list and the environment are read into a type that keeps nothing at all.
A `Vec<String>` of arguments a screen happened not to draw is the thing this shape exists to avoid.

**A file that will not read is named, with its reason, under the kind it belongs to.** It costs that kind and nothing else, and nothing offers to repair it: the reader has no write to reach for.

**Output styles are read from four places**, #2413. The person's own are the `.md` files in the harness home's `output-styles` folder, a repository's are the same folder under its own `.claude`, and an installed plugin's are the `output-styles` folder under where it is installed.
The fourth is the harness's built-in styles, which have no file: one is a row only when the settings name it.

**Which one is active comes from `outputStyle` in the settings files, in the harness's own order: local over project over user.** A repository's project and local files decide for that repository, and the user file decides everywhere else, so a row is `active` when any of those resolutions names it.
A row carries its name and description from the front matter (the file name where it has none), where it came from (`person`, `repository`, `plugin`, `built_in` or `armada`, and a plugin's own name beside `plugin`), and whether it is `active`, `available` or `always`.
**The body is never carried**, and nothing else in a settings file is read.
A style or settings file that will not read is named with its reason, as the Agent file is.

**Armada's job rules are a row of their own**, named *Armada job rules*, from `armada` and applied `always`.
They sit on top of whichever style is active in the jobs Bridge hosts, so Kit labels them as Armada's and never as a style the person chose.
The row carries a name and one line, and none of the rules.

**Bridge draws each style with its name, its description and where it came from in words**: *Yours*, *This repository*, the plugin's name, *Built in*, *Armada*.
The active one carries a check with the tooltip *Active* and a heavier name.
The job rules stand under the styles, set apart under *Always applied*, with no mark, and no count is drawn beside the list.

**A piece's file is read, saved and opened through Fleet.** `get_kit_file`, `save_kit_file` and `open_kit_piece` name a piece as the inventory does, by `kind` and `name`, and Fleet finds its file in an inventory read for the call, so nothing on the wire carries a path.
Kit writes to the harness's home rather than keeping a copy: one setup, Armada a window onto it, because two copies drift the moment either is touched and nobody can then say which a Job ran against.
The cost is that Armada writes into a directory it does not own, holding work a person depends on outside Armada entirely, so the write is narrow.
**A save is refused where the file moved since the read**, as the Manifest's is, because the disk at that moment must still hold the text the edit started from.
**It is refused for a piece a plugin brought**, since the plugin's next update overwrites it, and for a piece with no file, which is a built in output style and Armada's job rules.
A plugin's piece is still read, and opens in the editor or in Finder.
**Open uses the person's editor**: `editor.command`, then `$VISUAL`, then `$EDITOR`, then the system's own opener, started on an argument list and never through a shell.
A named editor that is not there is refused, so the setting does not look ignored.
A plugin opens in Finder alone, at where it is installed, and a skill opens its `SKILL.md` in the editor and its folder in Finder.
The inventory itself still carries no write. #41.

**A Kit definition that does not fit a repository is left out there, and named.** One that will not parse, names a Check that repository does not declare, or shares its id with another Kit file, is set aside — two sharing an id are both left out, and named together.
Fleet starts anyway and says at start which definition was left out, why, and whose runs instead: *Kit's `bug` was left out, because …; Armada's `bug` is used instead.* One bad Kit file never stops Fleet for every repository.
The owner's decision.
A repository definition that Kit's replaces is never resolved against it.
A repository's own definitions are held to the same rule, at start and on every re-read: one that does not fit is left out with its reason and the others stand, and it does not refuse Fleet.

## What a repository runs

**Fleet remembers how each repository runs, from what its Jobs did, with no press.** The `Bash` calls of a hosted Job and what came back are read off its stream; each command becomes a fact as its result comes back, `{workspace, kind, command, port?, succeeded, last_ran, source}`, under the rules `get_import_runs` uses (`source` is `jobs` here).
Fleet's working record holds it at once, and the place has it written as each turn ends, so a line can show as not written yet until then.
A command whose every run failed is never kept, and the facts merge with those imported from past sessions for the same repository.
`get_run_memory` reads them with where each is kept.

**A repository's Armada configuration, its `armada.yml` among it, is kept at one of four places chosen per repository: this Mac, a synced folder, cloud storage, or the repository itself.** None of it has to be committed: a repository with no `armada.yml` of its own runs from Kit's copy ([Manifest](manifest.md), *Kit's copy*).
**The place is chosen per repository when it is added**, `this_mac` until a person says otherwise (`get_run_memory_place`, `set_run_memory_place`):

| Place | Written to |
|---|---|
| `this_mac` | `runs/<owner--name>.toml` in Kit's `~/.armada`, keyed by the repository's remote, or its path where it has none |
| `synced` | the same layout under a folder the person named |
| `repository` | `armada.yml` on the Job's own branch, committed, so it lands with the Job's pull request. **Every line is a Command, never a Check**: this records how the repository runs, and nothing remembered gates a pull request. A name the file already declares is left alone |
| `cloud` | Armada's central store, or a bucket the person owns, chosen with the place: `{"store":{}}` or `{"bucket":"s3://bucket/prefix"}` (`r2://` and `gs://` too) |

**The store form** keeps the facts as rows under a hash of the repository's remote, as the login its project names, or the repository's own, [Central store](../contracts/central-store.md), *A store per project*.
**The bucket form** keeps the Kit layout as one object, `<prefix>/runs/<owner--name>.toml`, signed with the provider's own credentials: `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY` or a profile in `~/.aws/credentials` for `s3://`, `R2_ACCOUNT_ID`, `R2_ACCESS_KEY_ID` and `R2_SECRET_ACCESS_KEY` for `r2://`, and `GOOGLE_APPLICATION_CREDENTIALS` or `gcloud auth application-default login` for `gs://`.
Kit holds none of them.
A key that may not list the bucket reads a missing object as refused.
A bucket that keeps a project file needs a key that may delete too, since Delete, Merge and a move to another place take the old file out of it.
A key with no delete right leaves the file, and the act says so.
**A cloud place that cannot be reached or signed in is refused when it is chosen, `422 fleet.run_cloud_unsigned`, `fleet.run_cloud_unreachable` or `fleet.run_cloud_refused`, and the old place stays.** A write that fails later keeps the facts waiting with the reason and tries again when the next turn ends; a fact is never dropped for it.
What another machine wrote is merged in before each write, and `get_run_memory` does not call the cloud.

**Run memory is not part of the [Logbook](logbook.md).** It keeps every command that worked word for word, so a one-off debug run reads as a fact, and folded in as entries they buried what Jobs learnt.
The owner's decision, 23 Oct 2026.
How to run a repository reaches the Logbook the way any lesson does, from a Job's record.
The Logbook follows the place chosen here, except In the repository, which keeps it on this Mac.

### A private repository

**Choosing the This Mac place keeps a private repository's pieces and runs here.**
Its run memory, its tiles, its requests and Kit's copy of its `armada.yml` follow that place, so they stay in `~/.armada` and nothing for it reaches a synced folder or a bucket.
There is no separate mark: the place rows are the choice.
A repository kept on this Mac does not follow the person to another Mac.
Choosing a synced folder or a bucket later moves where new writes go, and nothing stops that pick.
A copy already in a synced folder or a bucket stays where it was.

**A dropped line is never kept again.** `drop_run_fact` puts it on a deny list that the merge reads first; Fleet's later runs and imports do not bring it back.

### What a person is shown

**Bridge names a repository's remembered runs, with its Manifest, Armada configuration.** It is how Armada remembers the repository runs.

**A Job is not told the remembered runs.** Every process of a hosted Job in the repository carries the Logbook note after the job rules and after a fork's note, read from Fleet's store at each start: the habits, then the repository's standing entries, then this Mac's ([Logbook](logbook.md), *Recall*).
**A command under the repository's heading is to run, never a Check, and nothing in the note gates a pull request.**
The note is told from this Mac's store, and is written nowhere.
`get_manifest` does not serve remembered runs.
The places are named as a person reads them:

| `place` | Named |
|---|---|
| `this_mac` | On this Mac, the default |
| `repository` | In the repository |
| `synced` | A synced folder, such as iCloud Drive or Google Drive |
| `cloud` | Cloud storage: Armada's store, or a bucket address |

**Cloud storage asks a second line.** Under it Bridge lists the store, as one row naming the login that joins it, and a field for a bucket address; the pick is sent as `{"store":{}}` or `{"bucket":"…"}`.
A repository whose project names no login has no store row.
**Not built.** The row names the profile bound to the repository by its owner until the project names the login.

| Where | Shows |
|---|---|
| The first Job on a repository, where no other Job there has run | An Armada configuration card at the top of its thread, with one line on what it is for and the four places, On this Mac picked |
| A later Job | The place's glyph in the Job's header, beside the repository chip |
| The repository picker | A glyph on each repository's row; a press opens Armada configuration for that repository, where `x` drops a line |

All three read Fleet's run memory routes (#2605); the mock draws the same surface from its own answers.

## Navigation — two functional groups

The original four groups split across the two concepts: AI Behavior and the tooling half of Safety are Kit; Resources & Budget, Interface & Notifications and whether a Job on your words may act are [Machine](machine.md).

| Group | Contents |
| --- | --- |
| AI Behavior | Skills, MCP, Agent files, Output styles, Plugins, Way I work, Expectations, Workflows, Sub agents, Models, AI-assisted prompt |
| Safety — the tooling half | Allowlist defaults, destructive-op list defaults |

- Agent files are the global "how I work" file — Kit-only, no Manifest-level counterpart, see [Manifest](manifest.md).
- Output styles are how the harness is told to answer, and sit beside Agent files in AI Behavior. They are read only: Kit shows them and writes none.
- Sub agents are global; a Manifest can layer project-specific ones on top.
- Whether a Job on your words may act is not here. It is [Machine](machine.md), and was mis-tagged with a Manifest tier before the split.

## Destructive-op list defaults

**Governs agent-initiated operations only** — what a Job must stop and ask you about mid-run. Your own Bridge actions (stop a Job, force-merge) always confirm and are not configurable.

**Finding, not yet designed, and filed rather than replaced.** Union-only was what guaranteed a Manifest could never remove a confirmation Kit required; with the direction rule withdrawn, nothing does.

## Two-tier inheritance

**Kit holds the default allowlist, and a [Manifest](manifest.md) can extend or restrict it per project.** The same inheritance pattern governs Skills, MCP and Plugins.
**Extend or restrict, in either direction, is the model wording for every two-tier setting.**

**A scout gets no MCP server.** [Scout](scout.md) starts with none, and the sources it reads are fetched by Fleet rather than opened by the agent, so nothing here widens a scout.

A hosted Job loads the harness's own configured servers and the Kit servers granted to its repository.
In **Kit → MCP servers → Add**, choose HTTP or Local command, fill in the server, and choose **This project** or **All projects**.
The project choice grants access to the repositories currently in that project's Kit scope.
Changes apply to new Job processes.

For a server that uses an API key, enter the header name and secret value in Kit.
For Stitch, use `https://stitch.googleapis.com/mcp` and `X-Goog-Api-Key`.
Armada keeps header values in macOS Keychain and gives the harness a helper bound to that server URL.

Open the Job's Loadout to check the server.
Claude reports live status and the tool count.
The hosted Codex runner marks a Kit server unverified until it observes a successful tool call, because Codex's turn stream has no full tool inventory.

### Kit's allowlist

**Built 5 Oct 2026, the owner's decision: Accept on a Kit item in Retros really changes the Kit.** It began when an agent asked for `grep -a -c "arc-dispatch"` on a check log and was stopped, and the owner chose a one-off allowance.
That allowance died with the work, the retro listed *allow grep on check logs* as a Kit item, and Accept only set it `accepted`, so the next agent was stopped on the same command.

| | |
| --- | --- |
| Where | `~/.armada/allowed-commands`, a plain file. One command per line, `#` starts a note. A line Armada wrote ends in a tab and where it came from (`always allow`, or `retro <item id>`); a line a person wrote needs neither |
| Read | On every permission question, so a line added by hand while Fleet runs is in force and one taken out is not |
| Tier | **The machine's, which is the Kit tier.** A Manifest extending or restricting it is not built: a repository's own Always allow (`#836`) is its tier, and the two are both consulted |
| Matched by | `permitting::covers`, the rule a repository's Always allow already uses: the command itself, or it with more plain arguments after it, never one that chains another command. No glob and no regular expression |
| Never lifts | A command a Manifest declares destructive, one it runs a Check for, one the harness cannot grant. Kit is read after all three, and widens only the two answers asking would have decided: refuse, and ask |
| Not kept | A command that chains another, or spans lines. A standing grant on this machine for `a && b` is wider than the person who read `a` meant |

**A command Kit does not list is refused as before and the refusal is recorded as before.** Kit is read in the permission question itself, not written into the agent's toolbelt, so every call still reaches Fleet and the *denial record* the finding below flags is not bypassed.

**How a line gets in, and out.** A person writes a line.
An **Always allow** answered with `scope: kit` appends the command (or the rule they picked off its candidates) with source `always allow`.
**Accept** on a Kit retro item that carries a `change` appends it with source `retro <item id>` and answers with what it applied.
`remove_kit_allowed_command` takes a line out, and is what makes the other two reversible; it does not reopen the item that put it there.
Adding a command already listed adds nothing, so agreeing twice applies once.

**A retro item's `change` is copied off the record, never written by the model.** The writer names a refusal by its `cite`; Fleet takes the command from that refusal's own row, and drops the change (the item stays) where the row is not a shell call, holds no argument, holds one cut for length, or chains.
The writer may name a shorter start of the command, and only one of the command's own leading cuts.
An Accept for a command that is destructive in any served repository, or that the harness cannot grant, is refused (`fleet.kit_change_refused`) and the item stays open, since no listing could make it run.

**Only `allow_command` exists as a change.** The models list is asked of the agent (`list_models`) and its one stored part is `models.roster` in settings.json, so a `set_model` change would be a save of that key; it is not built.

**Reading is not granting.** `get_kit_inventory` carries the command text and where it came from, and nothing that could widen it.

**Where Bridge draws it.** System › Kit › Allowlist lists each command read, in monospace, with where it came from in words (`Retro item`, `Always allow`, `Written by hand`).
The picked command's detail carries a `Remove` that calls `remove_kit_allowed_command` and takes the row off.
It draws no count and no list where the file holds nothing; one that will not read keeps *Not read* and the reason.
Retros draws a Kit item with a `change` as `Update Kit` then `Updated Kit`: `retro.md`, *Where Bridge draws it*.

### Kit's models

**Kit reads the models from the agent itself**, the owner's decision of 20 Oct 2026.
Fleet asks the agent CLI once it is serving, off the start path, and again when `list_models` is asked fresh.
It also looks each minute at which install of the CLI it would run, and asks again after an update, since `opus` may then name a newer model.
Bridge's model menus read the list again when Fleet says it changed.
The agent answers with no prompt and no tokens, and the process is stopped as soon as it has.

One row per model, named without a version: `opus`, not a pinned release.
The version the name points at is shown beside it as a fact, with the agent's own words and the efforts it takes.
A pinned older version is not listed.

| | |
| --- | --- |
| Held | `models.roster` in settings.json: the names switched on. Absent, every model the agent offers is on |
| A switch | A save of `models.roster` through `save_settings`. It is live: the next definition checked and the next Job see it |
| What it binds | Every Job's agent is started with the models on as the CLI's allowlist, so a `--model` or a subagent's own model outside it runs on one inside. A Job naming a model that is off goes back to the Job model when its process next starts, and a switch off moves the open Jobs on it when their turn ends. A process that outlives a switch keeps its allowlist, so Fleet's gate refuses a subagent asked for on a model that is off. A terminal Job is the person's own CLI and none of this reaches it |
| Refused | A save that switches off a model a setting still names, in the same save: it names the setting. A definition naming a model switched off or not offered, as before |
| Not read | Until the answer is in, or where the agent cannot give it, the built-in names are served and `list_models` says it did not read them, with the reason |

**The Models page is Bridge's, and not built here.** It draws `list_models`' `offered` rows and saves a switch as the new `models.roster`.
The inventory's `models` kind above is a different read and stays *not read yet*.

**Known cost: allowlist rot.** Two-tier inheritance keeps changes scoped, but upkeep is ongoing as new tools are needed. No automated solution exists; worth monitoring rather than solving now.

**Findings the withdrawn direction rule leaves open**, filed rather than replaced:

- Nothing prevents a Manifest selecting a model outside the Kit set.
- Nothing prevents a Manifest removing a required destructive-op confirmation.
- A Command that bypasses the allowlist bypasses the denial record, which was the part that was working.

**Quota is not here.** The quota floor is [Machine](machine.md).

## Init

Guided, sequential walkthrough of the groups above, with sensible defaults pre-filled — you adjust as you go rather than starting from a blank form.
The tool half only; resources and interface are [Machine](machine.md) Init, and first-project setup is Manifest's (see Scope).

What this surface is called, and whether it is its own journey, is tracked in Open questions below.

## Actions

Kit is the first group of the System page's sidebar, whose places [Bridge](bridge.md) owns, and where this surface finally lives is the `kit-setup-surface-naming` question below.

| Action | What it does |
| --- | --- |
| Edit / View | Standard settings editing across the functional groups above |
| Push to Claude | Keeps your live local Claude environment in step with your Kit |
| Import / Export | Carries one Kit across your own several machines |
| Upgrade | Schema version auto-increment plus migration scripts |

"Sync" is not a standalone action. The name conflated two distinct ideas, split into Push to Claude and Import / Export.

### Push to Claude

Keeps your live local Claude environment in step with your Kit's Skills, MCP and Agent files.

**An edit made in Kit writes into `~/.claude`, and crosses to his other Macs from there**, [Over the Mac link](#over-the-mac-link).
You never have to trigger it, and non-conflicting items merge silently.
**Built in Fleet.** Kit's editor saves into the person's Claude folder, and the next exchange offers the file from there.
A change made in `~/.claude` outside Armada is read at the next exchange: when Kit is read, when a linked Mac's Kit arrives, or when a kind is switched.
Nothing watches the folder.

**A same-named conflict with config Claude already has outside Armada surfaces for you to resolve**, rather than being silently overwritten. That is the one time you are involved.

A manual re-push exists as recovery — after resolving a conflict, or repairing a Claude install — not as the normal path.

### Import / Export

Two mechanisms, both carried over from the v1 prototype:

- Git-repo push/pull, for continuous cross-machine portability. Retired: his own Macs keep one Kit [over the Mac link](#over-the-mac-link), decided 19 Nov 2026.
- One-off file export/import, for a simple copy.

**Your Kit travels, the Machine does not.** Import / Export is #1449.

### Over the Mac link

**Kit keeps his linked Macs' setups the same over the Mac link, the link shared projects cross, with no GitHub repository and no Sync press.**
The link is [Project](project.md), *Sharing with his other Macs*.
An edit on one Mac crosses to the other where the kind is switched on.
**Built in Fleet**, 19 Nov 2026, for any number of linked Macs; the wire is [the protocol page](../practices/protocol/kit-over-the-mac-link.md).
**Drawn in native Kit**, 20 Nov 2026: a bar naming the Mac it crosses to, a switch on each kind in the rail, a mark and a switch on each row, and a clash side by side in the item's detail.
The Electron Bridge does not draw it.

**Each kind is switched on per Mac, and every kind is off until it is switched on.**
One switch on a kind both sends this Mac's items of it and takes the other Mac's.
The kinds are Mods, Skills, Plugins, Global instructions, Sub agents, Commands, MCP servers, the allowlist, Workflows and Memory.
The choice is kept on each Mac, and a Mac with a kind off neither sends nor takes it.

**An item can cross by itself while its kind is off.**
A kind switched on crosses every item of it, the ones added later too.
Each row carries its own switch: on while its kind is off, the item crosses alone; off while its kind is on, the kind goes off and every other item of it goes on by itself, so the rest keep crossing.
A kind that is off with some of its items crossing shows its switch half on, with *Some cross*, and pressing it switches the kind on.
Pressed while on, it switches the kind and every item of it off.
A row Fleet refuses shows its switch off and unpressable, with Fleet's reason.

**Each row is marked how it stands against the other Mac:** the same, differs, new here, or only on the other Mac.
A server also carries whether its key is here, and a server whose key is not on this Mac is marked as needing one; no key crosses, so adding it here is the person's.

| Carried | Not carried |
| --- | --- |
| Mods, Skills, Sub agents, Commands | A credential of any kind: a key, a token, an environment value |
| Global instructions, which is the Agent file | A server's arguments, its query string, its userinfo |
| Workflows, the allowlist | A piece holding an address with a user and password, or a credential key in its query |
| Memory for a repository, matched by the repository's name | |
| Plugins, as a name, a marketplace and a source | |
| An MCP server as its name and host | |

**Agent file is not a kind of its own.** It is the global instructions, and the link carries one file for it.

**Mods are a kind.** A mod is a folder, [Mod](mods.md), and it travels whole except for the dotted files: its own history and a tracker mod's last try stay on the Mac.
A mod that is not valid here is not added.

**Nothing secret crosses, and a piece that would carry one is refused, never scrubbed.**
A scrubbed copy would read as differing from the original for good, and the person would be shown a file that is not theirs.
The refusal names the host and never the value.

**A clash is held with both sides, and the person settles it.**
A clash is an item both Macs changed while they were unlinked.
Kit shows the two side by side in the item's detail, with *Keep this Mac's* and *Keep <other Mac>'s*, and the pick settles it on both Macs.
Until then each Mac keeps its own.
A pick made while the other Mac is asleep waits, and is sent when the link opens, oldest first.

**A change on one side crosses by itself.** Each Mac keeps, for every item and every linked Mac, what the two last agreed on.
An item that moved on one side only since then is taken by the other, and one that moved on both is a clash.
Keeping a side records the other side as agreed, on both Macs.

**A deletion does not cross.** An item taken away on one Mac reads as only on the other Mac, and is not brought back.

**Each synced item has one scope.** **Not built:** an item is switched on or off, and no item carries a scope.

| Scope | Where the item lives |
| --- | --- |
| Global | Every project |
| Repo | One named repository |
| Private | This machine only, and it never leaves |

**In native Kit** a bar across the top names the Mac it crosses to, what differs and when it last crossed, a switch sits on each kind in the rail, and each row carries its own.

### The shared home, retired

**The repository `<gh login>/armada-home`, a private repository on the person's own GitHub account that every machine signed in to it read and wrote, is retired: Fleet no longer reads or writes it, and nothing deletes it.**
Since 19 Nov 2026 the Electron Bridge's page reads no home and every kind off, and each of its acts refuses, naming the link.
The rest of this section is what the home did until then.
Signing in, the identity and the profiles a machine joins are [Account](account.md); Armada holds no account of its own.
It is a third place beside [Kit's two homes](#kits-two-homes), not a replacement for either: each machine keeps its own `~/.claude` and `~/.armada`, and the repository is what they are compared against.
What it carries and refuses is [Over the Mac link](#over-the-mac-link)'s table, kept unchanged.

**Where each is kept in the repository.**
`mods/<name>/…`, `skills/<name>/…`, `sub_agents/<name>.md`, `commands/<name>.md`, `global_instructions/<file>`, `workflows/<file>`, `memory/<repo>/<note>.md`, `plugins/<name>.toml`, `mcp_servers/<name>.toml` and `allowlist`.
What crosses to Bridge is on [the protocol page](../practices/protocol/the-shared-home.md).

**Sync makes the repository.** The first Sync creates the home where the person chose, `<login>/armada-home` until they choose, as a private repository through the forge's API with `gh`'s token for the profile's login.
Fleet marks it with the topic `armada-home` as it makes it, so another Mac can find it.

**The person chooses where it is made, before it exists.** The owner is the login or one of its organisations, and the name starts as `armada-home`; the Sync bar's chip, `Home: <owner>/<name>`, opens both, and the Account page's step and Shared home row echo the choice.
Fleet keeps the choice in this machine's store, a profile at a time, and refuses an owner that is neither the login nor one of its organisations, or a name the forge would not take.
Once the home exists it is shown and not changed; moving an existing home is out of scope.

**A Mac with no copy finds a home made on another.** Where nothing is chosen here yet, Fleet asks the forge once a run, as the profile's login, for a repository with the `armada-home` topic under the login or one of its organisations.
One found is the choice: the chip shows it as made, and Sync clones it.

Where `gh` does not hold that login, Sync refuses and names `gh auth login`.
Where an organisation will not let the login make the repository, or the repository exists and the login cannot push to it, Sync refuses in a sentence naming both and what to choose instead.
Git runs over HTTPS with `gh`'s own credential, never SSH.

**Sync also adds.** Once the copy here is up to date, Sync adds every row only on this machine, of each kind switched on and each item switched on by itself, to the home in one commit and one push.
A row Add to the home would refuse stays on this machine and keeps its mark: a piece holding a credential, a mod that is not valid here.
Each one that stays is told in a toast of its own, naming the row and why, never the credential.
A row that differs is left for the person to settle, and a row only in the home stays there until it is brought.

**What syncs is chosen per kind and per item, per machine, and is kept in the machine's store.** [Over the Mac link](#over-the-mac-link) keeps the per-kind, per-Mac switch.
A kind switched off has no rows in Kit but the items switched on by themselves, and every kind is off until it is turned on.
A Sync with nothing switched on says so in a toast.

**A row is one of four things.** It is the same, it differs, it is only on this machine, or it is only in the home.
A server also carries whether its key is here.

| Act | Where it writes | When it refuses |
| --- | --- | --- |
| Add to the home | The repository's copy here, then pushes it | A row that differs; a piece holding a credential; a mod that is not valid |
| Add to this machine (Bring) | Skills, sub agents, commands, global instructions and memory notes into the person's Claude folder; workflows and the allowlist into `~/.armada`; mods into the machine's `mods/` folder; plugins through Claude's own install command | A file that differs; a server, since the home holds no key and it is added in Kit with one |
| Choose a side | The kept side over the other, taking away the files the kept side has not | A piece holding a credential, when the kept side is this machine |

**A row that differs is never merged silently.** Where a kind's row is on both sides and the two disagree, Kit shows both versions side by side and the person picks one.
Bring never overwrites a file that differs; only choosing a side replaces it.
A row only on this machine goes into the home at the next Sync, or at once by the person's act; a row only in the home comes here by the person's act alone.
A server whose key is not on this machine is marked as needing one; the home does not carry the key, so adding it here is the person's.

**The page, in the Electron Bridge.** Each row carries a mark for how it stands against the home (the same, differs, only on this machine, only in the home, needs a key).
A bar names the repository and offers Sync, and under it a Sync all switch turns the open kind on or off.
An item's detail carries a Sync to home switch that sends it alone; while its kind is on, the switch reads on and cannot be moved.
**Switching an item or a kind on sends it to the home at once**: Sync runs, so there is no second act to add it.
The mark sits inside the row, and a row that does not sync holds its place, so the rows stay in one column.
The item's detail settles the rest: *Add to this machine* for a row only in the home, and *Compare with the home* for one that differs, which opens a compare sheet with both versions and a button for each.
The Theme rows on the Mods page keep their icon acts, *Add to the home* and *Add to this machine*.
Every Kit kind is a list with the picked item's detail beside it, and the list scrolls inside its column when it is long.
Mods are a list of their own, and the Theme rows carry the same marks.
[Bridge](bridge.md)'s Account sheet names the home repository at the top, and the sign-in's home step reads done once the home exists.

**Built in Fleet.** Fleet makes, clones and pushes the repository, compares each kind and carries the three acts.
**Built in Bridge.** Bridge reads one profile's home through main: the profile added on purpose beside the machine's own, or the only profile where none was added.
Fleet pushes no event for it, so it is read once that profile is signed in and again after every act and every kind switched in What syncs.
Sync turns while it runs, and a refused act is a failure toast in Fleet's words, as any refused press is; so is each row a Sync left on this machine.
A mod only the home has is listed under the kind its `mod.toml` names, which the home's row carries.
**Not built.** Per-item scopes.
The marks use Proposed glyphs, `packages/icons/icons/house.toml` for the home and `packages/icons/icons/laptop.toml` for this machine among them.

### Upgrade

**Same pattern as Manifest schema versioning:** auto-increment schema version plus migration scripts, applied automatically on Fleet startup.

## Configuration

The settings in `../contracts/configuration.md` that directly affect this concept are its "Kit only" and "Kit → Manifest" rows. This document's config analysis added these settings to that registry:

- Kit-level allowed/default models list
- AI-assisted prompt toggle
- Import/Export Git repo target (retired with the shared home)
- Push to Claude conflict-resolution policy
- Push to Claude target (which local Claude install)

**The last three classify as [Machine](machine.md) and are flagged as low-confidence.** They configure the mechanism by which a Kit travels, which sits awkwardly across the split.

## Still open

First-run onboarding starts a Job on a folder and walks neither Kit Init nor Machine Init first.
Where first run offers them is tracked below.

## Open questions

- **[kit-setup-surface-naming]** What is the Kit setup surface called, and is it its own journey?
  Whether Kit Init and Machine Init are one step or two, and where first run offers them, is open.
