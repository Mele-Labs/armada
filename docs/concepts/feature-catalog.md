# Feature catalog

**What it is:** The library Fleet keeps of a project's features: where each one lives in the code, what Jobs have written about how it runs, and every Job, pull request, merge and design made for it.
A Job that touches a feature is handed its page before it reads code, and writes the parts only it knows before it ends.

---

**Kind:** Record, one library per project, kept on this Mac.

A Job is started on "Voting on takes".
Before it has searched the code, it holds a page of about a thousand tokens: the files to open first, the command that tests it, the bugs open on it, and which sections are stale.
When the Job has pushed, `all_done` waits for the Job to say how each feature its commits name tests, runs, is observed and what debt it carries.

**The catalog has a switch, `features.featureCatalog`.** Off, no page is handed, the librarian does not run, nothing is seeded or filed, `all_done` waits for no sections, and Bridge draws no Project place (`crates/config/settings.toml`, *Feature catalog*).

## What a feature holds

| Part | Where it comes from |
|---|---|
| Area, slug, title, one line | Seeded, then confirmed |
| Path prefixes it owns | Seeded |
| Entry points, as `path` or `path:line` | Seeded |
| Jobs on it, now and before | Detected from the files each Job wrote |
| Pull requests and merges | Detected from the pull requests Fleet attached and the forge's merges |
| Sketches, pages, walks and drafts | The act that made them names the feature: `feature` on `show_sketch`, `show_window` and `propose_draft`, `armada-feature` in a page's head |
| Commits | Detected from `Feature:` trailer lines in git |
| Decisions | Detected from what he settled in a Job, see *Decisions* |
| How to test it, how it runs, how to observe it, tech debt | Written by the Job that did the work |

A Job is on a feature now only while it is live and holds a worktree slot, the same fact the Jobs list shows as its `slot`.
A live Job that holds none has stopped without ending, and drops off.
A Job waiting on the person while it still holds its slot stays on it.
Its row carries the features it is on now as `features`, so the Jobs list groups by feature and by area without reading the library.
An area holds features, and two levels are all there are.
A feature belongs to one area.

> **Rule.** Fleet detects what it can see and never asks a Job to report it.
> Why: a link a Job reports is a link a Job can forget.

## Which feature owns a file

Fleet does not read the code graph, so a file is mapped by three things it can see.

| Source | Meaning |
|---|---|
| A path prefix of the feature | The file is the prefix or under it, on whole path segments |
| A commit's `Feature: <slug>` trailer | The files of that commit belong to the features it names |
| A write while the Job's commits named one feature | The files the Job wrote that no prefix owns belong to that feature |

> **Rule.** The longest matching prefix wins, and several features may own one file.
> Features that tie on the longest prefix all own it, and so does a feature a Job filed the file under.
> Why: a file that serves two features is in both pages, and a wide prefix must not take a file a narrow one claims.

A `Feature:` trailer is one or more lines in a commit's last paragraph, each naming one slug or several separated by commas.
A trailer naming a slug the project does not hold files under a pending feature, in a project that has a library; see [A feature a Job names that does not exist](#a-feature-a-job-names-that-does-not-exist).

## Which feature a commit serves

> **Rule.** A commit names the feature it serves in a `Feature:` line, and the mod's hook refuses a `git commit` that gives its message in the line and has none.
> Why: the Job says which feature each change serves, and a commit that does not say is filed under whatever the code owns.

The refusal names the features the files about to be committed belong to, the most files first, each as the line to copy.
Where no feature owns them it says so, and asks for the feature the commit serves or one that does not exist yet.

> **Rule.** Only a Job started after its project's catalog was seeded is refused.
> Why: approving a plan is not consent to change a Job already running.

The catalog was seeded when its first feature entered it, the earliest time any feature of the project was added.
A project with no feature, and a Job that started before that time, are never refused.
A commit that takes its message from a file, another commit or an editor is not read, and a commit with no files is not refused.
A Fleet that is out or slow lets the commit run.

## Which feature an act serves

An act that makes a sketch, a walk or a draft takes an optional `feature`, one slug or a list, and a page names its features in its head.
Fleet links the artifact to each feature the project holds, as a link of kind `sketch`, `walk`, `draft` or `page`.

> **Rule.** A slug the project holds no feature of is kept, not refused.
> Why: the Job may be making the first thing for a feature that is not seeded yet, and he confirms it.

Fleet makes such a name a pending feature of the first project of the Job that holds features, and links the artifact to it, as it does a trailer's unknown slug.

## A feature tagged in a message

A feature can be tagged with `@` in any composer that tags a Job or a file.
Fleet adds a line ahead of the message, which the thread never shows: it names the feature and says to read its page with `get_feature_brief`, by project and slug.
A tag whose id is not `<project>/<slug>` adds no line, and the person's words still say what they meant.

The same box tags a design entry and an artifact, in groups of their own between Features and Files.
A design entry is a component or a pattern of the design catalogue: its line names it and says to read it with `get_design_catalogue`, by area and name, and a component's line also names its file.
An artifact is a sketch, draft or page of a Job in the project: its line names its kind and its Job and says to read it with `get_artifact`, by Job and artifact id.
A tag whose id does not fit adds no line, as a feature's does not.
The wire is `docs/practices/protocol/a-message-tags-a-design-entry-or-an-artifact.md`.

## Decisions

A decision is something the owner settled in a Job.
It is his answer to a question, an `AskUserQuestion` card or an item of `waiting_for` that offers options, his pick on takes, his Approve or Ask for changes on a sketch, a draft, a page or a plan, or his Looks good on a Ready to try card.
Fleet keeps the question or the artifact's title, what he chose, his note if he gave one, the Job and the time, and `get_feature_page` serves them as `decisions`, newest first.
No model reads anything: each place Fleet already records one of these answers files it.

> **Rule.** A decision is filed under the features its artifact names, and where it names none, under the features its Job is linked to.
> Why: a sketch made for one feature says which feature his answer shapes, and an answer to a bare question is best placed where the Job's work landed.

The Job's features are read when the page is served, so a feature the Job is linked to after he answered shows the decision too.
An artifact's features are the ones its link says, so a feature renamed or merged keeps its decisions.
Hearing the same answer twice files it once, and an answer given in his place by Autopilot is not filed.
A plan's Approve settles the sketches it names, and those are filed with the plan, not again as their own.

## Stale

> **Rule.** A written section is stale when a merge after it changed a file mapped to its feature, and it reads `stale since #<pr>`, the first such merge.
> Why: the section was true of the code it was written against, and nothing says it still is.

The merge of the Job's own pull request does not make that Job's sections stale, because the Job wrote them inside the work the merge carries.
A merge is kept with the files it changed, so the mapping is read again when a page is read.

## Health

> **Rule.** A mark always carries its reasons, and a source Fleet does not keep is not guessed.
> Why: a mark with no reason cannot be argued with, and a guess about a source reads as a fact about the feature.

Each feature in the list and on its page reads `good`, `watch` or `poor`, with a reason for each fact behind it: a kind, one short sentence and, where there is something to open, a target.
`good` has no reasons.
It is worked out on each read, from what Fleet already keeps, with no model and no call to the forge.

| Source | Reads as | Mark |
|---|---|---|
| A flaky test under a fix Job whose test map edges reach its files | `flaky test <name> reaches it` | `watch`, `poor` from three |
| A written section stale | `<section> section stale since #<pr>` | `watch` |
| The test map holds edges and none reaches its files | `no test reaches its files` | `watch` |
| An open link of kind `bug` | `open bug: <title>` | `watch`, `poor` from three |
| A Check, or a lint or type Check, whose last run in a live Job working in its files failed | `clippy failed on the last run of "<job>" in its files` | `poor` |

The three and the sources are chosen, not measured.
A source Fleet holds nothing for adds nothing: a test map never fed gives no `no test reaches its files`.
Left out, because Fleet keeps nothing per file for them: a pull request's forge checks and main's CI state.

## The page condensed

A condensed page is text for an agent, about 1,000 tokens, counted as characters over four.
It holds, in this order: name, area, what it is current as of and the stale marks; the Jobs on it now; a line for each open pull request of someone else on it (see [Who's on what](#whos-on-what)); the top five entry points; the test command; the newest three open bugs; how it runs in one line; designs as titles; debt in one line; and one line saying how to fetch a full section: `get_feature_page` with `feature` and `section`.
When it is over the cap the last of these go first, and the head and that line always stay.

## Handing a Job its pages

The mod's hooks hand a Job the page of a feature at three moments, and Fleet decides each time whether that page was handed before.

| Moment | Which pages |
|---|---|
| A prompt names features | Each feature it names, by a `Feature: <slug>` line or by its slug between backticks |
| A subagent starts | Each feature its prompt names, in the same two ways, added to the prompt |
| The Job reads or searches a file | Each feature that owns the file or the folder, at most three a call and the rest at the next read |

> **Rule.** A feature's page is handed to a Job once.
> Why: the page costs about a thousand tokens and says the same thing the second time.

The page rides on the result of the call that reached it, so the agent reads it before it digs.
A read or search that was turned away hands nothing, and neither does a search of the whole repository or a file outside the Job's checkout.
Fleet keeps the record per Job, holder and feature, so it holds across turns and a restart.
A subagent has a context of its own, so it is handed a feature's page whether or not its Job was, and then once itself: its own reads and searches are mapped the same way.
A Fleet that is out or slow hands nothing and the read goes on.

## A note on a screen

A note he leaves on Bridge with the annotation layer goes to the Jobs of the feature its screen belongs to.
Fleet routes it by rule, and the Jobs decide whose it is.

> **Rule.** Fleet sends the note to every live Job on the feature, and the first Job to claim it takes it.
> Why: the owner bounces between Jobs and cannot tell whose a note is; the agents read the change it asks for and know, and Fleet's part is the repeatable routing (the owner, 27 Nov 2026).

A note knows the screen it was made on, and Bridge keeps one map from each screen to the modules that draw it (`crates/bridge-native/src/annotate/drawn_by.rs`).
Those paths map to features as any file does, by [Which feature owns a file](#which-feature-owns-a-file), and the Jobs on them are the ones `list_features` names.
A whole screen's modules are too coarse to name one feature: no feature owns the folder that draws an open Job, which holds files of a dozen.
So the note also names the features the screen shows: those the open Job writes to (`SessionRecord.features`), or the feature whose page is open.
Fleet sends to the Jobs on those first, then to those on the features the paths map to.
The `Feature:` lines in the note's text come from the spot alone, its source file or its component, never from the open Job's features: those only route it.
With no project picked in the title bar, Bridge reads the paths in each project Fleet lists, since Fleet reads a path only in a named project.

| What Fleet finds | What happens to the note |
|---|---|
| One live Job on the feature | It is given the note at once, with nothing to claim |
| Live Jobs on the feature | Each is sent the note, with a line naming the others and asking it to call `claim_note` with the note's id if the change is its own |
| A Job claims it | It holds the note, whose file names it so its `mark_annotation_done` is served; the others get a row naming which Job took it, which wakes nothing, and drop it; a later claim is refused, naming that Job |
| No claim within three minutes | Fleet gives it to the live Job that last wrote one of the screen's files, else to the first Job on the feature, and tells both |
| No live Job on the feature | Fleet starts one at once, titled with his words, with the notes as its first turn, and it holds them |
| Every Job it was sent to ended before the wait is over | Fleet starts a Job for it as it does where none is live: a note is never dropped |
| The paths map to no feature | Bridge offers its Job picker, as before |

In the note's card the first choice, and the one Enter takes, is "<Feature>'s Jobs", with the Jobs named under it and "The first to claim it takes it."; with one Job live the line reads "<Job> gets it.", and with none the choice reads "Start a Job for <Feature>".
The Job picker and Start job stay beside it.
The picker lists the Job open where the note was made first, under "Open Job"; then the Jobs on each of the note's features, under the feature's title; then the Jobs on other features of the same areas, under the area's title; then every other Job, set apart by a rule.
Each Job is listed once, in its first band, and a band with no Job is not drawn; the filter and the ⌥1 to ⌥9 keys work across all of them.
After the send the card reads "Sent to <Feature>'s Jobs", and "<Job> took it" once Fleet publishes `note.claimed`; sent to one Job, it reads "Sent to Job <Job>", as a send from the picker does.
The wait is `note_claims::UNCLAIMED_AFTER`, chosen and not measured.

## Docs and tickets a Job read

A page shows the docs and tickets that shaped a feature's work, as two lists of links beside the Jobs and pull requests.
A **doc** is anything a Job read from outside the code: a web page, an MCP server's answer, or a markdown or doc file in the repository, under `docs/` or outside the source folders.
A **ticket** is an issue or tracker item, as a GitHub issue, a beads id or a Linear or Jira item, and it has its own kind of link because the page shows it in a card of its own.

> **Rule.** A read becomes a link only when the same Job then writes a file the feature owns.
> Why: a Job reads a great deal that never shaped what it built, and a page that lists all of it says nothing.

The mod hears the call and its result and tells Fleet the call, what it named, and a title and a first sentence cut to about 300 characters together.
The Job reports nothing, and Fleet decides which calls were reads of a doc or a ticket and which were not: a server's call that changes something is not one, nor is a source file, `CLAUDE.md` or a server that stays on this Mac.
Fleet keeps each read the first time it hears it, per Job.
When the Job writes a file a feature owns, by the rules in [Which feature owns a file](#which-feature-owns-a-file), the reads it kept so far are linked to that feature, the newest twenty.
A read after the write is linked by the Job's next write, never by the one before it, and a read in one Job is never linked by another's write.
A link is one per Job, feature, kind and address, so reading a page again or writing again adds nothing, and the page shows an address once, under the newest Job that read it.

Fleet sees the order of the read and the write and nothing of whether the Job quoted or acted on what it read, so the order is the whole test.
A page that was fetched and read in the same Job as an unrelated edit is linked all the same.

A link carries the title and the first sentence of what was read, and where Fleet did not see the result it carries the address or the id alone.
A link whose address no longer answers keeps what it said and reads as `gone`.
The state is on the link; nothing checks yet.

A Job may write a gist for a doc or ticket it read, at its end, as `gists` in its `write_feature_sections` call: `{target, gist}`, one line of what the doc says that bears on the feature, in its own words.
It applies to the read links of that Job under every feature its projects hold, is cut to 200 characters on one line, and wins over the first sentence: a first sentence heard later does not replace it, and the page serves it with `gist_by_job`.
A target the Job never read and linked is refused as `fleet.gist_not_read`, and a blank gist as `fleet.gist_blank`.
In the `owed` answer of `write_feature_sections`, Fleet names the docs the Job read under those features, eight at most.

> **Rule.** A gist is never required, and a done claim never lists one as owed.
> Why: a Job that read nothing worth summarising should not be held for a line it has nothing to say in, and a gist written to clear a row would be worse than the first sentence.

A Job whose mod is older than 0.3.78 tells Fleet no reads, and a hosted Job's writes are linked from the mod's report of them, as the files it wrote are credited to a feature.

## Holding a Job's end

> **Rule.** A feature the Job's commits name in their `Feature:` line, with a section the Job has not written since it started, is a row of the card its done claim puts to the person.
> Why: only the Job that did the work knows how the feature runs now, and a page nobody rewrites goes stale in silence.

`all_done` was refused for it, 409 `fleet.feature_sections_owed`, until 1 Dec 2026, when the owner ruled that Fleet asks him rather than block the agent.
The row names the feature and the sections owed.
A feature whose files the Job changed without naming it stays linked to the Job and is owed nothing, so a field added to a struct in thirteen files across seven features owes the one feature the commit names.
Fleet keeps what each commit names when the commit gate lets it through, and reads the Job's `commit` links as well.
A Job whose commits name no feature owes nothing, and neither does a Job with nothing pushed.
A Job that started before a feature entered the catalog owes it nothing, because approving a plan is not consent to change a Job already running.
The person's End job is never held.
A Job rewrites a section that is still true by writing it again as it stands.

## A feature a Job names that does not exist

A Job names features in a `Feature:` trailer and in the `feature` of a sketch, page, walk or draft.
A slug the library does not hold is filed under a **pending** feature, made at once, so nothing the Job did is lost.
A pending feature is listed under the area `pending`, with no prefix and no line.

> **Rule.** A pending feature is made only in a library that has a feature already.
> Why: the earliest `added_at` across a project is when it was seeded, and a pending feature in an unseeded project would move it.

His Draft as Pending and Read them are the exceptions, see *Starting a library*.

Fleet reads, for a pending feature, the Jobs that named it, the files filed under it and the features whose prefixes cover those files.
He settles it with one of three options.

| Option | What it does |
|---|---|
| Confirm | `upsert_features` with state `confirmed`, an area, a title and a line. The feature keeps what was filed under it |
| Merge into an existing feature | `change_feature` with `into`. Its prefixes, entry points, links, files, sections, asks, the Jobs that named it and its docs' checks move to the target, which keeps its id, its state and its `added_at` |
| Rename | `change_feature` with `slug` and `title` |

He does each of the three from the Features screen, and Bridge makes the calls.
Fleet accepts `upsert_features` and `change_feature` from a project's session and from Bridge, and from no other session: a Job's agent is refused.

> **Rule.** A merged or renamed slug stays as an alias of the feature it became.
> Why: a trailer already in git names the old slug, and Fleet reads it again each time, so without the alias it would make the pending feature again.

Two seeded features that are one may be merged, and the merge is undone by keeping the feature again through `upsert_features`.
That keeps the feature and its prefixes and entry points, and takes the alias away, but the links, files and asks that moved stay with the target.

## Floor plan

A feature's page carries a floor plan: the project's code map, with the rooms the feature owns lit and the contracts it reaches drawn as doors.
Fleet reads it from the repository's files when the page is read.
It costs no model and does not read the code graph.

A room is a module.
Fleet walks each repository the project holds and takes the folder of each build manifest: `Cargo.toml`, `package.json`, `go.mod`, `pyproject.toml`, a Gradle `settings.gradle(.kts)`, `pom.xml`, `.csproj` and `Package.swift`.
A module is named as its manifest names it, and carries the manifest it came from and the modules of the same repository it depends on.
A manifest that only lists members is a root and is no room: a virtual Cargo workspace, an npm `workspaces` or pnpm root, a Maven aggregator.
A tree with no manifest has its top folders as rooms.
The walk skips hidden folders, `target`, `node_modules`, `dist`, `build`, `vendor` and the like, stops at eight folders deep and at 3,000 folders, and keeps at most 400 modules, shallowest first.

> **Rule.** A room is lit when the feature owns a file in it by the rules above, and no other way.
> Why: a second way to say what a feature touches would drift from the first, and a Job would learn to trust neither.

A room is lit when the feature's prefix is the module's folder or a parent of it, when a prefix or a filed file lies inside it, and when no feature owns it more closely.
A prefix `crates` lights each crate under it unless a longer prefix of another feature takes that crate.

A door is a dependency out of a lit module to another module of the same repository, as the manifest declares it.
Dependencies are the ones a build needs: Cargo `dependencies`, `build-dependencies` and target tables, npm `dependencies`, `peerDependencies` and `optionalDependencies`, and not the ones only tests or tools use.
A door is a contract where the module it leads to carries a wire or API contract.
A module does when its name or the last segment of its folder is one of `api`, `ipc`, `proto`, `contract`, `schema` or `openapi` (and their plurals), or when a `.proto` or OpenAPI or Swagger file lies inside it.
In Armada that is the `ipc` crate.

> **Rule.** A project declares no contracts, Fleet reads them off the names and files above.
> Why: a list a person keeps of the contracts is the second record that goes stale, and a name or a `.proto` file already says it.

When Bridge asks for them, each room holds its files, with each file's size in bytes as git keeps it at the checkout's `HEAD`, so Fleet opens no file to size it.
An agent's read of the page has rooms without files, so it stays small and costs no git read.
A file the feature owns is lit by the same rule as a room, and a file a live Job has written is marked as changing.
Lock files, images, fonts and test snapshots are left out.
A plan carries about 1,500 files: the feature's files and the ones being changed stay single, then the largest, and the rest are counted together by folder with their sizes added up.

A page read by `section` has no floor plan.
A repository that does not read, or a project with no module, has none either.

## Project overview

The Features screen opens a project on its overview: what it is, its code map, the features busiest now, and its glossary.
`get_project_overview` reads it from the repository's files and the library's rows, with no model.

What it is, is the first sentence of the first repository's README, with the file it came from.
The first repository is the first the project lists that Fleet serves.
Fleet takes the first paragraph of prose after the title, badges, code and lists, strips the markup, and ends it at the first full stop that is not an `e.g.`.
A repository with no README has none, and the screen draws nothing there.

The code map is the project's rooms, the modules the floor plan reads, and each room names the area that owns most of its files.
A file is counted for the feature that owns it by the rules above, the longest prefix first, and a pending feature owns none.
A room no feature owns a file in has no area.

> **Rule.** A room's area is counted from the files in it, and never kept as a second record.
> Why: a list of which area holds which room would drift from the prefixes the moment a feature moved.

The busiest features are the five with the most merges in the last 14 days, most first, each with its pull requests' numbers, newest first.
A feature with no merge in the window is not listed.
Both numbers are chosen, not measured.
The glossary is a list of `term` and `meaning`, read from the project's glossary (*Glossary*).

## Since you looked

Beside the overview, the screen says what moved since he last looked.
Bridge keeps the time he last looked and sends it as `since` to `get_since_you_looked`.
The answer is by feature, each with a tag:

| Tag | Where |
|---|---|
| `needs_you` | The feature is pending and waits for his Confirm |
| `changed` | A pull request merged on it since, and it was in the catalog before |
| `new` | It entered the catalog since |

A pending feature is `needs_you` however old it is, and a feature both added and merged on since is `new`, since he has not seen it yet.
Needs you comes first, then Changed by newest merge, then New by newest added.
Each feature carries one line, `what`, made from the titles of the pull requests merged since, newest first and at most three.
A merge kept before titles were kept has none, and then the line is the feature's summary.
`pulls` are those pull requests' numbers.
`paragraph` is the one short paragraph the librarian's `since_you_looked` part wrote, and it is empty where none was written.
It is served only when `since` is at or before the run that wrote it, since he may have looked after that run, and the list under it is always read live.
The part and what it spends are under *Librarian*.

> **Rule.** Fleet builds the list from merges and the catalog's own dates, and a model only ever words it.
> Why: a list a model chose would drop a feature on a bad day, and he reads it to find what changed.

A project with nothing since answers an empty `features`, and a `since` that is no time is refused with `fleet.feature_since_unreadable`.

## Who's on what

In a large team nobody knows who is working on what, so Fleet reads the open pull requests the Reviews tool already pulls, teammates' included, and sets them beside the owner's own Jobs.
Whenever the Reviews lists are read, Fleet keeps each open pull request's author, title, draft mark, head commit and the paths it changes, the first 100 of them, with a mark where there are more.
A pull request whose head is the one already kept is not read again: that is one forge read for each pull request and each new head, at the moment the lists are read anyway, and no model.
A pull request the lists no longer name is dropped, except from a read where one of the lists did not answer.
The files are mapped to features as any path is, by the prefixes a feature owns and the files Jobs filed under it.

`get_whos_on_what` answers by feature, each with a cell for every person on it:

| Part | Holds |
|---|---|
| `people` | The owner first, where Fleet knows his login, then everyone with a cell by login |
| `features` | Only features with a pull request or a Job, the most people first and then by title |
| a cell | A `login`, the open `pulls` on the feature and, in the owner's cell alone, the ids of his Jobs on it now |

A feature with two or more cells is an overlap.
Fleet does not flag it: the screen counts the cells.
The owner is whoever Armada is signed in to the forge as, else the forge command line's account.
His Jobs are the ones the feature's page lists as on it now.

> **Rule.** A Job is told of a teammate's open pull request on a feature in the page it is handed, and the owner is not told by a notice.
> Why: the Job can change what it does with it, and the owner has the screen to look at when he wants to.

A page handed to a Job names each open pull request by someone else that changes a file of the feature, newest first and at most five: `Open elsewhere: #412 "Start card remembers the last workflow" by priya touches this feature.`
Where Fleet does not know the owner's login nobody can be called a teammate, so the page says nothing of the kind.
The pull requests are those the Reviews lists name, so the screen shows none until Reviews has been read once.

## Sub projects

A sub project is a group of Jobs the owner picked in the Jobs list and named, toward a goal in his words.
He picks them with ⌘-click or a right click and Start a sub project, and gives it a name and a goal.
The Jobs list draws it as a heading on top of the list, with its Jobs nested under it.

`start_sub_project` keeps his name and goal, trimmed, and the Jobs in his order.
It also keeps the slugs of the features whose `jobs_now` holds one of those Jobs at the press, read as `list_features` reads them.
Those features are not read again.
Every picked Job must be filed in the sub project's project, so a sub project never spans two.

> **Rule.** Fleet keeps only what he picked.
> Why: a live Job that later writes a file of one of the features carries it in its row's `features`, and the Jobs list adds it to the group from there.

`list_sub_projects` answers the open ones oldest first, for one project or for all, and with `ended` the ones folded away.
`ungroup_sub_project` drops one, and each of its Jobs goes back to its own row untouched.

### The orchestrator

Every sub project has an orchestrator: an ordinary Job with a thread, which coordinates its Jobs toward the goal.
He talks to it as he talks to any Job.

> **Rule.** The orchestrator is a Job, not a new kind of thing.
> Why: the owner decided it, so its thread, its waiting list and every way he reaches a Job serve it as they are.

`start_sub_project` starts it before the sub project is kept, titled with his goal, in the repository of the first picked Job.
Its first message is its brief: the sub project, the goal, and each picked Job's title and id.

`start_lead` is the project's first mate's: it makes a goal a sub project with no Jobs yet and starts its orchestrator, in the repository it names or the project's first.

> **Rule.** Only the first mate, or his Promote, makes a lead, and a Job never makes itself one.
> Why: the owner decided it on 3 Dec 2026, so new work comes in through one place; his Promote is `turn_into_orchestrator`.

`turn_into_orchestrator` makes a running Job the orchestrator of a new sub project named with its title.
Its own work moves first to a new child Job, titled the same.
The child takes its slot, branch and pull requests, as a hand of its holds moves them, and is sent the handoff a context handoff carries with the Job's first message.
The child is the sub project's first Job, and the turned Job is then sent its orchestrator brief.

An orchestrator that reaches its context limit is handed on to a successor, which leads its sub project in its place and is sent its brief.

A sub project kept before orchestrators gets one from the first `list_sub_projects` that lists it, with its name as its goal.
Fleet tries that once, so a start that fails is not tried at every read.

### Leads

The orchestrator of an open sub project is called a lead.
A lead plans its goal and starts its Jobs; it never lands work of its own.

> **Rule.** A lead takes no slot.
> Why: it never lands, so a slot it held would only keep a Job that builds from one (the owner, 3 Dec 2026).

Fleet treats a lead as a Job that carries no code, whatever workflow it follows.
Its commands, such as `bd`, run where it stands, and so does a write of its own page under `.armada/documents`, which git ignores.
It is not leased a slot when it wakes, which it does on every notice from its Jobs.
A write into the code still takes a slot, so a lead that edits a file holds one as any Job does.

### Goal met?

When the orchestrator calls `all_done`, or every Job of the sub project merged a pull request or ended, the orchestrator's waiting list holds a Goal met? card.
It is Fleet's, of source `goal_met`, and carries the goal and the pull requests that landed by number and title.
Agree folds the sub project away, and `list_sub_projects` keeps it in history with `ended`.
Not yet keeps it open, and the card comes back the next time the orchestrator calls `all_done`.
Neither tells the orchestrator anything, and the card is answered, not dismissed.


The project's Dashboard lists the open issues nobody is assigned to, that no Job holds and that no pull request already closes, as the ones he might pick up.
`list_ranked_issues` maps each to the features it touches, three ways, and uses no model and asks the forge for nothing: it reads the issue lists Fleet holds, the open pull requests the Reviews lists left with their files, and the Jobs the library recorded.

| Way | An issue matches a feature when |
|---|---|
| Files of a pull request | An open pull request of the same repository names the issue in its title, and one of its files is the feature's by the rules in [Which feature owns a file](#which-feature-owns-a-file) |
| Label | A label equals the feature's slug, or its area's, with case and separators ignored |
| Title | The feature's slug or title stands in the issue's title as whole words, with case and separators ignored |

> **Rule.** A row is ranked by how many of the owner's Jobs filed a file under the features it matched in the last 30 days, each Job counted once, then the most recently updated first.
> Why: the work he has been doing lately is the work he is most likely to pick up next, and a Job on two matched features is still one Job.

An issue that matched no feature comes after every issue that did, and the row names each feature it matched and by which way, so the screen can say why it is there.
A pending feature is never matched.
The same answer lists the open pull requests that are not his, mapped by their own files, as the ones he might be interested in.
They are ranked as the issues are, the ones that matched a feature first, then the most Jobs, then the highest number.
It is empty where Armada does not know who he is on the forge, since then nobody can be called somebody else.
While the librarian holds a ranking for the project, `list_ranked_issues` answers in its order instead, see [Asking the librarian](#asking-the-librarian).

## Seeding

Armada's own catalog is kept once from a data file Fleet carries, `crates/fleet-feature-library/src/seed/armada.toml`: the seventeen areas and the features the owner approved on 16 Nov 2026, each with its path prefixes and entry points.
Fleet keeps the seed itself, on its own tick, when every repository of a project is Armada's and it holds no feature, and logs what it left out.
A project that holds Armada's repository beside another is seeded only on its session's word.
A project the seed does not fit is checked once in a Fleet run.
A project's session's `seed_features` is the same act on his word, and is refused once the project holds a feature.

> **Rule.** A seed is kept once per project, and only where a repository of the project holds the seed's marker paths.
> Why: a second seed would rewrite what has since been confirmed, merged and renamed.

Fleet leaves out a prefix or entry point none of the project's repositories holds, and the call names each.
A feature's `added_at` is the moment it was kept and is never rewritten, so the earliest across a project is when its library was seeded.

## Whose features they are

A project's features are code in the repositories it holds.
Fleet refuses to keep a feature that names a repository the project does not hold, or whose paths are held only by another repository on this Mac, with 422 `fleet.feature_not_a_member`.
A feature carries no repository unless the call names one, so Fleet reads it from the paths: the checkout that holds one of them.
A path no checkout holds yet decides nothing, and nor does a project with a repository this Mac does not have.
A project that picks folders of a repository keeps to them: Fleet lists, pages and files only a feature with a path inside a picked folder, or one that holds it, and refuses to keep one outside them with the same 422.

> **Rule.** A merge carries the gone project's catalog to the kept one, where the kept one holds no feature.
> Why: the catalog is keyed by project id, so a catalog left behind sits under an id no project has, and the kept project reads empty.

Fleet put the catalog right once per store, at its first tick after the change, before any seed.
A catalog under a project that is gone moved to the one project that holds its repository and no feature.
A feature that is code only in a repository its project does not hold was taken out, with its area where that was left empty, and so was a seeded glossary in a project none of whose repositories is Armada's.
It ran in Fleet rather than as a store migration, because the project files, the copies of his other Macs' projects and the checkouts decide it, and the store holds none of them.

## An area that grows

An area that holds more than eight features is one he splits from the Features screen, with `change_area` and the act `split`, naming the features that go to each new area.
Pending features are not counted.
A move changes the feature's area and nothing else: its slug, prefixes, asks and `added_at` stay.

> **Rule.** An area is told again only when it has grown by another eight.
> Why: a card he answered by keeping the area would otherwise come back on every tick.

The seed's largest area holds eight, so seeding raises none.

## Areas

He makes, renames, splits and merges areas from the Features screen, each with one `change_area` call.

| Act | What changes |
|---|---|
| `make` | A new area, after every area the project keeps, holding no feature |
| `rename` | Its slug, its title or both. Its features go with it |
| `split` | A new area right after it, and the features he named move into the new one. Each must be in the area split |
| `merge` | Every feature it holds moves into the other area, after the features that area holds, and the area goes |

A moved feature keeps its slug, prefixes, asks and `added_at`.
An area has no alias: a rename takes the old slug out, and `pending` is never an area's slug.
`upsert_features` still keeps areas in bulk, as the seed and a confirm do.

## His rules

He can say why a change was right, or why the catalog got something wrong, in his own words, and Fleet keeps each reason as a rule of the project's catalog.
`change_feature` and `change_area` take his words as `why`.
`reject_in_catalog` is his Not this feature, for a feature or area that is not one or for paths that are not part of a feature, and his Doesn't go together, for two features, areas or paths or more that the catalog should keep apart.
A reject keeps a rule and changes nothing else.

A rule holds his words on one line, the act he gave them with, the features, areas and paths it was about as they were named then, and when.
A reject he gave no words for is kept as what he rejected, from the titles, such as "Voting and Page actions do not go together.".
`list_catalog_rules` reads a project's rules, newest first, and `drop_catalog_rule` takes one out.

> **Rule.** Every model call that shapes the catalog carries the project's newest forty rules whole.
> Why: a rule he gave once has to hold on the next proposal, and an agent that had to choose to read the rules would not always read them.

The ask of the librarian puts them in its question, after his words and before the features.
A later rename of a feature or area does not rewrite a rule's slugs.

## Starting a library

A project that holds no confirmed or seeded feature has nothing a Job can name and nothing the seed fits.
The Features screen draws a start panel in place of the project's page while that is so, with three ways to start.

| Part | What it does |
|---|---|
| Modules in the build files | The modules `get_library_start` reads, as the floor plan reads them, each a chip, with Draft as Pending |
| Docs in the repo | The docs at the top of each repository: a README, an architecture file and the like, and a docs folder, each a chip, with Read them |
| Or feed the librarian | The Ask box, with the context `features_empty`: he pastes or drops docs into it, or says what the project does |

**Draft as Pending** is `draft_module_features`: each module becomes its own pending feature, in the area `pending`, with no model asked.
Its slug and title come from the module's name, and its folder is its one prefix in its repository, so the code map and health read it.
He confirms, merges or renames each as any pending feature, from its row.
Where the project keeps no area the press keeps one, Modules, so Confirm has a place to put a drafted row.
The press is refused once the project holds a confirmed or seeded feature, and a slug the library holds is passed over, so a second press drafts only a module that came since.
The panel goes when the first drafted row is confirmed.

> **Rule.** Drafting is the one way a pending feature is made in a library with no feature of its own.
> Why: it is his press, of Draft as Pending or of an ask, that starts the library, so the earliest `added_at` is still the moment it started.

**Read them** is an ask of the librarian through the Ask box, with the docs the panel lists as its files and `features_empty` as its context.
Fleet reads each of those docs from the project's repositories into the question, a docs folder's Markdown files one level down, because the model reads text and opens no file.
The librarian drafts each feature the docs describe as its own pending feature, as Draft as Pending keeps a module, and a slug the library holds is passed over.
Where the project keeps no area the ask keeps one, Features.
The box's card says what it drafted, and Undo takes out each draft still pending.
An ask from the box itself drafts the same way.
The keys go Draft as Pending, Read them, then the box, and Tab past the box gives them back to the list.

## Pictures

A feature is shown by what it looks like in the running app, as People in Photos shows a person by a face.
Each picture belongs to one feature, and the feature's page carries every one it has.

| Part | Where it comes from |
|---|---|
| The file | Copied by Fleet under its support folder, at `feature-pictures/<project>/<feature id>/<picture id>.png` |
| Where it came from | `url`, the page's address, or `screen`, the name of a native screen that has none, such as a walk's |
| Commit | The Job's checkout, the running server's checkout, or the kept native build |
| When, and its size | Taken at, width and height read off the PNG's header, and its bytes |
| Who took it | A Job and its id, or the librarian |

**A Job keeps a picture of a screen it built** with `add_feature_picture`: the feature's slug, the PNG's path on this Mac, and `url` or `screen`.
The path is what `browser_screenshot` answered, or a picture a native walk's `--shots` wrote.
Fleet copies the file, so the Job's scratch folder may go, and keeps the commit the Job's checkout stands at.

**The cover is the newest standing picture.**
`list_features` carries each feature's cover as `cover`, and `get_feature_page` carries every standing picture newest first as `pictures`.
`get_feature_picture` serves one picture's bytes by its id.

**Not this feature** is his press on a picture, `remove_feature_picture`, with `why` where he says what is wrong.
The page and the list stop carrying it, and the cover moves to the next.
The row and its file stay, marked removed with when and `why`, so what he taught is kept: the librarian never takes that page or screen again for that feature.
His `why` is also kept as a rule of the catalog, a Not this feature about the feature, as `reject_in_catalog` keeps one, so it reaches every catalog tell; see [His rules](#his-rules).
A press with no words keeps no rule.

> **Rule.** A removed picture is marked, never deleted.
> Why: his "not this one" is the signal the gallery learns from, and a deleted row would lose it.

**The librarian's `pictures` part takes one picture a feature** on a run, once he turns it on (it ships off, since it starts a headless browser for each feature), of the screen the feature is tied to.
A feature is tied to the screen its newest standing picture shows, a Job's or the librarian's.
Where it has none, it is tied to the page its own files route to in a web app that routes by file: Next's `app/…/page.tsx` and `pages/…`, and SvelteKit's `routes/…/+page.svelte`, the shortest route first.
A route with a segment filled in at request time, such as `[id]`, has no one address and ties nothing.
A page is taken on the project's running server, a main checkout's before a Job's slot's, at the path the picture or the route gives, by Playwright's headless shell at 1280 by 800.
A native screen is taken as the first step of the walk of that name in Armada's kept build, played with `--walk <name> --check --shots`, where a repository of the project holds the native Bridge.
Neither opens a window on his screen.
The librarian's take replaces its own last take of the same screen and never a Job's picture, and a screen whose app stands at the commit of that take is not taken again.
Where no feature is tied to a screen, or no app of the project is running, the step says so and takes nothing.
It costs no model.

> **Rule.** The librarian takes only a screen it can tie to a feature, and never guesses one.
> Why: a picture of the wrong screen is worse than none, and a person's Not this feature should be the exception, not the work.

## Librarian

The librarian is the Fleet work that keeps a project's catalog current.
It is a set of parts: `floor_plans`, `links`, `decisions`, `health`, `drift`, `retire`, `glossary`, `since_you_looked`, `gists` and `pictures`.
`since_you_looked`, `gists` and the model's part of `drift` are written by a model, so a night may spend only so many calls on them.
Only `since_you_looked`, `gists`, the free part of `drift`, `retire`, `links` and `pictures` are built into a run so far, and a run does nothing else but keep its record.
The model's part of `drift` is built and runs only on his press of Check on a feature's page, never in a run.

Settings in `settings.json` say what it does, on the Features page, `runs` first.
`features.librarianRuns` is `on_press`, `after_merges` or `nightly`, and it ships as `on_press`.
`features.librarianParts` names the parts a run does, all ten as it ships.
`features.librarianModelShare` is how many model calls a night may spend, twenty as it ships, a number chosen and not measured.
`features.librarianAskShare` is the night his asks spend from, apart from that share, and is in [Asking the librarian](#asking-the-librarian).

`run_librarian` runs the enabled parts for one project, on a press of Catch up, and keeps one record of the run: when it ran, what started it, the newest merged pull request and the commit it read through, the parts that ran, the paragraph it wrote, the calls it made and the parts it left out for the share.
`list_features` carries the project's librarian state beside its areas: the last run, the newest merged pull request it read through, and the merged pull requests since.
Fleet reads those numbers from the merge links it already keeps and does not ask the forge.
Bridge draws "not read since #N" from it.

> **Rule.** Fleet starts no librarian run by itself while `features.librarianRuns` is `on_press`.
> Why: the owner wants it on demand until it has been tested more, and a run Fleet started on its own would be one he did not ask for.

**`since_you_looked` writes the paragraph at the top of Since you looked.**
It takes the features new, changed or waiting on him since the last run that did the part, each with its merged pull request titles, which is the page's own list and costs no model.
It puts them to the small model that sorts his messages in a Job (`models.dispute`), through the same call, and asks for at most three short sentences of facts, with no advice, no narration and no dashes.
Fleet keeps the answer with the run, cut to three sentences with any dash taken out.
A first run has no earlier run, so every feature reads as new, and the prompt names the first twenty and counts the rest.

> **Rule.** Where nothing moved since the last run, the part makes no call and writes no paragraph.
> Why: the model runs only where words must be written, and a paragraph about nothing would be words for the sake of words.

**`gists` writes a one-line gist for a linked doc that has none.**
It reads the docs linked by a Job's read that are files of the project's repository at `HEAD`, where no link of the doc has a gist: no Job wrote one, and the first sentence was empty because the result was not visible.
It takes the oldest links first, thirty docs a run at most, and reads the first 4000 bytes of each from disk; an address or a doc it cannot read is left out.
It puts up to ten docs in one call to the small model that sorts his messages, each as a numbered item with its path and opening text, and asks for one line a number: a plain fact of at most twenty words about what the doc covers, with no advice and no dashes.
Fleet reads the reply by number, cuts each line to 200 characters on one line, and keeps it on the doc's read links with `gist_by` `librarian`, so the page serves it in `gist`.
A number the reply lacks leaves that doc as it was, and the next run asks about it again.
Each call is spent from the night's share, and where the share runs out the rest wait and the run lists `gists` in `skipped_for_share`.
The step is `write_gists`, after every other part.

> **Rule.** The model writes a gist only where none exists.
> Why: a Job's own words or the doc's first sentence already say it for free, so a call there would spend the share on a line the page has.

> **Rule.** A Job's gist replaces the librarian's, and a first sentence heard later does not.
> Why: a Job's words are about what it changed, and a first sentence is the weakest account of a doc.

**`drift` flags a document that names what the code no longer has.**
Its free part reads the documents linked to the project's features that are files of its repository, up to two hundred a run, and costs no model.
From each it takes the names written in backticks outside fenced blocks, up to forty: a `snake_case` or `CamelCase` word, a `name()`, `Type::name` or `module::Type`, and an endpoint such as `GET /features/page`.
It asks git whether each name was in the code, outside markdown, when the document was last changed, and whether it is now, with one search at each commit for the whole document.
Fleet keeps the names that were there and are gone, and the page's `docs` carry them as `drifted`; a document whose check finds none loses its flag.

> **Rule.** A name has drifted only where the code had it when the document was last changed and does not have it now.
> Why: a name the document invented, or one it never had right, was never the code's to lose, and flagging it would teach him to ignore the flag.

**The model's part of `drift` checks one feature's docs against its code, only on his press of Check.**
`check_docs` reads each doc linked to the feature that is a file of a repository of the project at `HEAD`, up to eight a press, and puts each to the small model that sorts his messages, one call a doc.
With the doc's text it sends the lines of the feature's paths that hold a name the doc gives in backticks, three a name, and the opening lines of its entry points, at most 8000 bytes of code.
The model answers that they agree, or with the one disagreement that matters most: a short quote of the doc, the `path:line` in the code and what the code does there.
Fleet keeps the answer for the feature and the doc, with git's ids of the doc's text and of the feature's paths, and the page's `docs` carry it as `check`.
A reply Fleet cannot read keeps nothing, and its call still counts.
Each call is spent from the night's share, counted with the runs' calls, and where none is left the press is refused in a sentence and nothing is asked.
Bridge shows the flag under the doc's row: the doc's words, the code's place and words, then Start a Job and Dismiss.
A doc a check found agreeing says when in its last line.

**Start a Job** starts a Job in the project, titled "Doc or code: " and the feature's title, and sends it a brief Fleet writes from what it kept: the feature, the doc's words with its path, the code's words with its `path:line`, and that it asks him which is right before it changes anything.
The flag stays until he dismisses it or a check finds them agreeing.
**Dismiss** keeps the flag quiet until the doc's text or the feature's code changes: a press does not ask about the doc again while git's ids read the same, and a check that reads either changed clears the dismissal.

> **Rule.** The model's check runs only on his press, and never writes a doc or the code.
> Why: he wants the model's opinion only where he asks for it, and which of the two is right is his to say.

> **Rule.** A dismissal holds until the doc or the code changes.
> Why: a flag he answered should not return on every press, as a Keep holds a proposal to retire.

**`retire` and `links` share one free step that reads features and linked docs against the code.**
It costs no model and asks git once for the files at `HEAD`, and once for each feature for the newest commit that touched its paths.
A feature whose paths match no file at `HEAD` and never did is **planned**: the code is not written yet, and the mark clears at its first file.
A feature whose paths matched files once and match none now carries a **Retire proposal**, with the last commit that touched them as evidence: "Its paths match no file since abc1234, 14 May".
A feature that has files carries one too where nothing has changed them for 180 days, and no Job has written a file of it or been linked to it in that time: "No change to its files since abc1234, 2 May; no Job on it since 3 Apr".
The 180 days are chosen, not measured.
A linked doc that is a file of the repository and is not at `HEAD`, nor on disk, is marked `gone` and keeps its gist; an address or a ticket never is.
Pending features and features with no paths are not read, and where git cannot be read the step marks nothing and leaves what it marked.
`list_features` carries `retire` and `planned` on a feature, and `get_feature_page` carries `state` `gone` on a doc.
`answer_retire` is his answer: Retire takes the feature out of the catalog and leaves its links, Keep holds the proposal.

> **Rule.** Retire is only proposed, never done by Fleet.
> Why: retiring hides a feature, and only the owner knows it is truly gone.

> **Rule.** A Keep holds until the evidence changes.
> Why: a proposal he answered should not return on every Catch up.

**The part spends from the night's share.**
A night is the machine's local midnight to midnight, and the share is counted in model calls for each project.
A call that fails still counts, since it was made.
Where the share is spent the part is left out, and the run's answer lists it in `skipped_for_share` so the librarian card can say "share spent".
The facts then wait: the part's next run reads from the last run that did it.

`after_merges` and `nightly` start a run from Fleet's tick, and only where the owner has set them.
A word Fleet cannot read means `on_press`.

**The Catch up card shows a run's steps, each as it moves.**
`list_features` carries the steps a run would take now, each free or model with one line on what it reads or spends: `read_merges`, `check_drift` where `drift` is on, `check_upkeep` where `retire` or `links` is on, a step for each model part that is on and built, `take_pictures` where `pictures` is on, `write_gists` last among them where `gists` is on, then `read_through`.
A run tells each step on the stream as `librarian.step`, running and then done, skipped or failed, with a line of what it did.
While a run goes, `list_features` also carries it with each step it has reached so far, so a Bridge that opens mid-run redraws the steps and Stop.
`stop_librarian` stops a run between steps: the steps after the one running are skipped, the run keeps its record marked stopped, and the catalog stays read through where the run before left it.
One run of a project goes at a time, and a press while one runs is refused.
Bridge's card is one closed line until he presses its button, which reads Catch up, Update where the library is current, or Steps where a run is going.
A press opens the card and starts the run, a run begun elsewhere opens it only on that press, and he closes it once the run has ended.
The open card is at most a fifth of the window high, and its steps scroll.

## Asking the librarian

An ask is his words, with any paths or links he dropped or pasted, put to a project's librarian from the Ask box.
The librarian answers in one line and does at most one thing, already done, which Undo takes back.
`ask_librarian` carries it, and the small model that sorts his messages (`models.dispute`) reads it.

### The screen an ask comes from

`context` names the screen, and a word Fleet does not know reads as `dashboard`.
Fleet gives the model only the acts the screen allows, and an act the model names that the screen does not allow reads as an answer.

| `context` | Screen | Acts allowed |
|---|---|---|
| `dashboard` | The project's Dashboard | Board, File, Rank, answer |
| `feature:<slug>` | That feature's page | File, answer |
| `features_empty` | The Features page with no feature | Draft, answer |
| `metric:<id>` | A metric on the Dashboard | Answer |

### The acts

| Act | Does | Undo | Move |
|---|---|---|---|
| Board | Keeps the whole board as a new layout | Keeps the layout kept before, or forgets the kept one where it was the preset | No |
| File | Keeps a path or link as a read of one feature | Drops the read, wherever Move last put it | Yes |
| Rank | Puts both might lists in the librarian's order | Forgets the ranking | No |
| Draft | Keeps each feature his docs describe as its own pending feature | Takes out each draft still pending | No |
| Answer | Says one line and changes nothing | None | No |

The reply is at most 200 characters on one line.
A board is kept only where every block is a kind and view the Bridge draws, inside the grid's columns, over no other block and at least one cell large.
A doc is filed only where it is one of his files or named in his words, under a feature the library holds, and on `feature:<slug>` under that feature unless his words name another.
A draft keeps nothing in a project that holds a confirmed or seeded feature, and passes over a slug the library holds.
Where an act fails these checks nothing is done, and the reply says so.

### Undo and Move

The card under the box says what the librarian did, with Undo, and Move where it filed a doc.
`undo_librarian_ask` puts back what the act changed and nothing else, and an ask is undone once.
`refile_librarian_ask` moves the filed read to another feature, asks no model and spends nothing, and Undo after a Move drops the read from where it now is.
Fleet holds what Undo and Move need for the most recent asks of each project (`MOST_HELD` in `crates/fleet-feature-library/src/asking.rs`), in memory.
A restart forgets them and the act stays as it was done.

### The night an ask spends from

`features.librarianAskShare` is how many model calls a project's asks may make in a night, forty as it ships, a number chosen and not measured.
A night is the machine's local midnight to midnight, and the count is kept in the store, so a restart does not reset it.
A call that fails still counts, since it was made, and its reply says the librarian did not answer.

| Press | Calls spent |
|---|---|
| An ask that answers, files or changes the board | One |
| An ask that ranks | Two: its own, and the ranking's |
| Rank with the librarian | One |
| Rank of two empty lists | None |
| Reset, Undo, Move | None |

Where no call is left, an ask or a rank is refused and nothing is asked.
An ask that ranks with one call left spends it, and the reply says the lists were not ranked.

### The ranking he asked for

`rank_with_librarian`, or an ask that ranks, puts both might lists to the model with the features each row matched and the features his recent Jobs worked on.
It answers one line a row, best first, and Fleet keeps each row's why at most 80 characters long.
The ranking is held in Fleet's memory for the project until Reset (`forget_librarian_ranking`), the Undo of the ask that made it, or a restart.
While it is held `list_ranked_issues` answers the rows it names first, in its order, each with `why`, and the rest after them in feature order, and `by_librarian` says when it ranked.
A model call that failed or named no row changes nothing, and a later ranking replaces the held one.

### In Bridge

The Ask box takes his words, and paths or links dropped or pasted into it become chips that go with them.
Its tooltip gives the night's calls spent against the limit.
Its answer is a card under it, which stays until his next ask or Esc.
The Issues block's head offers Rank with the librarian, then a Ranked chip that says when, and Reset beside it.
Each ranked row shows its why under its title.

### Refusals

| Refused | Answer |
|---|---|
| A project Fleet does not hold | 422 `fleet.feature_project` |
| No words and no files | 422 `fleet.librarian_ask_blank` |
| The night's limit spent | 409 `fleet.librarian_asks_spent` |
| An ask not held, already undone, older than those kept, before a restart, or one that did nothing | 404 `fleet.librarian_ask_unknown` |
| A feature slug the library does not hold | 404 `fleet.feature_unknown` |
| A Job's agent | 422 `fleet.not_the_operator` |

The owner's Bridge and a project's session may call the operations; the operation files carry each one's body and answer.

### Rulings

The owner ruled these on 23 and 24 Nov 2026.

> **Rule.** The librarian's answer is a card under the Ask box with Undo, kept until his next ask or Esc.

> **Rule.** The librarian runs only on his press.

> **Rule.** Asks have their own night of model calls, forty to start, separate from Catch up's share.
> Why: asking would otherwise starve Catch up.

> **Rule.** Rank with the librarian reorders the rows with a short why on each, and Reset goes back.

> **Rule.** A doc the librarian files is on at once, with Move and Undo on the card.

> **Rule.** There is one Ask box, shared by the Dashboard and the empty Features page.

## Test cases

A feature keeps its own test cases, and so does a sub project for its goal, so a UAT round starts from what the last one left.
A case belongs to one feature or to one sub project, and is numbered within it from 1, such as voting-on-takes 4.
A number is never reused.

| Part | Where it comes from |
|---|---|
| Number | Fleet, after the suite's last |
| Title, preconditions, expected result | The words its writer gave |
| Steps | Each what is done and how it is checked: a screen, a log line, a request and its response, or a command's output |
| Source | `drafted` or `imported` by a Job, with the Job, and what an import came from, or `written` by him |
| Confirmed | When he confirmed the version, absent until then |

**A Job drafts cases** with `draft_test_cases`, from the feature's page, the code and his sentences, and **imports** a sheet's or a doc's with `import_test_cases`, naming what they came from.
Either keeps the batch whole or refuses it whole.
**A case he writes** from Bridge, `write_test_case` with no connection placing it, is confirmed as he writes it.

**A case a Job wrote runs only after he confirms it**, `confirm_test_case` with the version he read, so a round never runs a case he has not seen.
`list_test_cases` with `runnable` answers only the cases with a confirmed version, and each case carries `runnable`, the newest version he confirmed.

> **Rule.** Only he confirms a case: no Job.
> Why: the confirm is the person's read of what an agent wrote, and an agent's confirm would be no read at all.

**An edit makes a new version**, `write_test_case` with the case's id, and the versions before it stay as they were, so a round keeps the version it started with.
His edit is confirmed as he writes it.
A Job's edit waits for his confirm, and the version he confirmed last stays the one a round runs until then.
`get_test_case` reads every version, oldest first.

A sub project's cases stay readable after he ungroups it, since they are kept by its id.
Cases stay on this Mac for now, as the rest of the library does, and reach his other Macs over the Mac link in armada-90r5.7.

## Glossary

Each project has a glossary of its terms: the word, what it means, and the words that mean the same and should not be used.
The librarian keeps it and Jobs fill most of it.
A Job that introduces a word gives it as `glossary`, `{term, meaning, not}`, in the `write_feature_sections` call it makes before it ends, and no Job is ever asked for one.
A term is unique per project without regard to case, so a later write of `take` replaces `Take`.
`get_glossary` reads a project's terms, and each carries the Job that wrote it.
Nothing here reads a model: the librarian's `glossary` part, not built yet, is where a model fills the gaps Jobs leave.

Armada's own glossary is seeded from the lexicon and the retired terms in [Voice and copy](../contracts/design-system/voice-copy.md), with the same rule as the catalog: kept once per project, and only where a repository of the project holds the seed's marker paths.
Only a word that means one thing in this repository is listed as one not to use, so `server`, `session`, `run`, `step` and `agent` are left out.
A term a Job wrote before the seed was kept stays as the Job wrote it.

A commit a Job is about to make is read for the `not` words of its project's glossary, in the commit's own words and not in the paths given to `git add`.
Each word found is filed as a `glossary_flag` link on every feature the Job is on, naming the word as its target, the term to use as its title and the Job.
The flag is kept once for a word and a Job, and it shows among the feature's links.

> **Rule.** A word used against the glossary is a flag on the feature, never a refusal.
> Why: the Job may be quoting the word, or the glossary may be the one that is wrong, and a refused commit would teach Jobs to avoid the word rather than say what they mean.

Sections, pull request descriptions and other text Jobs write are not read yet.

## How it is judged

Jobs on Armada should search the code less before their first edit.
Fleet counts, for each Job, the Grep and Glob calls and the shell `grep`, `rg`, `find` and `git grep` commands before its first Edit or Write, in its own turns and its subagents', from the transcripts it already reads.
`get_first_edit_searches` answers the figure a week at a time, so the week before the library and the week after can be compared.
A Job whose turns were read before searches were counted is in no week until its transcript is read again.

## Operations

| Operation | Does |
|---|---|
| `list_features` | A project's areas and features, with who is on each now, the oldest stale merge and each one's health |
| `get_feature_page` | One feature whole, with the decisions filed under it, or with `section` that one section alone |
| `get_feature_brief` | One feature condensed |
| `get_project_overview` | A project's README sentence, code map with areas, busiest features and glossary |
| `get_since_you_looked` | What is new, changed or waiting on him in a project since he last looked |
| `get_whos_on_what` | Who has an open pull request or a running Job on which feature of a project |
| `list_ranked_issues` | A project's open, unassigned issues and other people's open pull requests, each with the features it matched, ranked by his recent Jobs on them or in the order the librarian holds |
| `get_features_of_path` | The features a file belongs to, each with the Jobs on it now |
| `send_notes_to_features` | His notes on a screen, sent to the live Jobs on the features its files belong to, or to a Job started for them |
| `claim_note` | A Job takes a note sent to several, the first claim winning |
| `note.claimed` | A note sent to a feature's Jobs went to one of them |
| `get_features_by_meaning` | The features of a project that some typed words are about, read by meaning with the local language model, for the dispatch sentence's feature blank |
| `check_commit_feature` | The mod's hook asks whether a commit names its feature, and Fleet refuses it with the features its files belong to |
| `hand_over_features` | The mod's hook asks which pages a Job is owed for a read or a brief, each once |
| `write_feature_sections` | The calling Job writes sections of a feature, the glossary terms it introduced and its gists of the docs it read |
| `add_feature_picture` | The calling Job keeps a picture of a screen it built under its feature |
| `remove_feature_picture` | His Not this feature on a picture, with why |
| `get_feature_picture` | One picture's bytes |
| `get_glossary` | A project's glossary |
| `draft_test_cases` | The calling Job drafts test cases for a feature or a sub project, each waiting for his confirm |
| `import_test_cases` | The calling Job keeps test cases a sheet or a doc held, with what they came from |
| `list_test_cases` | One feature's or sub project's test cases by number, or only the ones he confirmed |
| `get_test_case` | One test case with every version |
| `write_test_case` | A new test case or a new version: his, confirmed as written, or a Job's, waiting for his confirm |
| `confirm_test_case` | His confirm of the version of a test case he read |
| `upsert_features` | A project's session, or he from the Features screen, keeps areas and features |
| `seed_features` | A project's session keeps Armada's own catalog from the seed Fleet carries |
| `run_librarian` | The owner's Catch up, or a project's session, runs a project's librarian now |
| `stop_librarian` | The owner's Stop, or a project's session, stops a project's running librarian run before its next step |
| `answer_retire` | The owner's Retire or Keep for a feature the librarian proposed to retire |
| `ask_librarian` | His words to a project's librarian from the screen he asked on, answered in one line with at most one act done |
| `undo_librarian_ask` | Takes back what one ask did |
| `refile_librarian_ask` | Moves the doc one ask filed to another feature |
| `rank_with_librarian` | Has the librarian rank the might lists with a why on each row, held until Reset |
| `forget_librarian_ranking` | Puts the might lists back in feature order |
| `check_docs` | The owner's Check, or a project's session, puts a feature's docs to the model against its code |
| `dismiss_doc_flag` | The owner's Dismiss on a doc a check found disagreeing with the code |
| `start_doc_job` | The owner's Start a Job on a doc a check found disagreeing with the code |
| `get_library_start` | The modules a project's build files name and the docs at the top of its repositories, for the start panel |
| `draft_module_features` | The owner's Draft as Pending, or a project's session, keeps each module of a project with no feature of its own as a pending feature |
| `start_sub_project` | The owner groups the Jobs he picked under a name and a goal, with the features they are on now, and Fleet starts its orchestrator |
| `list_sub_projects` | The open sub projects of a project, or of every project, oldest first, or the ones folded away |
| `turn_into_orchestrator` | The owner turns a running Job into a new sub project's orchestrator, and its work moves to a new first child |
| `ungroup_sub_project` | The owner's Ungroup drops a sub project and leaves its Jobs |
| `librarian.step` | One step of a librarian run started or ended, with a line of what it did |
| `change_feature` | A project's session, or he from the Features screen, merges a feature into another, renames it, or moves it to another area, with his reason as a rule |
| `change_area` | A project's session, or he from the Features screen, makes, renames, splits or merges an area, with his reason as a rule |
| `reject_in_catalog` | His Not this feature or Doesn't go together, kept as a rule |
| `list_catalog_rules` | A project's catalog rules, newest first |
| `drop_catalog_rule` | Takes one catalog rule out |
| `file_ask` | A project's session files an ask said outside a Job under features, see [Job story](job-story.md) |
| `get_first_edit_searches` | The weekly figure above |

## Where it lives

> **Rule.** The library is on this Mac and is not shared.
> Why: sharing it with teammates through the project's store has not been designed.

Every id in it is minted whole and no row depends on a position, so rows can move to a shared store unchanged.
What the library would hold in the clear there is in [Central store](../contracts/central-store.md#a-feature-library-stays-on-this-mac).

## Not built

- Bugs and open issues on a feature: the page reads links of kind `bug`, and nothing writes them yet.
- Asks said in a Job sorted onto features.
- The check that marks a doc or ticket link `gone`.
- The gallery on the native Features page: Fleet serves the pictures, and Bridge draws none yet.
- A picture of a web page behind a sign in, and a route a framework does not spell in its file names.
- The Ask box on a feature's page: Fleet answers `feature:<slug>`, and Bridge mounts the box on the Dashboard and the empty Features page alone.
