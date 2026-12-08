---
name: writing-a-document
description: Write the result of a Job as an HTML page the person reads in Bridge, with a conclusion first, sections, tables and live sketches, and revise it from numbered notes. Load when the Job's result is something a person reads, such as a design, an investigation, findings or a report.
---

# Writing a document

**A document is the result a person reads, and you design it.** It is one HTML
page. Bridge opens it in a reading layer over the Job, shows its sections in a
contents rail, and lets the person note words, a part of a sketch or a table
row. Notes are the feedback on its words; a page that asks also takes his
Approve or Send back.

## Where it goes

| Do | Because |
|---|---|
| Write it to `.armada/documents/<name>.html` in your worktree | Fleet hears every Write or Edit to that folder and, when your turn ends, reads the folder again, so a page changed another way is kept as a revision too |
| Name it for the subject: `slot-lease-expiry.html` | The name is the document. A new name is a new document |
| Never `git add` it, never put it in a diff | `.armada/*` is gitignored. If the person asks to add it to the repo, `git add -f` the file and commit it |

## Reading, or asking for an Approve

A page is for reading. Its new revision shows on the Job's card with Open and
notes, and nothing asks the person to approve it. Put
`<meta name="armada-review" content="approve">` in the page's `<head>` only
when you need his yes on it, such as a design you will build from. Leave it
out of a status page, a report or findings he reads.

A page asks without the mark while your plan has a `document_approved` gate
open, or the workflow step you are on ends on `document_approved`. Then each
new revision asks again, and his approval of an older one is refused.

**A page that asks opens with the ask.** Put one sentence first that says what
he decides, then the ask: the first `<armada-vote>`, `<armada-action>` or
`<h2>`. Fleet counts the body text before that block, headings left out. More
than 120 words, or none at all, and Fleet keeps the revision as one for reading,
does not put it to him, and tells you what to move. Fold the detail below the
ask, in `<details>` or under a later `<h2>`. A page that asks is one ask and
one item in his list, which Fleet titles `Approve "<title>"?`. Put another
question to him as its own sketch, part or item, never bundled into this one.

## What it is for

A page may say what it is for in one line shown under its title. Put it in the
`<head>`:

```html
<meta name="armada-for" content="Picks the store the lease reads; your answer decides which one is built.">
<link rel="armada-for" href="https://example.com/issues/7" title="Issue 7">
```

The `content` is one sentence: what the page serves and what his answer
changes. Fleet keeps the first 200 characters. Each `<link rel="armada-for">`
links the pull request or issue it serves. Fleet keeps at most 2 links whose
`href` starts `http://` or `https://` and is a pull request's or an issue's, and
tells you which it dropped. Fleet adds your plan and the open pull requests you
hold, and they come first, so leave those out.

## Which features it serves

A page that serves a feature of the library names it in the `<head>`, one slug or
several separated by commas:

```html
<meta name="armada-feature" content="voting-on-takes">
```

Fleet files the page under each feature the project holds. A slug it does not
hold is not refused: it is kept for the Operator to confirm.

## Buttons and takes are parts

Buttons and takes do not need a page. Add them with `add_part`: `kind`
`buttons` for buttons he presses, and `kind` `takes` for takes he picks
between. A part that asks carries `question`, what he decides in plain words
ending in `?`, which titles his item. A takes part is a vote and stands alone,
with no explaining drawing beside it: put the background in its `question` or
`for` line. Put your pick first. Draw a take about a screen as a `mock` of that screen with short,
plausible content and its parts named by `data-part`, and labelled blocks only
for a choice that is not a screen. He answers with a pick, or asks for changes with his
words, and Approve never stands in for it. Words and a drawing ask for Approve or Ask for changes, takes ask
for a pick or Ask for changes, buttons act when pressed, and `asks: false` makes words an aside.
Say in the opening sentence which parts ask and which only inform.

The two sections below are for buttons on the rows of a page he is already
reading, and for a vote inside it.

## Actions on a row

An action is a button on a row of a table of things to review. His press calls
back to Fleet, which runs it in your Job.

```html
<tr><td>Lease clock drifts</td><td>
  <armada-action id="investigate-7" act="start" label="Investigate" item="row-7" brief="Find why the lease clock drifts."></armada-action>
  <armada-action id="discuss-7" act="message" label="Discuss" item="row-7"></armada-action>
</td></tr>
```

| Act | What his press does | Also takes |
|---|---|---|
| `message` | You are sent `He pressed "<label>" on <item> in "<title>".`, the row's text and his words | |
| `start` | A Job starts at once on `brief`, the row's text and his words, and you are told its id | `brief`, and `repository` where it is not yours |
| `answer` | Your ask is answered with that option, as his own pick | `ask`, the item's id in `waiting_for`, and `option`, one of its labels |

Give every action an `id` unique on the page, a short `label` and the `item` it
sits on. Fleet runs these three acts only. Anything that lands, merges, deletes
or stops is a `message` button whose label says what you will do, such as
`Merge it`, and you do it when the message arrives. Fleet names each action
that will not run when it keeps the page.

A `message` button opens a box for his words before it sends. Where the label
says it all, such as `Merge it` or `Mark done`, write `words="none"` and his
press sends at once.

## Ticks on a row

A tick is a box he ticks, such as a Keep column. It messages nobody: his press
saves the page as his own revision with `checked` added or taken off that tag,
and you are not woken. Read it with `get_artifact`, which returns the newest
revision with each `checked` as he left it. The `label` is the box's name and
tooltip; in a column headed Keep the box alone is enough.

```html
<td><armada-tick id="keep-redis" label="Keep Redis" checked></armada-tick></td>
```

Give every tick an `id` unique on the page. Write `checked` for a box that starts
ticked, and leave the rest of the tag as it is.

## Votes inside a page

A vote inside a page asks him to choose between two or more takes of one thing.
Put any page content in a take, drawn as above. His vote comes back to you
as a message with every note he wrote.

```html
<armada-vote id="layout" form="score" question="Which layout?" parts="header,list,footer">
  <armada-take id="dense" title="Dense"><armada-sketch>...</armada-sketch></armada-take>
  <armada-take id="roomy" title="Roomy"><armada-sketch>...</armada-sketch></armada-take>
</armada-vote>
```

| Form | He gives | Use it for |
|---|---|---|
| `pick` | One take, and a note on any of the rest | One winner |
| `rank` | Every take in an order, a note on any | An order, such as what to build first |
| `score` | A keep or a drop on each part named in `parts`, per take | Parts of different takes that may be combined |

Give the vote an `id` unique on the page and a `question`, and each take an
`id` unique in the vote and a `title`. `parts` is for `score` only, and
required there. A part he leaves bare is no vote. Fleet names each vote that
will not count when it keeps the page.

## The skeleton

```html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Why do slot leases expire early</title>
<link rel="stylesheet" href="armada-kit.css">
</head>
<body>
<h1>Why do slot leases expire early</h1>
<p>The conclusion, in two or three sentences: what is true, how sure you are, what to do.</p>

<h2>What was measured</h2>
<p>…</p>

<h2>What was not measured</h2>
<p>…</p>
</body>
</html>
```

| Part | Rule |
|---|---|
| `<title>` | The document's name. Keep it the same in every revision, because a note names the page by it |
| One `<h1>` | The same words as the title |
| First `<p>` after the `<h1>` | The conclusion. The Landing shows it with the title |
| `<h2>` | One per section. The contents rail lists them, and a note names its section by the text. Keep an `<h2>` unchanged across revisions |
| `<h3>` | A part of a section. Not in the rail |

Say what was not measured in its own section. The person reads that section to
know how far to trust the rest.

## The kit and your own style

`<link rel="stylesheet" href="armada-kit.css">` gives headings, paragraphs,
lists, tables, code, quotes and figures Armada's type and colour. A page with
no style of its own reads right.

A prototype page can also link the repository's own stylesheet by its path from the
repo's root, such as `<link rel="stylesheet" href="src/app.css">`; `get_style_sources`
names them. Fleet draws them after the kit where the page is served sealed.

Add a `<style>` only for what the kit does not say: a narrower column, a
larger first paragraph, tabular figures, a bar. Your rules come after the kit's
and win. Use the kit's variables, not hex values.

| Variable | For |
|---|---|
| `--fg-default`, `--fg-muted`, `--fg-subtle` | Text, secondary text, metadata |
| `--bg-sunken`, `--bg-raised`, `--border-subtle`, `--border-default` | Wells, panels, rules |
| `--accent` | The one emphasis colour |
| `--status-completed-success`, `--status-completed-failed`, `--status-awaiting-review`, `--status-running` | Good, bad, caution, in flight |
| `--space-1` to `--space-12`, `--text-xs` to `--text-2xl`, `--font-mono` | Spacing, type size, figures |

Never mark a box, card, callout, table cell or diagram node with a coloured stripe on one side (`border-left: 3px solid`, `box-shadow: inset 4px 0 0`).
The owner, 19 Nov 2026: "I hate these little edge borders."
Use a tint fill of the hue, a full hairline outline in the hue, a coloured glyph or dot, a chip, or a header band across the whole top.

## Sketches

`<armada-sketch>` draws a live sketch. The person plays its steps, and notes a
part of it.

```html
<armada-sketch title="Lease clock against a Check run"><script type="application/json">
{"nodes":[
  {"id":"handed","kind":"box","x":0,"y":0,"title":"Bay handed over","body":"The Job gets the bay","icon":"hard-drive","step":1},
  {"id":"clock","kind":"box","x":330,"y":0,"title":"Lease clock starts","body":"30 minutes","icon":"clock","step":2},
  {"id":"expires","kind":"box","x":660,"y":0,"title":"Lease expires","icon":"lock","step":3,"color":"red"}
],"edges":[
  {"id":"handed-clock","from":"handed","to":"clock","step":1},
  {"id":"clock-expires","from":"clock","to":"expires","label":"30 minutes","step":3}
]}
</script></armada-sketch>
```

The `title` is the sketch's name in a note, so give each sketch its own. The
scene is JSON, and it must not contain the text `</script>`. Put a sketch where
the words need a picture of a flow, a structure or a sequence, and one idea per
sketch.

**A scene that does not validate draws an empty frame, and Fleet tells you in a
notice.** The write is not refused, so fix the scene and write again. The rules:

| Part | Rule |
|---|---|
| Ids | Unique among nodes, and unique among edges |
| Edge | `from` and `to` are ids of nodes in the scene |
| Node `kind` | `box`, `group`, `lane`, `label`, `code`. A `group` and a `lane` need `w` and `h` |
| Node fields | `id`, `kind`, `x`, `y`, and optionally `w`, `h`, `title`, `body`, `icon`, `lang`, `step`, `shape`, `color` |
| Edge fields | `id`, `from`, `to`, and optionally `label`, `flow`, `step`, `color`, `line`, `head`, `path` |
| `icon` | One of: activity, bot, box, clock, cpu, eye, file, git-branch, git-merge, globe, hammer, hard-drive, layers, lock, package, rocket, scale, scroll-text, server, settings, shield-check, terminal, webhook, wrench, zap |
| `shape` | `box`, `pill`, `circle`, `diamond`, `cylinder`, `hexagon` |
| `color` | `blue`, `teal`, `green`, `amber`, `orange`, `red`, `grey` |
| `line` | `solid` (the default), `dashed` or `dotted`. Dotted for an optional or later step. `flow: true` is dashed |
| `head` | `end` (the default), `start`, `both` or `none`. Both for a two-way exchange, none for a plain link |
| `path` | `elbow` (the default), `straight` or `curve`. Straight for a short hop, curve where elbows would cross |
| `step` | A finite number. Nodes and edges of one number play together, in order |
| Layout | Boxes are laid out from `x` and `y`. Space them about 330 apart across and 170 down, and Bridge moves them only as far as overlap needs |

An unknown `kind`, `icon`, `shape`, `color`, `line`, `head` or `path`, a duplicate id or an edge to a
missing node fails the whole scene. Use `color` for meaning: `red` for what
fails, `amber` for what is unknown, `green` for what works. Leave the rest
uncoloured.

`kind` also accepts `wire` and `screen`, wireframes of a product's screen for a
repository with no styles. The `show_sketch` tool describes them.

**For a screen or component of a repository with styles, use `kind: "mock"`.**
It is HTML in a sealed frame `w` wide, drawn with the repository's own
stylesheets, and it sits on the canvas like any node, beside arrows and tables.
Write `html` with the app's real class names, because a mock is only as true as
the markup typed for it. **Call `get_design_catalogue` before the first mock**,
rather than reading stylesheets: one call answers the repository's tokens by
role with each theme's value, its components with their classes and a markup
sample, the glyphs a mock may name and the house patterns it keeps. Ask for one
`area`, narrowed with `match`, such as `tokens` with `--space`, or `components`
with `settings`. `get_style_sources` lists the stylesheets closest to your work, and `styles` and
`css` are optional: the tool describes both. A mock that cannot be styled is
named in the same notice as a bad scene. A mock is a still picture, so what the
person must press and move through is a walk.

## Graphs

`<armada-graph>` draws a chart from a Vega-Lite spec, in the same look as the
graphs in a Job's thread: its axes, grid, legend and a readout under the
pointer. Put the spec in a `<script type="application/json">` child, with its
rows in `data.values`:

```html
<armada-graph title="Errors by hour"><script type="application/json">
{"data":{"values":[
  {"hour":"13:00","day":"Monday","errors":14},{"hour":"14:00","day":"Monday","errors":13},
  {"hour":"13:00","day":"Tuesday","errors":15},{"hour":"14:00","day":"Tuesday","errors":38}
]},
 "mark":{"type":"line","point":true},
 "encoding":{"x":{"field":"hour","type":"ordinal"},
             "y":{"field":"errors","type":"quantitative","title":"Errors"},
             "color":{"field":"day","type":"nominal"}}}
</script></armada-graph>
```

`<armada-graph graph="<id>">` draws one of the Job's live graphs, by the id it
has in the thread. Bridge draws it again each time Fleet reads new rows.

The spec is the subset the thread's graphs read: marks `line`, `area`, `bar`,
`point`, `rule`, `text` and `arc`, with `layer`; channels `x`, `y`, `color`,
`theta`, `text`, `strokeDash` and `tooltip`. Put a unit in a title's last
brackets, `"p99 (ms)"`, and the axis and readout carry it. The `title` attribute
names the graph, else the spec's `title` does. A spec that does not read draws
a muted line saying why in place of the graph, so read your page once it is
kept. The JSON must not contain the text `</script>`.

## Figures and charts

Draw a chart with `<armada-graph>` where the subset holds it. Anything else is
an inline `<svg>` in a `<figure>`, drawn from shapes and text. Bridge drops
`img`, so a chart is never a picture file.

- Give the `<svg>` a `viewBox` and no fixed width, so it scales to the column.
  The kit sets its text colour, type and size.
- Colour a mark with a class and a rule in your `<style>` using the kit's
  variables, as below. A `fill` or `stroke` attribute may also be a variable,
  such as `fill="var(--accent)"`. A hex value does not follow the theme.
- Say what the chart shows in `role="img"` and `aria-label` on the `<svg>`, and
  put the figures behind it in a `<table>` as well, so a person can note a row.
- Set `fill="none"` on a line or outline, as any SVG needs.

```html
<figure>
  <svg viewBox="0 0 240 100" role="img" aria-label="Failures by week">
    <rect class="bar" x="10" y="40" width="40" height="50"/>
    <rect class="bar" x="70" y="20" width="40" height="70"/>
    <rect class="bar bad" x="130" y="60" width="40" height="30"/>
    <text x="30" y="98" text-anchor="middle">W1</text>
    <text x="90" y="98" text-anchor="middle">W2</text>
    <text x="150" y="98" text-anchor="middle">W3</text>
  </svg>
  <figcaption>Failures by week</figcaption>
</figure>
<style>
  .bar { fill: var(--accent); }
  .bad { fill: var(--status-completed-failed); }
</style>
```

- Put figures in a `<table>` with `<thead>` and `<tbody>`. The person notes a
  row of the body, so one row holds one fact.
- A caption goes in `<caption>`, not above the table.
- For a bar, put a `span` with a class in a cell, and set its width and
  colour in your `<style>`:

```html
<style>
  .bar { display: block; block-size: var(--space-2); background: var(--accent); }
  .w62 { inline-size: 62%; }
</style>
<td><span class="bar w62"></span></td>
```

- Set figures in `--font-mono` with `font-variant-numeric: tabular-nums` so
  columns line up.

## A page that moves

A page may run its own inline `<script>`: toggle a diagram's states, step
through a sequence, filter a table, switch between drawings. Everything else
stays shut. The worked example is `examples/interactive-page.html` in this
skill's folder. Read it, then write your own page the same way.

Use it for several states of one drawing, a sequence to step through, or a
table to filter. Do not use it for a page that only reads, or when one state
says it all. A table and a sketch are enough for most pages.

- Inline `<script>` only. A `<script src>` is refused.
- Wire events with `addEventListener`. An `onclick="..."` attribute is refused.
- No network: no `fetch`, XHR or WebSocket. Images are `<img>` with a `data:`
  URL, a `<canvas>` the script draws on, or inline `<svg>`. All data lives in
  the page.
- Controls are kept: `<input>`, `<select>`, `<textarea>`, `<button>`. Read
  them in a script and write the result into the page, as a calculator or a
  filter does. `crates/bridge-native/fixtures/page-scripts-source.html` holds
  a small calculator and a canvas chart.
- No form that submits, no navigation, no new window. Call `preventDefault()`
  on a form's `submit` event; the policy refuses the submit anyway
  (`form-action 'none'`). An in-page `#anchor` is fine.
- Do not rely on `localStorage` or cookies.
- Shortcuts use plain keys or ⇧ only. Bridge takes Esc and almost every ⌘
  key before the page hears it, so a ⌘J listener never fires. ⌘C, ⌘V, ⌘X, ⌘A
  and ⌘Z still reach the page.
- Set a colour or a size from a class and a rule in `<style>`, not from a
  `style="..."` attribute.
- The page must read complete before any script runs. The card's small
  picture, the PDF and the phone show it with scripts
  off, so the first state is real HTML: tables, text and a default diagram in
  the markup. The script only reveals other states. Hide a control that does
  nothing without a script with `html:not(.js)`, and add `js` to
  `document.documentElement` first thing in the script.
- Armada's own buttons and votes (`<armada-action>`, `<armada-vote>`) are drawn
  by Armada. A page's script cannot press or cast them.
- The usual page rules hold: the ask within 120 words of the top when the page
  asks, and no coloured stripe down one side of a box, card, callout, table
  cell or node. Use a tint fill, a full hairline outline, a glyph or dot, a
  chip, or a header band across the top.

## A clickable prototype

When the person asks for a Prototype in a repository other than Armada, write it
as a page that moves: a screen of their app they can click through. Armada's own
repository uses scenes and `show_prototype` instead.

- Link the app's own stylesheets by repo path, as *The kit and your own style*
  says, and write the markup with the app's real class names. Leave out
  `armada-kit.css` unless the app has no styles.
- Each screen is a `<section data-screen="...">`. The first is in the markup,
  shown, and the rest are hidden until the script shows them.
- A press that moves between screens is a button the script wires with
  `addEventListener`. Give each one a `data-part` so a note on it names it.
- Data is short and plausible, written into the page.
- Save the page again to change it. Each save is its next revision and redraws.

## What Bridge drops

The page is read element by element from an allow list. Dropped, without an
error:

| Dropped | Instead |
|---|---|
| `<script src>`, event handler attributes such as `onclick` | An inline `<script>` and `addEventListener`. See A page that moves |
| `style="…"` attributes | A class and a rule in `<style>` |
| `<img>` with an address other than `data:`, `<video>`, `<audio>` | A `data:` image, an inline `<svg>`, a table, a bar, a sketch |
| In an `<svg>`: `<script>`, `<foreignObject>`, `<use>`, `<image>`, an `<a>` with an address, gradients and filters, `style="…"` | Shapes, text and `<g>`, coloured by class |
| `<iframe>`, `<object>`, `<embed>`, a `<form>` that submits | Words. `<input>`, `<select>`, `<textarea>`, `<button>` and `<canvas>` are kept |
| Any `<link>` but `armada-kit.css` and a repository stylesheet's path | `<style>` |
| A CSS rule with `url(…)`, `@import`, `@font-face`, `@keyframes` | System fonts, no motion |
| A link that is not `#id` or `http(s)://` | A full address |

Nothing is fetched from the network. Name a source as a link with its words.

## How it should read

- Facts, in the order the person needs them. The conclusion comes first.
- No narration: not "let's look at" or "it is important to note". Each
  sentence adds something the person did not have.
- No emoji, no gradients, no glows, no sheen, no grain. Use the kit's
  colours for what they mean: a state, a kind, a figure that matters. The kit
  already gives a page muted body text, roomy spacing and quiet surfaces, so
  leave them and add no bright fills.
- Apply the humanizer rules to every sentence: no "not X but Y", no closing
  line that repeats the paragraph, no triad for rhythm, no dashes as
  connectors.
- Name the number, the file and the date. Say "7 of 41" and not "a few".
- Say how sure you are once, where it applies, and say what you did not check.

## Revising

**The person's notes arrive as one numbered message.** Each note has its
subject on the number's line, which ends in the quoted words, the sketch and
its parts, or the table row, and the person's words beneath:

```
1. Document "Why do slot leases expire early", revision 1, section "How the lease clock runs": words "leave the limit as it is"
   Why not raise the limit instead?
```

- Answer every note by changing the page where the note points. A note on a
  sentence is answered at that sentence, a note on a part of a sketch in or
  beside that sketch, a note on a row in that row or just under the table.
- If the answer is "no, because", write the because into the page. The reply
  in the thread is short; the page is the answer.
- Write the same file again. Do not make a new file, and do not write a
  `-v2` copy. Fleet keeps each different write as the next revision, and
  Changes marks what moved on.
- Keep the `<title>` and the `<h2>` text. Each note finds its section by them,
  and the change that answers it is the nearest one in that section.
- Change what the note asked, and leave the rest of the page alone. A rewrite
  of untouched paragraphs hides the answers among changes.
- Say in the thread, in one line, that the next revision is written.

## Margin threads

**A comment in the page's margin is a thread, not a note.** It arrives
naming its thread, such as `m1`, the section and the quoted passage.

- Answer it with `answer_thread`, naming the thread. The answer stays in the
  thread and changes nothing on the page, so do not write the page for it.
- When he presses Make this change, call `suggest_edit` with `struck`, the
  words on the page to replace exactly as they read, and `added`, the words in
  their place. Do not write the page: his Accept writes it as the next
  revision, and Fleet tells you which one. Build on that revision.
- When he settles a thread, add its outcome to the page's Decisions section
  and write the page again.
- A comment on a line of your plan is a margin thread too, naming the group
  and the line. Answer it the same way. `suggest_edit` works only while the
  plan waits on his approval, and his Accept records the plan's next version.
  Once he has approved, record a new version with `ask_again` instead.
