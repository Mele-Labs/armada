# Recorded quiz summaries

Source extracts from the [owner records](owner-records.json). Each entry uses the latest available summary for that topic, in its original wording. The project, Voyage and Fleet rulings evolved across Jobs. The [product plan](../../PRODUCT-PLAN.md) reconciles the later decisions and labels proposed milestones.

## Better way of working

Job `b0ea8dd2` · 8 archived rounds.

Eight rounds settled the direction, written up in the design page A better way of working in Armada. Jobs write documents as block JSON, drawn natively from one component library, and plugins return the same blocks. Armada changes go through one local train: Check, board (with a hot-patched dev window), build, with tests in their own lane. Order: see the look first, then the Check bay, then blocks.

## Living documents

Job `b0ea8dd2` · 4 archived rounds.

Motion: Bridge defaults plus a motion token (none, subtle, lively). Comments anchor to words or blocks; Request change becomes an edit the Job proposes. Changes: summary on top, marks in place. Live data per block (feed, on open, snapshot), defaulting by kind. Discussions on the document, echoed to the Job thread. Voting: pick, rank, keep or drop; a sent vote stays as a record. Data tables sort, filter, search, page to about 10,000 rows, export CSV. Buttons: Armada acts, plugin acts, app links, confirm in place for anything that lands, merges or deletes. Contents and ⌘F on every document, search across documents. Diagrams: a step slider; pressing a part opens a popover and lights its path; you can edit a diagram directly and mark it up. House templates, projects may add their own. Sharing outside Armada is an exported file you send.

## Who fixes what Jobs find

Job `b0ea8dd2` · 3 archived rounds.

A fault a Job finds is a beads issue. Fleet matches it exactly first (same failing test, error line, or file and symbol), then the Job searches beads, and a Job that finds it filed attaches to it. One standing cleanup Job per project fixes them, turned on by a switch in project settings: on for Armada. It fixes a fault that blocks a Job first, then the oldest. A blocked Job waits: Fleet links it to the fault, moves that fault to the front, and tells it when the fix lands. A Job asks you only when the fix changes what you see or decide. The cleanup Job lands on green unless a screen changes, following the project's landing settings. Ticked retro items become cleanup issues. With cleanup off, the press starts one Job with all of them and asks whether to turn cleanup on; any Job that must ask you about a fault offers the same. A new Job builds it once the Train lands.

## A place for my ideas and notes

Job `b0ea8dd2` · 4 archived rounds.

One place per project for your own ideas and notes, kept apart from the faults agents file in beads. Ideas are a database with table and board-by-stage views, and each idea is its own living block page; notes are block pages, Notion-like. A sub project is a page in the project holding ideas, notes, links, live file blocks that open in a pane, docs and artifacts, with an optional lead Job started from it. The Job you say an idea to adds it and you can remove it. Fleet moves a stage on facts, a Job's move is proposed until confirmed, you move any idea anytime, and every move says who and can be undone. It lives in the Project place beside its Dashboard; the project's tasks become ideas; on the phone you read ideas and add new ones by voice or typing; everything in a project is shared with its members. Built now on today's projects by a new Job; the first mate reads it later; Organization and the Project name are settled later, together.

## Where test cases fit

Job `b0ea8dd2` · 6 archived rounds.

Test cases and UAT rounds, settled over six rounds. Cases: an acceptance case lives on its feature or its sub project, and an idea links to the cases it needs. Component checks are a second kind, run by Jobs and never in a round. The building Job drafts cases at the start and proposes new versions when it changes a feature; he confirms each, and a version still waiting is asked before a round starts. Ideas: an idea is Done when its linked cases pass in a round he signs off, then folds into the feature or features it built, its cases moving there and the idea kept as history. The ideas board shows one chip per card (Passing, Failing, Not tested) with Sign off on the card. Sub projects: a goal across features and a release by a date; the suite is its goal cases plus the acceptance cases of each feature its Jobs touched; the date shows on the page and Fleet raises it when the round is not signed off near it. Rounds: he or a Job starts one, from a Tests tab in the Project place or a UAT round entry beside API Client in the composer's tool menu, and Fleet proposes one when work lands. A Job checks cases linked to Playwright tests or commands itself, with Playwright's video as evidence instead of screenshots, and the rest come to him as a checklist. Failures: a project setting picks fix in place, tracker or a note in the round, but every failure asks him before anything is filed; a fix in place is made by the round's Job, which runs the case again in the same round; a failure after Done is a bug on the feature, linked to the case. Nothing on the phone yet.

## Block documents everywhere

Job `b0ea8dd2` · 7 archived rounds.

Each project picks its places and how its Jobs run, from a starting kind (ship fast with walks, team work, prototypes) changed in place, kept in Armada on his Macs. Plugin blocks go on any page. Work kind: sub-projects he names with their folders, labels and people; stakeholders named on each sub-project's page, Jobs add notes on what each asked for. One project per window; no All projects.

## Project window direction

Job `b0ea8dd2` · 5 archived rounds.

Round 1: pages in a tree plus one customizable Home; ideas and notes are separate pages. Round 2: ⌘K, back and forward, links in pages; Jobs open in a panel or as a page, set per place; notes on the thing, a Notes page and a key from anywhere; an idea's page starts its tagged Jobs. Takes: tree folding to a rail, Find and Back/forward in the bar, Home edited in place with a widget gallery and the status bar. Round 3: ⌘K finds everything; same tab, ⌘-click for a new one; Home replaces Cockpit; Design and Features are built-in pages in the tree.

## How Jobs work

Job `b0ea8dd2` · 49 archived rounds.

Settled over 49 rounds. A project's work runs as Voyages: the First mate orders them, the Navigator writes each plan, watches build items in slots and hand over when their context is full, and the Bosun reviews each item on the other harness. You see built items in sittings (three items or one waiting an hour, a push on Mac and phone), and each sitting lands one pull request per repository. The Quartermaster sets up a project and watches for drift. Every rule is a setting with these answers as defaults, and the words toggle between ship words and plain ones. It is switched on per project, Armada first, proven on the file viewer as the first Voyage, then Jobs are retired. The design is written as a top page and four pages (Voyages, Sittings, Crew, Setup) for your Approve; building waits for all four.

## Voyages: UAT and what carries over

Job `b0ea8dd2` · 5 archived rounds.

UAT runs before a Voyage's items merge, on the project's test environment. The project's own pipeline deploys there, and after your OK in a sitting the crew may push the deploy branch. Where approved items land is set per project: the Quartermaster reads it and you confirm it. The Surveyor (Tester) drafts cases from the plan and the cases already kept, runs them first, and hands you steps for any it can't run. Failures come to your sitting, where you send it back, file a bug or waive it. Results show on the Voyage page, in sittings and on each test case. Only you sign off, and production is refused. On carry-over: Keep marks features on the What carries over page by what you see. During the move, a plan that changes a kept feature asks you first, and one that removes an unkept feature shows in your sitting. The Surveyor gets a portrait from a Gemini prompt in the same style as the other six.

## What the new Mac app carries over

Job `b0ea8dd2` · 3 archived rounds.

The new app is Armada and today's becomes Armada Classic. Nothing is shared with the old app. A script copies each part when a place needs it, bringing only the pieces that part uses. Themes go first, then the composer, then the rebuild time is measured and the work stops for your go. After that comes a Voyage and its thread on fixtures, which you walk, and then Fleet learns Voyages, sittings and posts. Refresh preview builds only the app that changed.

## What the new app brings over

Job `b0ea8dd2` · 5 archived rounds.

Every value and every word is a setting. Words live in a words file keyed by id, like i18n, renamed from Settings. Now: themes, the Settings panel with its plain sections, Mods, Models, Harness and Effort. Composer: dictation, @ mentions, the model and effort menu, the queue with Send now; harness picker once Settings lands; no quick replies. Later: Workflows and First mate decided after Voyages; Macs and Account with Pocket; Judges and review rules with the PR cards; Ways of working with a post's sheet. Classic stays in the preview until you approve the new app does your day.

## What else is customisable

Job `b0ea8dd2` · 26 archived rounds.

Everything in the new app can be configured without changing code: tokens, layouts, words, behaviours and mods, laid out by place in Settings with search and Customise this. Rounds 23 to 26 began going through Classic's Settings pages one by one; he stopped that on 6 Dec. The rule is about configuring the app without code changes, not about bringing Classic's pages over.

## Crew artists: drawings and animation from other models

Job `b0ea8dd2` · 3 archived rounds.

Gemini joins as a third agent CLI, signed in with your Google account. A new artist post runs on it, and any post can switch to it on its sheet. Drawings are SVG in named layers, moved by a small motion file the app plays. A crew avatar plays a small loop while it works and is still otherwise. The Voyage pane's ship shows its place on the route, from the plan's steps done. An empty state draws the crew member who owns that place doing something idle. The end and morning cards get drawings too. A post proposes takes and you pick. No new sounds: you keep importing your own. It is the next spike, after you try customising.

## Keys and macros in the new app

Job `b0ea8dd2` · 2 archived rounds.

In a text box, plain keys type; only keys marked for boxes and ⌘ keys act. The same act has the same key everywhere. To see keys: hold ⌘ for badges, the key in every tooltip, and a key sheet per place. Right-click a part to set its key; a clash is shown with an offer to swap. When a place and the app both use a key, the place you're in wins. Macros are recorded, then edited as a list, and act on what you selected. Classic's rebinds stay behind. Built in plan v16, in the customising group, before the composer.

## Sharing the new app plan

Job `b0ea8dd2` · 9 archived rounds.

Artifacts: everything a Job makes belongs to the project, with a link of the project plus a stable id. That covers pages, sketches, drafts, quizzes, plans, screenshots and graph snapshots. Fleet infers tags and a Job can add more. A search act and Cmd-K find them. Pages organise them in a tree, and an Inbox lists the rest grouped by Job, by feature, by kind, or newest first. Revisions are thinned after 30 days, unreferenced ones are archived after a set number of days, and edits merge by block. Backups run nightly to a folder you pick, and old artifacts are brought in. Preview: each app has its own row, cares only about itself and Fleet, and is filled by the files a branch touches. A Fleet change goes in every app's row unless Fleet is the only change. The new app hot reloads and keeps everything. Anything else raises a toast that stays until pressed, plus an entry on the Update page. Update is a nav place with a dot, also under the app menu's Armada item. It shows each app's version and restart, what's in its preview, and what changed. Nav: a sidebar with places on top and the page tree below, folding to an icon rail. The places are Home, Voyages, Inbox and Design, and they can be customised. Rules, Vitals, Update and Settings are icons at the bottom and also in the app menu and Cmd-K. A project switcher sits at the top. Order: Codex builds the per-app preview with hot reload, then shared artifacts are built in Fleet, then the new app's screens. Codex builds a clickable HTML hi-fi prototype of the whole app first, to settle the look before gpui.

## Stitch handoff

Job `b0ea8dd2` · 1 archived rounds.

Recorded answer: [{"question":"caps","other":"Please delete all previous design rulings for this new app. This is our new direction"},{"question":"stripe","skipped":true},{"question":"icon","chosen":["Flagship Formation"]},{"question":"edit","chosen":["Always live, as Stitch"]}]

## Debug, App cleanup and reports

Job `7f6add35` · 3 archived rounds.

Debug stays in the rail on Mac and Pocket. App cleanup shows submitted reports. The Report key opens a preview with notes and sends to the Armada project. Armada diagnostics are included by default and other project context is opt-in. One Carpenter handles the queue in order and asks before each fix unless the project grants permission.

## Convert the Mac prototype

Job `7f6add35` · 1 archived rounds.

Convert the existing Mac prototype screen by screen by mapping its HTML to reusable native gpui components. Start with Home. Compare both renderers at the same window size and fixture state, then verify keyboard focus and actions in the running Mac app.

## New Mac app handoff

Job `7f6add35` · 4 archived rounds.

Home helps you get oriented across projects, Voyages and crew. The first demo follows one Home item into its Voyage or Sitting on fixture data. Maritime Command and the exact approved Stitch revision govern the Mac app. Ask when they leave a visible choice open. Each finished screen records the approved reference, decisions, verified behavior and simulated outcomes.

## Armada Mac foundations

Job `7f6add35` · 6 archived rounds.

Home proves in-place customization first. A shared named layout contains only the arrangement. The first plugin proves a crew tool and its related block together. Install Armada Preview beside Classic. Offer tested builds an agent marks ready, and apply them only when you press Update. If the build needs Fleet, the same button applies both and says so. Keep Revert for the last working compatible build.

## Voyage planning, work delivery and Skiffs

Job `474870c4` · 11 archived rounds.

Nick and the First mate agree what each step needs, then the First mate proposes the full plan. Checks give them evidence and a way forward. Approval starts the exact revision once. Plan changes hold affected work and leave independent work running. Crew continue from checkpoints across harnesses. Sittings show evidence by outcome and release independent signed-off work under project rules. A Skiff is a lightweight session that can link to a Voyage and adds material only when Nick asks.

## Fleet for Classic and Armada Mac

Job `474870c4` · 5 archived rounds.

Armada and Armada Classic run independent Fleet daemons with separate API contracts, command binaries, workflow state, agents and slots. They share Rust code for harnesses, tools and worktrees, and a service for machine capacity. Histories stay separate with links when needed. Prove kickoff recovery starts one assignment while Classic continues, then prove Armada works with Classic stopped. During a capacity outage, active work continues and background starts queue. For a direct start, Nick can wait or start if a local safety check passes. Prefer direct requests and ask Nick which goes first when two of his starts compete. Explain holds in the Voyage or Skiff and in machine status. Resume eligible queued work automatically. Cleanup immediately reclaims what is safe, reports what it freed, and offers ways to resolve what it kept.

## New Armada roadmap

Job `7f6add35` · 3 archived rounds.

Finish onboarding and Home first, then prove first launch through a reviewed Sitting. Make a running Voyage plan revision interactive next. Start Fleet implementation only after Nick has tried the connected fixtures and approved it. One Add repository entry offers Existing, Clone, and Create. Folder scope is edited after adding. Idle removal confirms first and offers Undo. If linked Voyage or Skiff work uses the repository, explicitly offer to stop that work and remove the repository.

## Lookout early risk review

Job `7f6add35` · 5 archived rounds.

Default Lookout rules cover API, database, contract, and UX changes. Projects override rules individually. Check at planning, immediately on a file match, at work checkpoints, before opening a PR, and when a PR opens. Keep one finding per risk and add evidence. Show what changed, why it matters, and the First mate’s recommendation in the Voyage. A decision appears there, through an Inbox alert, and in the next Sitting while open. A draft can open with an unresolved finding linked in Armada. A confirmed finding waits for Nick to proceed before the PR is ready. Reviewers can recommend. Keep approval unless Lookout finds a new risk. On change of course, hold affected work while First mate proposes a plan revision.
