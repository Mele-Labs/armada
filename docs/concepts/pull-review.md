# Pull review

**What it is:** Bridge's Reviews tab: the pull requests waiting on a person, a page for each, and the review he writes on one.

---

**Kind:** Surface.

Reviews reads the forge through Fleet, and what an agent says about a pull request (the explanations, Ask and the review tools) is a run in Fleet.
Natural Search is a run across every repository, and the Walk tool is a run that needs to know where the change runs.

## The lists

| List | Holds |
|---|---|
| Requested for Review | Pull requests that name him as a reviewer |
| Team | Pull requests that asked a team he is on |
| Assigned | Pull requests the forge assigned to him |
| My PRs | Pull requests he or an agent of his opened |
| Reviewing | Open pull requests he ran a review tool on that are on none of the four above |

**Identity is the logins `crates/fleet/src/my_pulls.rs` already uses.** A pull request on two lists is one row that knows both.

**The lists are fetched when the tab opens and when Refresh is pressed.** Nothing polls.
**Fleet keeps the lists it last read**, for each project, in its store on his Mac, so they survive a restart of Fleet and a preview build.
It answers them at once and reads the forge behind them; the fresh lists follow as one event, and a failed read leaves the kept ones as they were.

**The header says how old the rows are**, as "Read 4m ago", and says nothing under five seconds.
The fresh rows are swapped in without moving his selection or his scroll, and a failed read keeps the rows and says why.

**He ran a review tool on a pull request when Fleet keeps a run of a tool, an explanation, the change sets, the overview or a practice check on it, at any head.** A question or a fix is not one.
Every row of every list carries it as `reviewing`.
Reviewing is read from Fleet's own record of runs, then from the forge by number in one call beside the four, so a pull request he opened through a search and ran a tool on is listed.
It is newest run first, and a closed or merged one is left out.

**`?project=<id>` filters every list to a project's members.** A folder member counts as its repository, so a project of one monorepo folder keeps the whole repository's pull requests.
Without it every served repository's rows are listed.

**Each list holds at most the wire's `MOST_PER_LIST` rows**, newest change first.

**A list the forge would not answer is named in `silent`.** Bridge keeps what that list held and replaces the others, so one failure does not blank a list.

## A page

**A page is the pull request's description, conversation, checks, files and commits, with its review threads and head commit.** It is read when the pull request is opened, and again when the lists are refreshed while it is open.

**The pull request open in the reader stays open until another one is opened.** Esc never closes it, and a reload of Bridge opens it again.

**A pull request reopens as he left it**: its tabs and layout, how far Files was scrolled, the threads he had open, and a reply he had begun.
These are kept on this Mac, for each pull request.

**A pull request that has moved says so under its header.** It shows only where he last looked at it on an older commit and had run tools or explanations on it.
The line holds the two commits, how many commits came between, Re-run and a close.
Re-run runs each tool and explanation kept on the older commit again, and not a question he asked.
Re-run and the close both mark the new commit seen, so the line does not come back until the head moves again.

**A pull request opened by its link has a row above whichever list is chosen**, since no list from the forge holds it. Bridge keeps the last ten across a reload.

**A file's patch is read the first time its change is shown.** The forge numbers a line by path, line and side; the diff draws no numbers, so `classic-final:apps/desktop/src/renderer/src/pr-review/patch.ts` is the one place the two meet.

**A text file the forge sends no patch for is read whole at the head** (`get_pull_request_file_content`), as the forge omits the patch of a file with too many lines and of an empty one.
The Job's pull request panel draws it in the diff's place under a sentence that says so: every line added where the file is new, every line kept where it changed.
A file Fleet will not read as text, such as an archive, keeps the forge's sentence.

**A picture is drawn as one** in the panel's Files: a PNG, JPEG, GIF, WebP or SVG file, its base beside its head where it changed, the one side alone where it was added or removed.
**A Markdown file's head has a Diff and Preview switch.** Preview draws the file at the head as the panel draws a description, and the panel keeps the choice for each file while it is open.

## Since you looked

**Fleet remembers the head he last left each pull request at**, keyed by repository, manifest and number, in its store on his Mac and never on the forge.
Bridge marks it seen when he leaves the pull request or presses Mark as seen, and never on open, so what changed since he looked holds for the whole visit.
The page and each row of the lists carry it as `seen`.

**Each row carries where it stands in his inbox, worked out in Fleet.** The first that holds wins:

| State | When |
|---|---|
| `changed_since_you_looked` | He looked before, and the head has moved since |
| `done` | His latest submitted review approved it |
| `waiting_on_author` | His latest submitted review commented or asked for changes |
| `needs_first_look` | Anything else |

His latest review is his own last submitted one, as the forge says on the list's read; a pending review is not one.
The lists stay as they are, and the state is a field of the row.

**He can ignore a pull request, and it stays ignored until he is asked of it again.** Fleet keeps when he ignored it, and the row says `ignored` while no request of him on it is later than that.
A request the forge gives no time for keeps the ignore, since Fleet then knows only when it first saw him asked.
Nothing goes to the forge.
The native inbox puts an ignored row in a folded Ignored group after Done, and a row seen at its head stays in its group, dimmed, below the ones he has not seen.

**What changed since he looked is the forge's compare from his seen head to the head.** The forge compares from the two commits' merge base, so after a rebase the change can hold commits that came from the target branch and not from the author.
A seen head the forge no longer has, as after a force-push, is the outcome `base_gone` and not an error, and Bridge offers the whole pull request.

**A file he marks viewed is kept with the commit he read it at and the forge's blob for its content then.** The page says of each whether it is still viewed: at the head it is, and at an older head only while the forge's blob for the file is the one he marked.
A mark with no blob stops being viewed once the head moves at all.

**A run can read only the change since he looked.** Started with `since`, it reads the compare's files and diff in place of the whole pull request's, and its result is kept for the range, so it never stands in for a whole run, nor one range for another.
A fix reads the head and is never ranged, and a range from a commit the forge lost is refused before anything is spent.

**He can keep a Reviews layout under a name and pick the one every pull request opens on.** One pick holds for every pull request.
Fleet keeps each layout's pane tree as Bridge wrote it and reads no further into it.
Fleet ships `Default`, which cannot be saved over or deleted: three columns, the inbox, then What changed, Files, Conversation and Checks as tabs of one pane, then Findings and Comments.
Deleting the picked layout picks `Default`.

## Your review

**The page carries his own latest submitted review and what came since it**, for the bar pinned under the title: what it said, the commit it was written on and when.
Beside it are two counts: the commits pushed after that commit, and the replies to him since: what another person said after it on the review threads he wrote on, or on the conversation mentioning him.
An app's comment is not a reply.
A count Fleet cannot work out is left out rather than guessed: the commit is not among the pull request's, or the forge gave no time.
Where Fleet does not know who he is, there is no bar.

**A review he just wrote shows at once.** The forge can answer the read straight after a write without it, so Fleet keeps the review it wrote, at the commit he read or else the head it reads after, and serves whichever of that and the forge's is newer.
The page the write answers with, the next page and his row in the lists all show it.

The wire is [what Fleet remembers of a pull request](../practices/protocol/what-fleet-remembers-of-a-pull-request.md).

## The panes

**A pull request is drawn in the split panes a Job is, and its layouts are its own.** Panes, tabs, dragging a tab, and the Layout control in the title bar are [A Job open](session/a-job-open.md)'s, with the owner a pull request and not a Job.
The Layout control saves, updates and resets a pull request's layout, and picks the one new pull requests open on.
**Pull request layouts are kept apart from Jobs'**, so arranging one never moves the other.

| Pane | Holds |
|---|---|
| Main | Overview, Files, Checks, Commits and Review, one tab each |
| Tools | A tab for each review tool and explanation he opens, and empty until he opens one |
| Comments | Every review thread the forge holds, by file and line |

**A tool or explanation is opened from the tools pane's `+`, which lists the explanations first and then the tools, with Add a tool under them.**
The keys `1` to `9` open them in that order, and the key after the last adds a tool.
An empty tools pane lists the same rows, each with its key.
A row says on hover where the tool is defined and what it replaces.

**A tool tab with nothing kept opens on its Run line.** The line says "Running this uses tokens." beside Don't ask again, and a press on Run runs it.
Where Don't ask again is set, opening a tab with nothing kept runs it.
Run again in a tab runs with no question, since he pressed it on a result he can see.
Natural Search and a new question keep the box every act that spends asks with.

**The Comments pane lists every thread, open or resolved, by `file:line`.** Resolved threads fold under their count.
A thread opens in place, to read, reply and resolve.
A press on one brings Files forward at its line with the thread under it.

## A review

**Drafts are held in Bridge until Submit.** A draft is a line comment, a comment on a file, or a reply to a thread.

**Review is a tab of the main pane, after Commits**, with the count of drafts waiting on Submit.
It holds the forge's conversation, the threads on each change and his review; it is not a tool.

**A pending comment names its file, line and code, and a press goes to it in the diff**, opening the diff again where it was folded.

**Submit posts the verdict, its summary and every draft as one review at the commit he read.** Comment, Approve and Request changes are the three verdicts.

**A comment with a blank body is refused before the forge**, as a plain comment is.

**A refused review changes nothing.** His drafts stay, and the forge's words are shown beside Submit.

**Resolve and unresolve act on a thread at the forge.** A refusal leaves the thread as it was.

## Agent runs

**A run is an agent's read-only turn about one pull request, and only a press or a rule the owner saved starts one.** Listing or opening a pull request spends nothing. A run is one of four kinds:

| Kind | Asked with | Answers |
|---|---|---|
| Explanation | How it works, User Impact, How to Test, Why, or one a person added | Themes, before and after, steps, or the problem and its cost. An explanation added by a person answers text |
| Tool | Risks, Possible bugs, API breaking changes, or one a person added | Findings, each pinned to a path and line range with a severity, title, body and comment |
| Tool | Tour | Stops in the order the change runs, entry point first, each a line on what it does and the place it is about |
| Ask | A question in his words | Markdown |
| Fix | A finding, from its card | The lines that replace the finding's lines at the head, and one line on why |

The Review tab is not a run. It is the forge's conversation.

**Each explanation and each tool is a tab of the tools pane, and its result is the tab** ([The panes](#the-panes)).
An answer to a question he asked is shown under the Overview description, and a question he asked is listed above it.

**What the agent is given:** the definition's prompt, the pull request's title, description, head commit and diff, and a checkout of the head to read.
**It can read and nothing else**: Fleet leases a bay (a slot of the repository's pool) on a branch of its own at the head, makes one model call with the read tools only, and gives the bay back clean, so a run holds no shell, edits nothing and reaches no network.
A full pool leaves the run `queued`.
The model is the tool's own `model` where its file has one, and `models.review` otherwise, which ships as the Job model and is its own setting after that.
The agent is the agent CLI, or Codex where it is installed: the run's own pick, else the tool's `harness`, else the project's `values.review_harness`, else `models.reviewHarness`.
On Codex the run is the same run through `codex exec --sandbox read-only`, which can read the whole disk where the agent CLI reads only the bay.

**The answer is JSON in the shape the kind has, and is checked before it is kept.** A finding or a change names a file the pull request touches and a range from line 1. A How to Test step names where it came from (the description first, then a README or an agent file in the checkout, up the tree from a changed path), and a doc it names must exist at the head.
A Why link is an http or https address.
**A finding's comment is words he can post on the pull request as they are**: one or two plain sentences to the author on what is wrong and what to do, at most 280 characters, with no jargon, no narration of the agent's reading and no detail dump.
A finding with no comment, a comment of three sentences or one past the length fails the run.
The rule is [the review-run brief](../contracts/agent-prompt/5j-the-review-run-brief.md)'s.
**A fix is asked only for a finding on the head's lines of a file the pull request changes**, and Fleet refuses one on the old lines or outside the change before anything is spent.
Fleet reads the lines the finding names from the bay at the head and keeps them as the fix's before, beside the finding's place, so the agent writes only the lines after and why.
A finding past the end of its file, an empty fix, or a fix that is the lines as they are is a failed run.
**An answer that fails any of this is a failed run with its reason, and is never a result.** A failed run does not count as kept, so pressing again runs again.

**A result is kept for the commit it read.** It is keyed by repository, pull request, head commit and kind and name.
A fix's name is the finding's path, lines and title, so two findings of one title are two fixes.
Opening a run that has a kept result shows it with no run and no spend.
A pull request whose head moved still shows the old result, with the commit it ran on, and Bridge marks it out of date.
Run again is the one press that spends on a commit that already has an answer.
A run's cost is kept with it.

**Progress is three small events.** A run is `queued`, `running`, then `done`, `failed` or `stopped`, and each change arrives as `review_run.changed` carrying the run whole.
Nothing streams, and the text of an answer is never sent in pieces.
A reconnecting Bridge reads the runs again, since the event is not replayed.
A run the last Fleet left going ends failed the first time anyone asks, and its bay is given back.
**Stop ends a queued or running run** (`stop_review_run`): its model call ends, its bay goes back, and it is kept `stopped`, with nothing found and no failure.

**A rule can run tools on a Job's pull request** (`run_review_tools`), each at the moments its own `on` names.
`on` is any of `opened` (the Job opens the pull request), `push` (a push to its head) and `ready` (the Job calls `ready_for_checks`), and a tool with no `on` runs on `opened` only.
[Workflow](workflow.md), *A rule that runs review tools*, owns the act's file text, its triggers and its narrowing.

**A push re-runs a tool only when it touches that tool's scoped paths**, and a tool with no scope reads every push.
Each tool the rule picks starts if its narrowing admits the Job, by the Job's workflow, the files the pull request changes and the features those files belong to.
The tools one moment starts are one set, kept by Fleet, so a Fleet that stopped mid-set still finishes it.

**A tool he starts by hand from the Review tab joins the same set** of each live Job that holds the pull request, so the Job is told its end in the same words.
Tools he starts together are told once, and a tool he starts after a set was told tells the Job again once, with the whole set.
A pull request no live Job holds tells nobody and keeps no set.

**When the last tool of a set is done or failed, the Job is told once**: every finding with an id, its place and a sentence of detail, and each tool that failed with Fleet's reason.
The word is sent where nothing was found too, and then says there is nothing to mark.
[The brief to the Job](../contracts/agent-prompt/4a-injected-turns.md#the-review-tools-report) owns its wording.

**The Job has one fix round.** It fixes the findings it agrees are clear, commits and pushes, and marks each with `mark_check_finding` and the commit, which Fleet reads on the pull request's branch.
It marks a finding it holds to be wrong `disputed`, with one sentence of reason, and brings any other to the owner by marking it for him, with a sentence on why.
The wire is [the review tools a rule runs on a pull request](../practices/protocol/the-checks-a-rule-runs-on-a-pull-request.md).

**The round ends with a re-run of the tools its push changed.** Once every finding is marked and the fix is pushed, Fleet runs again each tool that found something whose scoped paths the push touched, at the new head, and the Job gets no second automatic round.
A tool that found nothing runs again only where its `on` holds `push`.
A round that ends with nothing fixed re-runs nothing it found, and a push it took in while a finding was unmarked still runs the tools whose `on` holds `push`.
A finding the Job fixed clears when its tool comes back clean.
The thread shows the set as one `pr_checks` row, replaced as a tool moves and as a finding is marked.

**One card in Needs you for each pull request, raised only when something is left after the re-run.**
Left is each finding not cleared or waived, disputes and findings the Job never marked among them, and each tool that failed.
The card names the pull request and what is left, puts the Job's dispute beside its finding, marks which findings hold the merge, and says in one line what the Job fixed.
Each finding is one row that opens to its detail, up to 12 of its lines as the head holds them, the dispute and its acts.
Its file opens the pull request's Files, and Discuss quotes it into the Job's message box.
A pull request with nothing left raises no card.
The pull request's tools pane shows each finding's mark, whether its tool is blocking, and a dispute with its reason.

**A finding left on the card clears one of three ways.**

| The owner | Act | Then the finding |
|---|---|---|
| Waives it, with one line of reason kept with the pull request | `waive_check_finding` | Is `waived` |
| Sends it back to the Job | `send_back_check_finding` | Is `sent_back`; the Job has one more round for it alone |
| Rules on the Job's dispute | `rule_on_dispute` | Is waived if he agrees, and sent back if he does not |

**He can also dismiss a finding, or the whole card, to take it off Needs you.**
Dismiss on a finding is `dismiss_check_finding`, and the card's own Dismiss dismisses each finding on it.
A dismissed finding stays off the card across a restart, until a re-run of its tool finds it again, and the card asks again only for a finding he has not dismissed.
The Job is not told, and a dismissed blocking finding still holds the merge: only a waive or a clean re-run clears it.
On a Job his other Mac holds, both run on that Mac, and the card changes on both.

**A blocking finding holds the merge.** Armada does not land a pull request while a finding of a blocking tool is open, and the Job cannot call `all_done` past one.
A finding is open until a clean re-run clears it or the owner waives it, and a finding of an advisory tool holds nothing.
A blocking tool that failed to run holds the merge too, until it runs again or the owner waives it (owner, 2 Dec 2026).
The hold is Armada's own landing: a merge made on the forge itself is not stopped.
The owner's decision of 2 Dec 2026 reverses the earlier rule that checks never hold the merge.

**A tool's `blocking` is set per project and defaults to false.** It is the tool's entry in the rule, so the same tool can block in one project and advise in another.

**A spend cap holds the runs a rule starts.** The rule's `cap_cents` is the most one pull request's runs may cost, counted from the cost kept with each run.
At the cap, the runs still to start wait and the set is `held_at_cap`, and the card says so with the cap and asks him to run them.
Every run kept for the pull request counts, the ones he started by hand included.
Letting them go on lasts until the next push: the held runs start, and so does anything the rule starts before the head moves.

### Ask me

**A check is set to start Auto or Ask me** (`ask: true` in the rule, owner, 3 Dec 2026).
Where a moment of an Ask me check matches on a pull request, it does not run: Fleet raises one ask in Needs you for that pull request, listing each such check with its name, model, scope and whether it blocks.
Another moment that matches, such as a push, adds its checks to the open ask, each once, and never raises a second.
He ticks the checks to run: `run_asked_checks` starts those, counted toward the cap as any run, and skips the rest, and `skip_asked_checks` skips some or all.
A blocking check waiting holds the merge and the Job's `all_done` (`SQL safety waits for your OK`) until it is run, when the usual blocking rules take over, or skipped.
The ask comes before any run and is its own item, apart from the card of what a fix round left.

## Switching review tools on

**No check runs in a project until the owner switches one on.** Armada carries no rule that runs review tools, so a project with none runs none.

**The checks are in Settings › Pull requests › Review tools**, one row for each tool the project's repositories have.
A row names the tool, where it came from and its model, and carries a switch, chips for its triggers (PR opened, Push, Job ready, Others' PRs), Blocking or Advisory, and its scope, and Edit.
Others' PRs is `others`: the tool is offered on a pull request no Job opened, with Run review and Not now, and never runs by itself.
`others` replaces the project's `review_on_new_pr`, which Fleet still reads so nothing is lost, and Bridge's next save of the rule moves it onto `others`.
A press on a chip switches it, Edit opens the tool's prompt, model and files in place, and New check adds a tool.
The Model field opens the composer's harness, model and effort panel, whose first row, Review model, leaves the file naming none.
The Files field writes the rule's `only.paths` for the tool, and empty is all files.
A row switched off keeps its chips, drawn quieter and pressed the same, so a check is set up before it runs.
The foot holds the cap per pull request, in dollars, and says it is kept with the project.

They edit one rule, *Review my PRs* (`review_my_prs`): its tools, each with its `on`, `blocking`, `ask` and narrowing, and the rule's `cap_cents`.
A switch off keeps the tool in the rule with `off: true` and its settings, and Fleet never runs a tool that says `off`.
The first switch on or chip pressed makes the rule, and it goes once no tool is on and no tool switched off has settings of its own.
The scope chip says All files, or the paths the tool is narrowed to, and a press on it opens a box of globs split by commas, which Enter keeps and Esc puts away.
The paths narrow every trigger: a tool runs only when the pull request changes one of them.
A tool's prompt, `model`, `effort` and `harness` stay in its own file ([Review tools](#review-tools)); the rule holds the rest.

**The rule is kept with the project, wherever the project is kept** ([Project](project.md)), as a piece within the project and saved at once through `save_lifecycle_piece`.
**The Workflow editor shows the same rule**, as a rule whose Do field is *Run review tools*, with each tool a chip and a row under the sentence for what narrows it.
A change in either place is a change to the rule in the other.

## Change sets

**A pull request is read as a few sets of change, each with one purpose**, such as a migration, the data layer, the logic or an API.
Three run kinds read it that way, each an agent run like any other, kept per head:

| Kind | Answers |
|---|---|
| Change sets | The sets in the order they run, each with a title, a kind, one sentence of purpose, its area and its hunks in the order they run |
| Overview | Blockers, risks and possible bugs, each in a set, with a title, one sentence of reason and a place |
| Practices | One set held to the repository's own practices for its kind and area: each practice met, missed or not applicable, with a note |

**A set names hunks, never their text.** The agent is told every hunk of the diff by an id Fleet gives it, and answers ids, so a set cannot name a hunk the diff does not have, or one hunk twice.
A hunk it puts in no set is kept in a last set of kind other, so nothing in the change goes unseen.
A set's id is Fleet's, `set-1` on in the order the sets run, and its area is the directory every one of its hunks is under.

**The overview and a practice check stand on the sets kept at the same head**, and are refused until the sets are run.
The overview is told the review tools Risks, Possible bugs and API breaking changes as the repository resolves them, and its reason is one sentence under the finding comment rule.

**Practices are read from the repository's own docs once for an area and kind, and kept in the practice catalogue.**
The first check for an area and kind finds the docs that state practices for that kind of change there, reads them into checklist items and checks the set.
The items are kept by repository, area and kind, with each doc's blob at the pull request's base.
A later check for the same area and kind, on any pull request, reads no doc and checks against the kept items, unless a doc's blob at its base has moved, which reads them all again.
A practices result says when the items were read and from which docs.
A read that finds no doc is answered with no checks and kept nowhere, so the next check looks again.

**What changed is an explanation run for only the change since he looked.** Bridge asks it when a pull request that changed since he looked is opened, from his seen head, and it answers one plain paragraph.
It is kept for that range and head, so opening the pull request again shows it with no run.

## Natural Search

**Natural Search is the last entry of the list dropdown, and it opens a box in place of the list.** Sending it asks first, with the same box every act that spends asks with.
Bridge reads the searches kept when the tab opens and on Refresh.
A pull request a search turns up opens like any other, even where it is on none of the four lists.

**A search is one run of kind `search` over every repository Fleet serves, and only a press starts one.** The words are his.
Fleet lists the open pull requests (the newest forty, one forge call), reads the files each changes, and reads the paths he has touched from each repository's own history under his logins and the repository's configured identity.
It makes one model call, `models.review`, **with no tools at all**: the pull requests' titles, branches and file names were written by other people, so they are handed over as data and there is nothing for their words to reach.

**Every match is held to what Fleet gathered.** An answer is `{"matches": [{repository, number, reason}]}`.
A match that names a pull request that was not in the open set, names one twice, has no reason, or has a reason that is not one line of at most 200 characters fails the run with that reason, and no match is shown.
An empty list is an answer.
Nothing open is an answer too, with no call.

**A search is kept under his words, lower cased and single spaced, and has no out-of-date mark.** Pressing the same words shows what is kept with no run and no spend.
Run again is the one press that spends.
A kept search is dropped when he removes it, and Fleet drops the row, so it is gone after a restart too.
One still going is not stopped; it finishes and is kept again.
A search the last Fleet left going ends failed the first time anyone asks.
Progress is `review_run.changed`, as for any run.

## Walk

**The Walk tool is a review tool, a tab of the tools pane, and it asks first like the others.** It is a run that writes a walk against a place.
The place is where the change runs: a web address, an API base, or both.
It is Fleet's and never the agent's.
Fleet validates it before the run starts, puts it in the brief, and writes it into the kept result itself, so a walk cannot name a place it was not asked to write against.
The agent answers a web walk (steps the walk window plays, checked as `show_window` checks them) or an API walk (up to a hundred requests, each a method, a path on the base and what to look for in the response).

**Where the change runs is found in the person's order, and finding spends nothing.** Each source is tried only if the one before found nothing.

| Order | Source | Gives |
|---|---|---|
| 1 | The pull request | A deploy bot's comment naming a preview or deployed address, else the details address of a passed check named for a preview or a deploy. A place that is already running |
| 2 | What Fleet remembers | The place kept for this repository and the area of code the pull request changes. The area is the directory, two deep at most, with the most changed files, and a place kept for a directory above it covers it |
| 3 | Asking him | Bridge's. Nothing found leaves `place` absent and Bridge asks, and what he answers is remembered for the area unless he unchecks it |

**A place is deployed or pulled down.** A deployed one is already running and holds nothing.
A pulled-down one carries the command that starts it, which is his own text, typed in the sheet or remembered from it, and an agent never writes one.
Places are kept per repository and area, one each, and listed, edited and forgotten under "Where changes run", which `⇧W` opens.

**Walking a pulled-down place pulls the change into a leased bay.** Fleet leases a bay at the pull request's head, starts the command there as a server under the machinery `start_server` uses, and asks the address until it answers, for two minutes at most.
Progress is `review_walk.changed`: `checking_out`, `starting`, `ready`, then `closed`, or `failed` with the reason.
A walk that fails has already given its bay back when the event says so.
The walk then plays in Armada's real walk window, web walks on the page and API walks as requests sent to the base.

**A held bay always goes back.** Bridge closes the walk when its window closes, and a server that ends on its own gives the bay back.
The held bays are also written down (`review_walks`), and at the start of every review walk call Fleet gives back any held bay it is not serving, which is how a bay a dead Fleet held is found, and any held for more than a day since it was opened.
The server is stopped first, the bay released next and the row deleted last, so a Fleet that dies between them leaves the row for the next sweep.

**A walk note on a pull request no Job holds stays in Armada.** It is never a draft comment on the forge.

## Review tools

**A review tool or explanation is one file: its kind, its name, its prompt and, optionally, its `model`.** What shape its answer takes is not the file's to say.
A tool answers findings, the four explanations Armada carries answer the shape their id has, and any other explanation answers text.
**`model` is a front matter key naming the model the tool runs on**, so a narrow, scoped tool can run on a cheaper one; a file without it runs on `models.review`.
`effort` names how hard it thinks (`low`, `medium`, `high`, `xhigh` or `max`), and a file without it thinks at the model's own; a file naming another word is left out and named.
`harness` names the harness it runs under, and Fleet runs one today, so a file naming another is refused when it is run.

| Place | Whose | Wins over |
|---|---|---|
| Armada's own | Carried in the binary | |
| `<repository>/.armada/review-tools/` | The repository's, for everyone on it | Armada's |
| `~/.armada/review-tools/` | His, in every repository on the machine | The repository's and Armada's |

**A review tool is a piece, and takes the places every piece takes**: [Who sees each piece of configuration](../design/who-sees-each-piece-of-configuration.md) owns the model.
A new one is his, and nothing of it reaches the repository or anyone else until he presses Commit to repository or Share ([Kit](kit.md#commit-to-repository)).
His are read from `~/.armada/review-tools/` on this Mac, whatever place the repository's other pieces are kept at.

**His own wins over the repository's**, so a teammate's commit never replaces a tool he set up.
Where Kit's hides a repository tool of the same id that says something else, `list_review_tools` carries `hides: "repository"` on it, and Bridge draws the eclipse glyph on it, its tooltip naming the repository's tool it hides.
The glyph is on the tool's row in the tools pane's `+` and in the empty tools pane's list, and on its tab's head; the `+` row's hover also says what it replaces.
Two copies that are the same carry nothing.

**The name lower cased with its words joined by a dash is the id**, so two places define the same thing by naming it the same.
A file that does not fit (no front matter, an unknown key, no prompt, two files of one id in one place) is left out and named, and the rest stand.
The Add sheet writes one file into Kit or the repository.
Commit to repository copies one of his into the repository under `.armada/review-tools/`, by a Job of its own whose pull request carries it alone, and his stays ([Kit](kit.md#commit-to-repository)).
A save that would replace a file of the same id is refused unless the press said to overwrite.

## Send to a Job

**A pull request a Job of his holds says so on its row**, from the same owners data the pull request panel uses.
Send to Job and Request changes to Job go to that Job.
A note on a pull request with no holding Job stays in Armada.

## Notes for the Job

**He can leave a note on a line of a pull request's diff for the Job that holds it.**
Fleet keeps the notes in its store on his Mac and never posts one to the forge, and they are not the review's drafts, which are comments he means to publish.
Bridge sends the unsent notes to the Job as one numbered message, and the Job a note was sent to resolves it with `resolve_pull_request_note`.
The notes bar stands at the right of the strip under the panel's head, with where the pull request stands at its left, in the same place on every tab.
A note whose line a push took out of the diff stands in a list under the notes bar, with its words, its file and line, and Discard.
Discard removes a note from his Mac, and a sent one from his list alone: the Job keeps the message it was sent.
Discard in a note's box closes it and forgets its words, where Cancel keeps them for the next time.
The wire is [the owner's notes on a pull request's lines](../practices/protocol/the-owners-notes-on-a-pull-requests-lines.md).

## Native Reviews

**Native redesigns Reviews and does not port this tab.** The row for Reviews in [Native Bridge](native-bridge.md), under Where native departs from the Electron Bridge, owns what the screen draws.
It reads the routes Fleet already serves for the lists, the page, the seen heads and the review, and adds two things on top.

| Native adds | What it does |
|---|---|
| The review-requested call | A toast in Armada, or a Mac banner when Armada is not in front. A press opens the pull request in Reviews |
| The figure on Reviews in the places strip | Counts the requests made to him by name that he has not opened. The Dock badge counts the same ones |

**A request made again after his review counts as unopened until he opens the pull request's page again.**

## Where it lives



| What | Where |
|---|---|
| Wire types | `crates/ipc/src/pull_reviews.rs` |
| Lists route | `crates/ipc/operations/get_review_lists.toml` |
| Resolve route | `crates/ipc/operations/resolve_review_thread.toml` |
| Page and review | `crates/ipc/operations/get_pull_request_detail.toml`, `crates/ipc/operations/write_pull_request.toml` |
| Lists in Fleet | `crates/fleet/src/pull_review_lists.rs` |
| Seen heads, viewed files, the inbox state, the compare and layouts | `crates/fleet/src/pull_review_memory.rs`, `crates/store/src/pull_review_memory.rs`, `crates/ipc/src/pull_review_memory.rs`, `classic-final:packages/protocol/src/pull-review-memory.ts` |
| The compare at the forge | `Forge::pull_request_compare`, in `crates/adapters/src/api_forge/compare.rs` and `crates/adapters/src/pull_request_patch.rs` |
| Store | `classic-final:apps/desktop/src/renderer/src/pr-review/store.tsx` |
| The panes and the tools list | `classic-final:apps/desktop/src/renderer/src/pr-review/panes.tsx`; the layouts are `prPanes` in `classic-final:apps/desktop/src/renderer/src/job-panes/store.ts` |
| The Comments pane | `classic-final:apps/desktop/src/renderer/src/pr-review/comments-pane.tsx` |
| The line for a moved pull request | `classic-final:apps/desktop/src/renderer/src/pr-review/moved.tsx` |
| Runs in Bridge | `classic-final:apps/desktop/src/renderer/src/pr-review/store-agent.ts`, `runs.ts` |
| Natural Search in Bridge | `classic-final:apps/desktop/src/renderer/src/pr-review/store-search.ts`, `crates/fleet/src/review_searches.rs` |
| The Walk in Bridge | `classic-final:apps/desktop/src/renderer/src/pr-review/store-walk.ts`, `walk.tsx`; the window is `classic-final:apps/desktop/src/main/capture/` |
| Walk wire types | `crates/ipc/src/review_walks.rs`, `classic-final:packages/protocol/src/review-walks.ts` |
| Remembered places | `crates/fleet/src/walk_places.rs`, `crates/store/src/walk_places.rs` |
| Run and definition wire types | `crates/ipc/src/review_runs.rs`, `classic-final:packages/protocol/src/review-runs.ts` |
| Run routes | `crates/ipc/operations/start_review_run.toml`, `get_review_runs.toml`, `review_run.changed.toml` |
| Definition routes | `crates/ipc/operations/list_review_tools.toml`, `save_review_tool.toml` |
| Run engine | `crates/fleet/src/review_runs.rs` |
| A rule's tools, their narrowing, the set and the word to the Job | `crates/fleet/src/lifecycles/reviewing.rs`, `crates/fleet/src/check_sets.rs`, `crates/store/src/check_sets.rs`, `crates/core-model/src/rule/narrowing.rs` |
| When the tools run, the fix round and its card, the merge hold and the cap | `crates/fleet/src/check_triggers.rs`, `crates/fleet/src/check_rounds.rs`, `crates/fleet/src/check_caps.rs` |
| The act's file text and a rule set aside for an unknown tool | `crates/config/src/rule/acts.rs`, `crates/config/src/rule/applying.rs`, `crates/fleet/src/piece_places.rs` |
| `mark_check_finding` | `crates/ipc/operations/mark_check_finding.toml` |
| The PR checks card in the thread | `crates/bridge-native/src/job_view/pr_checks.rs` |
| The switches in Settings and the Workflow editor's act | `crates/bridge-native/src/settings/review_rule.rs`, `crates/bridge-native/src/lanes_editor/rule.rs`, `crates/bridge-native/src/lanes_editor/sentence.rs` |
| Definitions | `crates/config/src/review_tools.rs`, `crates/config/review-tools/*.md`, `crates/fleet/src/review_tools.rs` |
| The bay | `Vcs::lease_review_bay` and `release_review_bay`, in `crates/adapters/src/leasing/jobs.rs (deleted)` |
| Kept results | `crates/store/src/review_runs.rs` |
| Search and Walk wire types | `crates/ipc/src/review_walks.rs`, `classic-final:packages/protocol/src/review-walks.ts` |
| Search routes | `crates/ipc/operations/start_review_search.toml`, `get_review_searches.toml`, `forget_review_search.toml` |
| Search in Fleet | `crates/fleet/src/review_searches.rs` |
| Walk routes | `crates/ipc/operations/find_walk_place.toml`, `list_walk_places.toml`, `save_walk_place.toml`, `forget_walk_place.toml`, `open_review_walk.toml`, `close_review_walk.toml`, `review_walk.changed.toml` |
| Walk in Fleet | `crates/fleet/src/walk_places.rs` (finding and keeping places), `review_walk_runs.rs` (the tool), `review_walks.rs` (the bay and the sweep), `servers/launched.rs` (starting the server) |
| Kept places and held bays | `crates/store/src/walk_places.rs` |
| Keys | `review_*` rows of `crates/core-model/domain/actions.toml`, scope `review` |
