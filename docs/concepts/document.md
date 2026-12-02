# Document

**What it is:** The HTML page a Job designs to hand a person what it found, read in a floating sheet over the Job, noted in place and revised by the Job's reply.

---

**Kind:** Concept.

**Part of:** [Job](session.md).

The reader is `DocumentLayer` in `classic-final:apps/desktop/src/renderer/src/session-view/DocumentLayer.tsx`; the walk is `job-document`.
A design, an investigation, a report or a set of findings is a document. The Job writes it with its own tools, using `plugins/armada/skills/writing-a-document/SKILL.md`.

## Status

| Part | State |
|---|---|
| The reading sheet, notes, Changes, Share's menu | Built in the mock; walk `job-document` approved 25 Oct 2026 |
| Fleet keeping revisions, the `document` artifact, the sketch notice | Built |
| The Delivery row, the Artifacts rows and thread headings reading the real artifact | Built |
| Save as web page and Save as PDF | Built |
| Share in the native reader, with Export to a document tool the Job has connected | Built in native; walk `native-reader-page` |
| Each revision asking his approval, `answer_document`, the `document` item and the `document_approved` end | Built; native's reader and thread card draw Approve and Send back, and the reader answers through `answer_items` |
| A page for reading unless it asks, by its mark or a `document_approved` gate | Built; neither Classic nor native draws an Approve on a reading page |
| A page script's uncaught error told to its Job | Built in Fleet and native; Classic and the phone run no page scripts |

## What a document is

**Rule.** A document is a free HTML page the Job designs, and not markdown.
Why: the page takes the shape its content needs. The cost is that a note anchors by quoted words and a revision compares as text, not as typed blocks.

**Rule.** A document stays with the Job and can be shared out wherever the person wants.

**Rule.** Notes are the feedback on a document's words, and his Approve or Send back answers a revision whole, on a page that asks.
His Edit is feedback too: he changes the words in place, and the Job is sent each change ([Artifact](artifact.md#his-edit)).
This rule said notes were the only feedback until the owner approved asking for an approval on 30 Oct 2026, as a sketch asks: [Asking for his approval](#asking-for-his-approval).

## Where it is written

**Rule.** A Job writes its page to `.armada/documents/<name>.html` in its worktree.
Why: `.armada/*` is gitignored, so the page is never in the diff.

**Rule.** Fleet hears every Write or Edit to such a file, reads the folder again where each turn ends, and keeps a copy of each different write as the next revision, in its own store.
A rewrite to the same path is the next revision, and an identical write is none.
The copies are `r1.html`, `r2.html` and on, under the machine's `attachments/documents/<job id>/<page>/`, outside every worktree, so a released slot keeps them.
A revision is kept once the tool has answered, so a failed write keeps nothing.

**Rule.** The page lives in Fleet, not in the worktree.
Fleet keeps the newest revision at `attachments/documents/<job id>/.armada/documents/<name>.html`, and that path is the page's id: one page a Job and file name, whichever slot the Job writes it from.
The same name written from another slot is the page's next revision, and the row names the file it was last written at as `written_at`.
A slot given back, reset or reused takes nothing from the page: the file in the worktree is never read to decide whether the page waits.
Only the Job withdrawing or archiving the page takes it back, and a page outlasts its Job.
A page an earlier build kept at its slot path moves to Fleet's copy on its next revision, with his answers, reads, dismissals, presses and votes.
Why: on 20 Nov 2026 a page that waited on his Approve went from his Needs you three times in one Job, once each time its slot was given back and reset, and the page it wrote next in another slot showed below the old one.
The owner, that day: "artifacts should live somewhere else. Keeping them in the slot is too fragile."

**Rule.** A page may also be written by Fleet from a draft the person turned into a Document (`docs/concepts/session/proposing-a-draft.md`).
It is a page like any other from then on, and the Job is told to revise it there.

**Rule.** Fleet puts one artifact of form `document` on the Job. Its title is the page's `<title>`, or its first `<h1>` where there is none, and it names the paths of the revisions.
A page is read with the Job's sketches and drafts as one record: [Artifact](artifact.md).

**Rule.** Bridge reads each artifact of form `document` as a page: `revisions` is a JSON list of absolute paths, oldest first, and a list that is not one reads as none.
Main reads a file for the reader only where it is a path in a `document` row's `revisions`, and Fleet reads one for the phone by the same rule (`get_shown_file`).
A Job with more than one page opens the one pressed, and a sent note's heading opens the page whose title it names.

**Rule.** Fleet reads each `<armada-sketch>` scene with the validator `show_sketch` uses, and tells the Job in a Fleet notice of one that will not draw. The write is not refused.
The notice is `document_sketch`, once per revision: `In the page <path>, sketch <n> of <total> ("<title>") will not draw: <problems>.`
The same notice names each `<armada-action>` that will not run, as [Artifact](artifact.md), *Page actions*, says.
It names each `<armada-vote>` that will not count too, as *Page votes* there says.

**Rule.** An uncaught error or a rejected promise of the page's own script, as he reads it in the native reader, is told to the Job in the same notice kind.
The line is `In the page <path>, revision <n>, a script of the page threw as it was read: <message> (line <l>, column <c>). Fix the script and write the page again.`
Bridge posts it through the kit's channel with `report_page_error`, and Fleet tells the Job once for each error of a revision, three a revision at most, keeping the count in memory.
He is shown nothing of it: the Job revises the page.
The native reader loads each page at a fresh private address, so WebKit gives its own scripts' errors their text and line.
A page remembers nothing: its storage lasts that one load, in memory, and the next load starts empty.
A page script can post such a report itself, and it reaches only its own Job, under the same cap.
Why: a bad sketch already reached the Job, and a page script's error reached nobody (the owner approved closing it as step 1 of the documents and artifacts page, 1 Dec 2026).

## Asking for his approval

**Rule.** A page is for reading unless it asks.
It asks where its head carries `<meta name="armada-review" content="approve">`, or where the Job waits on a `document_approved` gate: its plan holds one open, or the workflow step it is on ends on one.
Each revision Fleet keeps writes `asked` `"true"` or `"false"` in its artifact's `detail` by that test, with `revision`, the newest revision's number, and `kept_at`, when it was kept.
It is read off the page Fleet kept, never off the Job's tool call.
A page kept before asking began has no `asked` and asks nothing.
Why: on 12 Nov 2026 the owner could not tell whether his approval was needed on a status page the orchestrator revised all day, and it was not.

**Rule.** A page that asks does not bury its ask.
A page asks by its Approve mark, by a gate waiting on it, or by holding an `<armada-vote>` or `<armada-action>`.
Fleet measures it as it keeps the revision (`crates/fleet/src/session_host/page_measure.rs`): the words of body text before the first block that holds the ask, an `<armada-vote>`, an `<armada-action>` or the first `<h2>`, or before the end of the page where it has none, headings, the head, scripts, styles and comments left out.
More than 120 words, or none at all, and the revision is kept as one for reading: `asked` reads `"false"`, nothing waits on him, and the Job is told in the `document_sketch` notice what to move: `In the page <path>, <n> words come before the first <h2>, and he reads 120 at most before what he decides.` and to open with one sentence on what he decides, then the ask, with detail folded below.
It is not his answer and it leaves nothing for him to Send back.
The next revision that opens short asks.
His own Edit is never measured.
The owner, 14 Nov 2026, of Jobs' pages: "holy shit talk about text overload. MY EYES... I have no idea what to look at here."

**Rule.** A reading page's revision reaches the thread as its card with Open and notes, and no Approve.
It holds no plan, and an answer to it is refused: the page is for reading.
His notes on it still reach the Job as numbered notes.

**Rule.** A reading page raises no item in his Needs you: it only informs him, so it is in the thread and his Artifacts (the owner, 19 Nov 2026; [Waiting on the person](session/waiting-on-the-person.md)).
It replaces his ruling of 15 Nov 2026, "Waits as Read", under which the page waited as `Read: <title>` until he opened its newest revision.

**Rule.** Whether a page asks is decided when the revision is kept.
A page written before its plan names a `document_approved` gate asks from its next revision.

**Rule.** Until he answers, the page waits in his Needs you as `document:<path>`, the path of Fleet's copy, and the Job's row calls him ([Waiting on the person](session/waiting-on-the-person.md)).
Its text is the question Fleet words for it, `Approve "<title>"?`, and his answer is kept for its thread card ([Artifact](artifact.md), *Parts*).
An answer that names the page at a slot it was written in finds the same page, by its file name.

**Rule.** He approves the revision he read, or sends it back with a note, with `answer_document`; an answer to a revision kept since is refused.
The Job is told as his message: `Approved document: <title>, revision <n>` and to go on from it as written, or `Sent back document: <title>, revision <n>`, his note and to revise the page at `.armada/documents/<name>`, in whatever slot the Job is in.
`detail` then keeps `settled`, `settled_at` and his `words`.

**Rule.** His reply in the thread approves the page too, when a model call reads it as approving.
Each minute, Fleet reads up to three of his replies sent since the newest revision was kept, once each, with `models.dispute` (`page_replies`).
A Fleet notice, an answer to one of the Job's questions and a card's own message are not read.
Read as approving, the revision is settled `approved` as his card would settle it, and the Job is told nothing more: it read his reply.
A question, a change asked for first or anything else leaves the page asking.
Why: on 31 Oct 2026 the owner told a Job "Run the plan and merge it" in the thread, the Job built and merged, and its row called him for the page until he asked why.
A local model head was trained for this read and is not in force: too few of his approvals were typed to learn from ([the spike](../spikes/reply-approves-reader.md)).

**Rule.** Approving a revision approves the plan the Job recorded behind it, and the plan is not asked while a page waits ([The plan](session/the-plan.md)).
Why: a design plan's page is its plan's evidence, and asking for both put two approvals to him at once.
A page sent back leaves the plan held.

**Rule.** A page's title in a Job's sentence is a link that opens the page, ahead of a Job of the same name; a path in a sentence stays words.
Why: a design plan's page takes its Job's name, and the name opened the Job it was already in.

**Rule.** A new revision writes the detail afresh, so it drops `settled` and asks again where the page asks, and lifts a dismissal; the same bytes written again ask nothing.

**Rule.** A step can end on it: `document_approved` in a workflow's `ends_on` holds once he approves the newest revision of any page the Job holds, a page handed to it included.
While the Job is on such a step, every page it writes asks, marked or not.

## A Job that takes another's place

**Rule.** A page is put to the person only by the Job that changed it.
Why: on 1 Nov 2026 a page he approved at r13 came back as r1 on the Job that took over its slot, with Approve and Send back, though that Job had only read it.

**Rule.** A new Job that takes another's place holds each of the old Job's pages from the hand: its row, a copy of each revision and of the page in the new Job's own folder, so its id is the new Job's copy, `revision`, and his answer or dismissal.
The next real edit is the next revision and asks again, and the same bytes ask nothing.
A page he had not answered waits on the new Job.
The old Job keeps its own, so a hand undone has lost nothing.

**Rule.** The turn's end passes over a page this Job holds none of that name for where the file holds the bytes of the newest revision another Job wrote at that file.
A lease cleans the page out of a slot, but a slot handed to another Job is not cleaned, and Jobs can share a checkout.
Once the bytes differ the page is this Job's, and its first revision asks.
A Write or Edit is always kept, since the tool call says the Job wrote it.

## The page

| Part | Read from |
|---|---|
| Title | `<title>`, else the first `<h1>` |
| Conclusion | The first non-empty `<p>` after the `<h1>`; Delivery shows it with the title |
| Contents | Each `<h2>`, in order; an `<h2>` with no `id` gets one |
| Notable rows | Each `<tr>` in a `<tbody>` |

**Rule.** A page may link `armada-kit.css` and add its own `<style>`; its own rules win over the kit's.
The kit is Armada's type and colour tokens as plain styling for headings, paragraphs, tables, code, quotes and figures, in `classic-final:packages/screens/src/document-kit.ts`.

**Rule.** `<armada-sketch title="…">` is a kit element, and Bridge draws it as a live sketch.
Its scene is JSON in a `<script type="application/json">` child, in the format `sketch-pane.md` owns.

**Rule.** `<armada-graph title="…">` is a kit element, and Bridge draws it as a chart, the thread's graph compiler written as SVG.
Its spec is the Vega-Lite subset `ipc::graph::read_spec` reads, in a `<script type="application/json">` child with its rows in `data.values`.
`<armada-graph graph="<id>">` draws the Job's live graph of that id from the rows Bridge holds, and is drawn again when they change.
A spec that does not read draws a muted line saying why in place of the graph.
The phone does not draw `<armada-graph>` yet.

**Rule.** A scene that does not validate draws an empty frame, as in a `show_sketch` call.

**Rule.** A scene may hold `mock` nodes, HTML drawn with the repository's stylesheets (`drawing-a-sketch.md`).
Fleet keeps the style set of each when it keeps the page and records their hashes in the `detail.kept_styles` of the `document` artifact. The page is not rewritten.
A mock it cannot style is named in the `document_sketch` notice.

**Rule.** A page may link the repository's own stylesheets by their path from its root, such as `<link rel="stylesheet" href="src/app.css">`, so a prototype page looks like the app.
Fleet checks and keeps them as it keeps a mock's, under `page` in `detail.kept_styles`, and a sheet it cannot keep is named in the `document_sketch` notice.
A page served sealed draws them where the first such link stood, after the kit's rules; `a-pages-sealed-serving.md` owns how.

## Sealing

**Rule.** A page is read with `DOMParser`, which runs no script and loads nothing, and rebuilt element by element from an allow list.
Why: the page is drawn inside Bridge's own page. The code is `classic-final:packages/screens/src/document-page.ts`, which Bridge and the phone both read a page with.

| Kept | Dropped |
|---|---|
| Headings, paragraphs, lists, tables, `code`, `pre`, `figure`, `details` | `iframe`, `object`, `embed`, `form`, `input`, `button` |
| Sectioning and inline text elements, `a` | `img`, `video`, `audio`, `canvas`, `math` |
| Inline `svg` of shapes and text | In an `svg`: `script`, `foreignObject`, `use`, `image`, `a` with an address |
| `colspan`, `rowspan`, `scope`, `headers`, `datetime`, `open`, `start`, `lang`, `title`, `abbr` | `script`, with what is inside it, and every event handler |
| `class` and `id`, renamed | The `style` attribute |
| A link to `#…` or `http(s)://…` | Any other link address |

An element in neither column is dropped and its contents kept.
An element inside an `svg` that is not allowed is dropped with its contents.
The page's `<style>` and the kit's link are read for CSS and are not drawn as elements.

**Rule.** An inline `svg` is rebuilt from `svg`, `g`, `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `text`, `tspan`, `title`, `desc`, `defs` and `clipPath`, so a Job can draw a chart.
Its attributes are `viewBox`, `preserveAspectRatio`, `class`, `id`, `role`, `aria-label`, `aria-hidden`, the geometry of those shapes and the presentation attributes (`fill`, `stroke`, the font and text attributes, `opacity`, `clip-path`).
Why: a chart is shapes and text, and none of the dropped elements can draw one.
A value holding an address is dropped, except `url(#id)` to an id in the same page, which is renamed as ids are.
Gradients, filters and animation are not allowed.

**Rule.** The page's CSS is read rule by rule and put under the page's own root.
A rule holding an address (`url(`, `image-set(`, `@import`) is dropped, and so is any at-rule other than `@media`.

**Rule.** The page's classes and ids are renamed, so its CSS styles the page and Bridge's styles reach nothing in it.
`body`, `html` and `:root` in a selector are the page's root.

**Rule.** The kit is the only stylesheet this reading keeps a link to.
A page served sealed also draws the repository's stylesheets it links by path.

## The reading sheet

**Rule.** A press on Delivery's document row opens the page in the floating sheet the plan review uses, about three quarters of the window wide, with the Job dimmed behind it.
Esc closes it and gives the Job back as it was.

| Part | Holds |
|---|---|
| Head | Title, Revision, Changes, Notes, Share, Close |
| Contents card | A floating card on the left, one entry per `<h2>`; ↑ and ↓ walk it; the entry for the section in view is marked |
| Notes card | A second card directly below Contents: notes held, then notes sent |
| Page | The sealed page, with each `<armada-sketch>` drawn live, taking the rest of the width |

| Control | Key | Does |
|---|---|---|
| Revision | R | A dropdown from the first revision, newest first; R swaps the newest and the one before |
| Changes | C | Marks what moved on from the revision before; absent on the first |
| Notes | M | Hides or shows the Notes card; the choice holds across opens until the window reloads |
| Share | S | Opens Share |
| Close | Esc | Closes the sheet |

**Rule.** The revision is always a dropdown, even with one revision.

## Notes

**Rule.** A note is made on the page itself, and notes and his Edit are the only feedback.

| Point at | With | The note is on |
|---|---|---|
| Words | Select, then right-click or Shift+F10 | The quoted words |
| A part of a sketch | Right-click the part | The part, by id |
| A row of a table | Right-click, or focus the row and Shift+F10 | The row's cells |

**Rule.** Enter holds a note and ⌘Enter, or Send to Job, sends every held note as one numbered message.
`notesMessage` writes the message, and `session/noting-what-you-read.md` owns its format.

**Rule.** Sent notes stay messages in the Job's thread, and the Notes card reads them back from it. There is no separate store of notes.

**Rule.** Every note is highlighted at its place in the page: held more strongly than sent.
Hovering a note in the Notes card lights its place, and hovering a place lights its note.

**Rule.** A press on a sent note's heading in the thread opens the page at that revision and place.

## Margin threads

**Rule.** His comment on a passage opens a margin thread on it, which keeps the quote, the section it stands under and every message.
Fleet keeps the threads, by the page's file name, apart from the page's revisions. `crates/ipc/operations/comment_margin.toml` is the contract.

**Rule.** A comment is sent now as its own message, or held, and Send held sends every held comment on the page as one message.
The Job's thread keeps his words and the passages. The agent reads the page's path and the thread ids as well.

**Rule.** The agent answers in the thread with `answer_thread`, and an answer changes nothing on the page.

**Rule.** Make this change asks the agent for an edit. The agent's `suggest_edit` is drawn struck and added, with Accept and Reject, and only Accept writes the page.
Accept writes it through the path his Edit takes, as the page's next revision, and tells the Job which revision holds it.

**Rule.** Settle closes the thread and asks the agent to add its outcome to the page's Decisions section.

**Rule.** A revision that no longer holds a thread's quote marks the thread gone, and the thread keeps its quote.
A later revision that holds it again clears the mark.

**Rule.** The Job's thread draws one line for each round of margin talk, in place of the message the round sent.
A page sent back draws as a card of the page, the section, the passage and each note, never the instruction the agent read or a path.

**Rule.** The Job's plan takes margin threads as a page does, named `plan` in place of a file name.
A thread is on one line of the plan, by group and field, never by position: the headline, the You'll see line, a group's gives or look line, or a task by its title.
A version that drops the line, or whose line no longer holds the quote, marks the thread gone.

**Rule.** An edit on the plan waits on his Accept only while the plan waits on his approval.
Accept records the plan's next version with the edit, pending under the ask the plan already makes.
On an approved plan the agent records a new version with `ask_again`.

## Revisions and Changes

**Rule.** The Job answers by rewriting the same file, which becomes the next revision.

**Rule.** Changes compares two revisions as text, block by block and then word by word.
Words and blocks that came are green, and words and blocks that went are struck in red. A block edited in place is marked amber at its edge.

**Rule.** A sent note shows the change that answered it: in the note's section, the change nearest the words, the part or the row.
A press on it scrolls the page to that change.

**Rule.** Changes does not read a sketch's scene. A sketch redrawn against the revision before draws the difference as `sketch-pane.md` says.

## Sharing

| Share | Does |
|---|---|
| Save as web page | Writes one HTML file, sketches drawn into it |
| Save as PDF | Writes a PDF, sketches drawn into it |
| Add to the repo | Asks the Job, in its thread, to commit the page |
| Export to Notion, and each other document tool the Job has connected | Asks the Job, in its thread, to export the page with that tool and reply with the link |

**Rule.** Save as web page writes one HTML file: the page as it is read, its CSS inline, each `<armada-sketch>` replaced by the sketch drawn as static markup by the sketch pane's own export, and the value of every token the page's rules read written into the file.
The file holds no script and no address, and a policy in it allows nothing to load.
Why: the person who opens it has neither Armada nor a network the Job could have used.

**Rule.** Save as PDF prints that same file in a window that is never shown, with scripts off and nothing but the file loadable.
Both ask where to save in the system's save dialog, named for the page title.
Native lays the page out at A4's width and makes it one PDF page as tall as the page, where Classic prints A4 pages.

**Rule.** Add to the repo sends the Job one line naming the page as `.armada/documents/<name>`, in its own checkout, and saying it is gitignored, so the Job adds it with `git add -f`.

**Rule.** Export rows stand under a rule, one for each document tool the Job has an MCP server connected for, read from `get_session_mcp` as the menu opens.
A server's name is matched by its words against one table in `crates/bridge-native/src/job_view/reader_share.rs`: Notion, Google Drive, Confluence, Dropbox, Box, OneDrive, SharePoint, Coda and Slite.
A server that is not connected has no row.
The row sends the Job one line naming the document, its artifact, the revision read, the tool and the server, and then reads Sent to the Job.
Bridge never calls the server itself.

**Rule.** The page leaves the Job only by the person's press. Adding to the repo is a request the Job carries out, so the commit is on its branch and in its diff.
