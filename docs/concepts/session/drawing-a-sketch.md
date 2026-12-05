# Drawing a sketch

**Part of:** [Job](../session.md).

**A session draws the person a diagram with `show_sketch`** (`title`, `scene`, optional `against` and `asks`), a tool on the agent's door, in place of ASCII art.
The scene is the format of `docs/concepts/sketch-pane.md`: `nodes`, `edges` and optional `strokes`.
Fleet places a hosted session by its connection, as for `show_window`; a terminal session names its own id.

**A scene that `parseScene` would draw as an empty frame is refused first.** `ipc` (`sketch.rs`) checks it against the same rules and answers 422 with up to twelve problems, each naming the part (`nodes[1] `b``), what it holds and what is allowed. It is stricter in one way: a field the format has no name for is refused, where `parseScene` drops it. A scene with no nodes is refused. The kinds, wire parts and icons are listed in the tool's description, and `crates/ipc/src/tests/sketch.rs` fails when they differ from `scene.ts`.

**A `screen` node is the grey wireframe of an app's screen, for a repository with no styles.** Its `screen` field is a layout tree of rows, columns and grids that size themselves, holding generic parts (window, nav, panel, tabs, list, table, button, field, text, chat, modal and the rest), so the agent says what is on the screen and never where.
`crates/ipc/src/sketch/screen.rs` checks the tree against `readScreen` in `classic-final:packages/components/src/compositions/SketchScene/screen.ts` and refuses each fault by its path, such as `nodes[2] `team` screen.children[1].rows[0].icon`, with what it holds and what is allowed.
A tree nests at most 12 levels.
The test reads the element types, their fields, the enums and the glyph list out of `screen.ts`.
The tool's description teaches the types, and a refused glyph is answered with the whole list.

**A screen or component of a repository with styles is a `mock` node.** `w` and `html` are required, and `title`, `css` and `styles` are optional.
It sits on the canvas like any node, so one sketch can hold mocks, arrows and tables.
The agent writes `html` with the app's real class names, read from the component's own markup and stylesheet, and Fleet draws it with the repository's stylesheets.
A flow, sequence or architecture stays boxes and arrows, and something the person must press and move through is a walk, because a mock clicks nothing.
A visual change still gets its walk after the sketch is approved.

**Fleet finds the stylesheets, and `get_style_sources` only helps.** With `styles` left out Fleet walks from the Job's work to the closest ones, and `get_style_sources` (an optional `path`) lists them with token names and values, never file text.
Where it lists several packages the agent names one by a `path` inside it.
Where the walk finds no usable sheet, as from a Job whose work is all Rust, the mock takes the checkout's usable sheets that set the most colours and sizes, so its tokens still read.
A sheet past the size cap once its imports are inlined is listed as not usable, so a mock of several components names each component's sheet in `styles`.
`css` holds the rules the stylesheets lack.
Where a file is not usable (SCSS, Less, a theme module), or Tailwind has no build output, the agent writes them from the tokens listed, because no build runs for a sketch.
Fleet keeps the set it drew with and writes its hash in `kept`, and a document's `armada-sketch` may hold mocks that are kept the same way.

**The design catalogue: what a mock is drawn with, in one call.** `get_design_catalogue` answers, for the Job's checkout or a served repository it names, one `area` at a time:

| Area | Holds |
|---|---|
| `contents` (the default) | The names in every other area, and no values |
| `tokens` | Groups by role (colour, space, type, radius, shadow, motion, other) and name family, each token's value resolved in the default theme, the `var()` it was written as, and another theme's value where it differs |
| `components` | Each file named for a component: its stylesheet beside it, the classes that sheet defines, and HTML read from the file's own tags that carry them |
| `icons` | The glyphs a mock may name in `<i data-icon>`, `MOCK_GLYPHS`, which a test holds to `mock-icons.ts` |
| `patterns` | The house patterns the repository keeps in `.armada/catalogue/patterns.html`, one `<template data-pattern>` each |

`.armada/catalogue/` holds one more file, `components.toml`, the project's [design library](../design-library.md) that the Design place draws; the catalogue does not answer it, and `get_design_library` does.

`match` narrows an area to names and paths holding its words, and an answer stays under 24 KB, saying in `cut` what it left out.
A token is a custom property set on the document or on a theme, never one set inside a component's rule.
A component's sample is the elements as written, since nothing runs: a class chosen at run time shows only where it is a literal in the file, and a pattern covers what it misses.
**Fleet reads a checkout once and keeps it** until the fingerprint of its inputs moves: `git ls-files` lists them, ignored files left out, and each one's size and modified time is digested on every call.
The `show_sketch` description and the writing-a-document skill tell an agent to call it before the first mock.

**A mock is refused with what to change** when it sends `kept`, when it has no usable stylesheet and no `css` (the answer says to draw a `screen`), when the repository holds several packages and nothing shows which is the Job's, or when a `styles` path is outside the checkout or not usable.
A sketch holds at most 12 mocks, and `html` and `css` count toward the byte cap.
A take of a takes part that `add_part` puts is kept the same way, each take's mocks with their style set, so native draws it in the app's styles.
A drawing or a take a Fleet kept before its mocks carried `kept` is styled the first time `get_job_artifacts` reads it, and written back.
The node and its routes are in [A sketch draws HTML in the repository's styles](../../practices/protocol/a-sketch-draws-html-the-mock-node.md), and the icons a mock may name in `<i data-icon>` are in `classic-final:packages/components/src/compositions/SketchScene/mock-icons.ts`.

| Cap | Holds |
|---|---|
| Nodes, edges, strokes | 80, 120, 20 |
| A node's `state` | `done`, `running`, `checking`, `waiting` or `failed`; another word is refused with the list |
| Scene, written, with `against` | 32768 bytes |
| Title | 120 characters |

**It is kept as an artifact of form `sketch`**, `target` `sketch:<title>`, with `detail` of `by` `agent`, `title` and `scene`, the scene as JSON text, and `against` where the call named one.
A second call with the same title takes the first's place on the ledger.
Another title is another artifact and another item: **one ask is one item**, and nothing joins another artifact on its own (the owner, 19 Nov 2026; [Artifact](../artifact.md), *Parts*).
It stays on the ledger after the session ends and survives a restart.
The call is a tool row on the thread whose text is `<tool> <arguments as JSON>`, the arguments unwrapped from the door's `body` and carried whole (`title`, `scene`, `against`; not `session_id`), which Bridge draws the sketch's card from.
No window opens.
Through the door the answer is a receipt of `session_id` and `sketch`.

**Every sketch shown is put to the person on its card unless the call passed `asks: false`**, with `detail.asked` `"true"` and `detail.drawn`, an id new on every draw.
**A sketch that asks carries `question`**, what it asks him in plain words, kept as `detail.question` and titling its item.
It is one line of at most 200 characters, with no backticks, ending in `?`, such as `Does this flow read right?`.
One missing, or not worded as a question, is refused with 422 `fleet.sketch_refused` naming why; a sketch with `asks: false` needs none, and one a pending plan names asks with the plan.
He approves it, or sends it back with a note, and `answer_sketch` tells the job as his message, as a draft's answer does: `Approved sketch: <title>`, or `Sent back sketch: <title>` with the note and to draw it again under the same title.
A note that only names one of the sketch's takes, such as `B` or `Take 2`, is a pick: it settles the sketch as approved and tells the job which take to go on from.
A take is named by the lead of a mock's, a screen's or a label's title (`Take B: …`, `B · …`, `A (my pick): …`) or by a mock's or screen's id, in a sketch of two or more mocks or screens.
Those cards pre-date the rule below, and a Fleet that holds one still answers it.

**Takes drawn as one sketch are refused**, so Approve never stands in for a pick (the owner, 14 Nov 2026).
A scene of two or more mocks or screens is refused with 422 `fleet.sketch_takes` where two of them lead with different take letters, by their own title or by a label's just above them, or where one says `(my pick)`.
A take letter is `A` to `F`, past an introducing `Take` or `Option`, followed by a space, `:`, `·`, `.` or `)`.
The refusal names the titles and says to put them with `add_part`, `kind` `takes`, each take a scene and the Job's pick first, for him to answer with Send pick.
A plan's sketch in `record_plan` is held to the same rule, and boxes titled like a take are drawn.
Fleet raises it in his Needs you as `sketch:<title>` until he answers it ([Waiting on the person](waiting-on-the-person.md)); the job never lists it in `waiting_for`.
The sketch keeps how it ended in `detail.settled`, `detail.settled_at` and `detail.words`, and drawing the title again asks again.
Only the drawing he read is answered: one drawn again since is refused.
Every part he has not answered waits on him with its own Approve and Ask for changes, and answering one leaves the rest waiting.
Drawing a title again replaces that drawing only.
A drawing that asks is refused on a title whose other part still asks, and any drawing on a title that holds takes: **takes stand alone**, with the background as a line of text in their `question` or `for` line.
Fleet lists the artifact as one item in his Needs you, titled with its question, and Bridge pins it while it still asks.
The pin is read again after each answer, so an answered artifact never stays pinned.
A plan's sketch is not asked, because it is approved with the plan.

**A sketch that only explains is shown with `asks: false`** (a cause, a map, a result; default `true`), so a Job's picture need not put a question to him.
Fleet writes no `detail.asked`, so it raises no item in his Needs you, its card has no Approve or Ask for changes in either Bridge, and `answer_sketch` on it is refused, 409 `fleet.sketch_not_open`.
It is still an artifact of the Job, in state `reading`, and opens like any sketch.
It raises no item, and a redraw of its title carries no `asked`, whether the earlier drawing asked or not; a redraw that leaves `asks` out asks again.
His note on it, by a right-click or a Shift+drag, is an ordinary message of his and changes nothing on the sketch, as the words of an `add_part` part with `asks: false` ask nothing.

**Each drawing of a title is kept as a revision**, as a [document](../document.md)'s pages are, so a redraw loses nothing.
Fleet writes the scene's text to `rN.json` under `<attachments>/sketches/<job>/<title>-<hash>/`, the title cleaned to one name and the hash its SHA-256 cut to 12 hex digits, so two titles that clean up alike never share a folder.
A drawing whose scene the newest revision holds keeps nothing new.
`detail.revisions` names the kept files oldest first, as JSON text, and `scene` is the newest.
A plan's sketch keeps no revisions, and a file that cannot be written draws the sketch without them.

**Bridge opens the sketch on its newest revision**, on the pin, the newest card and the side panel, with the documents' revision menu even when there is one.
A revision picked from it is drawn against the one before it, and r1 is drawn plain.
An earlier revision is read only: an answer is always to the newest.

**The person notes a part of it back to the job** by a right-click or a Shift+drag, and the note arrives as a message: [Noting what you read](noting-what-you-read.md).

**`step` orders what plays.** It is a finite number on a node or an edge, with one numbering for both: everything with the same step plays together, in ascending order, the dot travels an edge from `from` to `to`, and an edge with no step never pulses.
A sequence diagram is groups as lifelines, label nodes as points and stepped edges between them; a workflow steps its nodes and its arrows.

**`against` names an earlier sketch of the session by title**, which the owner reads this one as a change to.
Fleet resolves it at the call and keeps that scene whole in `detail.against`, a JSON object `{"title", "scene"}` written as text (`detail` holds strings only), `scene` being the earlier scene's text as it was kept.
A later replacement of the earlier sketch does not move the diff, and a sketch may be drawn against the title it replaces.
Where the title is new, `against` naming an earlier sketch retitles it: the new drawing is that sketch's next revision under the new title, and he reads one artifact and one item.
A title the session holds no sketch of is refused with the titles it does hold, and a blank one is refused.
The earlier scene counts in the byte cap with the new one.

**The scene rides on the record**, which is published whole on every change, so each sketch is carried by every event after it. That is why the byte cap is 32 KiB and not more.
