# Teaching

**What it is:** The owner selects something in Bridge or a Job, presses Teach and says what he wants, and Fleet reads that into a proposal of up to six parts that he checks and saves: a note for agents, a Words mod, a Fleet mod, a theme tweak, a layout change and a lifecycle rule.

---

**Kind:** Concept.

A Job's reply names `ARM-123`, and it is plain text.
You select it, press Teach and write "this is a Jira key, link it".
Fleet answers with a Logbook note, a pattern for Jira keys and, for this repository, the address its Jira site opens them at, found in the Manifest's tracker settings.
You save, every `ARM-123` in every message links from then on, and the live Job is told.
The mods are files on this machine, so a later Job in another repository finds the same pattern and is given the address that repository has.

## What he presses it on

Teach is on the selection bar, which lists it first, and on a right-click or the ContextMenu key over a row.
A ticket's head in a Job's lanes is one of those rows.

| Source (`kind`) | Pressed on | May produce |
|---|---|---|
| `words` | Words selected in a Job's prose | Note, Words |
| `command` | A command row | Note, Words |
| `notice` | A Fleet notice, whose word is `ids[0]` | Note, Fleet, Rule |
| `task` | A task in a Job's plan | Note, Words |
| `check` | A Check's result | Note, Words |
| `pull_request` | A pull request | Note, Words, Rule |
| `ticket` | A ticket in a Job's lanes, whose key is `ids[0]` | Note, Rule |
| `panel`, `row`, `title_bar` | One of Bridge's own panels, rows or the title bar | Tweak, Layout |

A part a source cannot make is dropped, and never refused.
A teaching on Bridge's own interface has no agent in the room, so it has no note, and the panel offers no reach for it.

## The proposal

> **Rule.** `read_teaching` is one model call that keeps nothing, and `save_teaching` keeps what the owner left.
> Why: the owner checks what Fleet understood before anything is written, and a reading he never saves leaves no trace.

The call runs on the retro model, client and budget, and takes what he selected, the message it came from, what he wrote and how far it reaches.
Reach is this repository or every repository, and a reach of one repository needs a repository Fleet serves.

| Part | Is | Kept as |
|---|---|---|
| `note` | What an agent should be told from now on: a section, a kind and one or two lines | A Logbook entry. [Logbook](logbook.md) |
| `words` | A pattern learned once, such as a Jira key, with its name and the selected words as its example | A Words mod: `words.toml` |
| `fleet` | A notice rule: `{notice word, tell, quiet, batch or call, job, repo or everywhere}`, and optionally `matches`, a pattern over the notice's text, and `when`, what to do instead under a condition | A Fleet mod: `fleet.toml`, one rule |
| `tweak` | Token declarations over whichever theme is chosen, at most 12 | A tweak mod: `tweak.css` |
| `layout` | The same text a layout mod's `layout.json` holds | A layout mod. [Layout mods](layout-mods.md) |
| `rule` | A lifecycle rule: when it fires, what it checks, what it does, its autonomy and what it does on failure, and `untestable`, what he named that Fleet cannot test | A rule piece in Kit, not a mod: `rules/<id>.toml`. [Protocol](../practices/protocol.md), *Lifecycles and rules, saved* |

At least one part is present, and an answer with none left is refused.
Fleet fills a tweak's `was` from the token's current value, and its `used_in` and `note` from the tokens file.
The model is given the token names from `packages/tokens/tokens.json` and the regions and ids of `crates/ipc/layout-registry.json`, and can propose no others.

### An address for each repository

> **Rule.** A Words mod holds the pattern once and an address per repository.
> Why: `ARM-123` opens at one place in one repository and at another place in the next, and the pattern is the same.

**A read looks first.** When it proposes words for a repository, `read_teaching` carries the address that repository has in the words part, as `{template, found}`, looking in the order below after a Words mod with the same pattern that already has one.
The pattern search is bounded, and a read that finds none carries none.
A save writes the address the proposal carries, as it was found.

Where the proposal carries no address, the save looks for one, off the request, and does not wait for it.

| Order | Source | Written as |
|---|---|---|
| 1 | The Manifest's tracker names a site, and its adapter builds the address from the example | `found = "settings"` |
| 2 | The text of up to five recently merged pull requests holds an address with a match of the pattern in it | `found = "pull_request #<number>"` |
| 3 | Neither: he is asked once, in Needs you, for that mod and repository | `found = "person"` |

An address a person wrote is never replaced by one that was found.
`list_word_rules` says where each rule's address was found, so Bridge's link can say.
Teaching a pattern a Words mod already holds adds or replaces that address in it, and makes no second mod.
The mod's layout is in [Mod](mods.md), *words.toml*.

### A rule for a notice

Every notice Fleet sends to a Job carries a kind word, and that word is what a Fleet rule names.
The words are the `Notice` enum in `crates/ipc/src/notices.rs`.

| Group | Words |
|---|---|
| Pull requests | `pr_checks_failed`, `pr_conflicts`, `pr_dropped`, `pr_unmergeable`, `pr_merged`, `pr_auto_merge`, `pr_ready_to_merge`, `pr_queued`, `pr_handed`, `auto_land_refused` |
| Slots and the build | `behind_base`, `slot_free`, `slot_kept`, `slot_stranded`, `build_moved`, `write_clash`, `main_red`, `check_bay` |
| Workflow and delivery | `rail_nudge`, `rail_step`, `stop_nudge`, `plan_approved`, `workflow_changed`, `delivery_asked`, `delivery_chosen`, `watch_saw`, `task_marked`, `lifecycle_rule`, `lifecycles_clear` |
| Usage and handoff | `usage_trip`, `limit_wake`, `sign_in_wake`, `context_handoff` |
| Others | `retro_note`, `reply_claim`, `walk_failed`, `issue_lost`, `document_sketch`, `operator`, `started_job_ended`, `gate_closed`, `gate_hold` |
| Teaching | `taught` |

> **Rule.** A mute beats a rule, and the nearest place beats a farther one: a Job's rule, then its repository's, then everywhere's.
> Why: a person turning a notice off is the stronger, newer word, and a rule for one Job is more particular than one for all.

Among rules of one place, the later mod name wins.
A notice with no rule is told.

> **Rule.** A rule may name the notices it covers by their words, and may do something else when a condition about the Job holds.
> The conditions are `blocks_merge`, `open_pull_request`, `working` and `owner_away`, and no others.
> Why: "batch these, and tell me only when it blocks a merge" is what he says, and a condition Fleet cannot read at the moment of sending is a rule Fleet would only guess at.

The reader gives `matches` only where he limits the rule to notices that say something, and `when` only where he names a condition from that list.
A condition he names outside it comes back in `untestable`, his own words for each, and no condition is made up: Bridge says Fleet cannot test it, and a rule saved with `untestable` is saved without it.
A pattern must work as a link pattern must and find words in the notice he pressed Teach on, or the rule is refused.
Conditions, their order and what unknown means are in [Mod](mods.md), *fleet.toml*.
What `tell`, `quiet`, `batch` and `call` do is in [Mod](mods.md), *fleet.toml*.

### A lifecycle rule

"When this is approved, move its tickets to Done" is a rule over the lifecycles of a Job's tickets, pull requests and deploys: When, If and Do, with an autonomy.
It is not a notice rule: that changes what Fleet does with a notice it sends, and this is what the Workflows page edits.

> **Rule.** A rule is held to what a rule piece is held to when Fleet reads it, and Fleet gives it its scope and its id.
> Why: a rule Fleet's own read would set aside never runs, and a model that chose where a rule is kept could write over another.

The model is given the lifecycles that apply to the repository with their states, the steps of its workflows and the acts Fleet runs, and can name no others.
A condition Fleet cannot test comes back in `untestable`, his own words for each, and is not made up; a rule saved with `untestable` is saved without it.
The scope is the reach: one repository is a rule within it, and every repository is a rule at the Default level.
The id is made from the name as the Workflows page makes one, with `_2`, `_3` where a rule of that id is kept or applies.
The panel draws the rule with the Workflows page's own fields, so When, If, Do, its autonomy and what it does on failure change before Save, and Save keeps what is shown.
Its steps are only those the rule names, because the panel does not read the workflows.

## Saving

> **Rule.** Everything is checked before anything is written, so a refused part leaves no entry, no mod and no rule behind.
> Why: a teaching that is half kept would be a Logbook line with no link, or a link with no line.

1. The note becomes a Logbook entry first, through `teach_logbook_entry`, with the Job and the message, notice or Check as its one evidence row. It stands at once.
2. Each other part but the rule is written as a mod, switched on. A name that is taken gets `-2`, `-3`.
3. Each mod's `mod.toml` records `taught_on`, what Teach was pressed on, and `entry`, the Logbook entry's id when the teaching had a note.
4. A rule is written last, as a rule piece in Kit, and the answer names it. It is not a mod, so it has no `mod.toml`.
5. Bridge is told the mods moved.
6. The Job it was taught in is told "From now on: <note>" with the `taught` notice, in Fleet's voice.
   A Job mid-turn has the line queued behind the turn, an idle one is woken, and one that has ended is not told.
   The save does not fail for want of someone to tell.

> **Rule.** Forgetting the Logbook entry removes every mod that records it as its `entry`.
> Why: the entry is the one thing that says the owner taught it and withdrew it.

A mod with no `entry` stays, such as one taught on Bridge's own interface.
A rule piece records no `entry`, so forgetting the note leaves the rule, and the Workflows page deletes it.
Switching a mod off in Mods is the way to stop one without forgetting the note.

## Safety

> **Rule.** A pattern is held to what Bridge's JavaScript engine and Fleet's both read, and an address to an address that opens.
> Why: Bridge runs every taught pattern on every message it draws, so one bad pattern would slow or hang every screen.

| Refused | Because |
|---|---|
| A pattern that does not match all the selected words | The example must be found whole, from its first character to its last |
| A pattern that matches the empty string | It would match everywhere |
| Lookaround, a backreference, an inline flag, a named group, a POSIX class, a class inside a class, an escape JavaScript lacks | Only the subset both engines read the same |
| A repeated group that holds a repeat or a choice: `(a+)+`, `(a\|aa)+` | JavaScript backtracks through it without end on a near miss |
| A pattern over 200 characters, or empty | Bounded |
| An address that is not `http` or `https`, has a space, a brace other than `{match}`, or no host | It could not open |
| `{match}` in the address's host | The selected words must not choose where it goes |
| A token that is not in the tokens file, a value `theme.css` refuses, or over 12 tokens | A tweak is checked as a theme is |
| A layout `validate_mod` refuses, or a region the registry lacks | It is checked as a layout mod is |
| A notice word no `Notice` has, or a place that does not parse | A rule must name something Fleet sends |
| A rule's `matches` that breaks any pattern rule above, or finds nothing in the notice it was taught on | It would never apply, or would hang Bridge |
| A condition outside the four, or one tested twice in a rule | Fleet can test only what it keeps, and the second could never be reached |
| A rule a read of its file would set aside: a lifecycle or a state that does not apply, or text that does not parse | It would never run |
| A rule with no name, a name over 60 characters or one on more than one line | Its id is made from the name |

A rule refused is `fleet.teaching_rule_refused`, as a notice rule is.
The codes, `fleet.teaching_words_refused` and its siblings, are in `crates/ipc/operations/read_teaching.toml`.

## Teach or Mod

| | Teach | Mod |
|---|---|---|
| Press it for | A note, a pattern, a notice rule, a lifecycle rule, a token tweak or a layout change | Anything Teach cannot propose |
| It is | One press, one model call, a proposal saved in place | A Job he talks with |
| Conversation | None | Yes |

Teach is the first to press when the ask fits one of its six parts.
Mod is for the rest, and starts a Mod Job: [A Mod Job](mods.md#a-mod-job).

## What it is not

> **Rule.** A teaching never changes Armada's code.
> Why: a mod is a file checked against a whitelist, and a sentence read by a model is not safe to turn into a change to Fleet or Bridge.

Teaching changes what agents are told, what Bridge links, how it looks and is arranged, what Fleet does with a notice it already sends, and a lifecycle rule over the acts Fleet already runs.
A new kind of rule, or a different way Fleet works, is a code mod: a Job implements it, and it lands as a pull request like any other change.
**Code mods are the next plan,** and nothing here depends on them.

## Where it sits

| Piece | Home |
|---|---|
| The operations | `read_teaching`, `save_teaching`, `list_word_rules` in `crates/ipc/operations/` |
| The wire | `crates/ipc/src/teaching.rs`, mirrored by `classic-final:packages/protocol/src/teaching.ts` |
| Notice words | `crates/ipc/src/notices.rs` |
| Reading, checking, saving, finding addresses, asking | `crates/fleet/src/teaching/` |
| The panel | `TeachPanel` in `classic-final:packages/components/src/compositions/TeachPanel/`, and the walks `teach-anything`, `teach-mods` and `teach-rule` in the mock |
| What a Words mod and a Fleet mod hold | [Mod](mods.md) |
| Reading and keeping a rule | `crates/fleet/src/teaching/ruling.rs`, over `rule_as_read` in `crates/fleet/src/piece_saving.rs` |

Fleet's three operations are built, and Bridge's calls to them are in `classic-final:apps/desktop/src/main/teaching.ts`.
No real window provides a Teach source yet, so only the mock draws Teach.

## What is kept

| What | Where | Default |
|---|---|---|
| The note | The Logbook, as a standing entry with its evidence | |
| A Words, Fleet or tweak mod | `~/Library/Application Support/Armada/mods/<name>/`, `mod.toml` with `taught_on` and `entry` | On |
| A rule | A rule piece in Kit, `rules/<id>.toml`, within the repository or everywhere | |
| An address nobody found | A call in Needs you, asked once per mod and repository | |
| A reading that was not saved | Nowhere | |
