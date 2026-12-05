# What a Job worked with: `get_retro_worked_with` and `hand_retro_worked_with`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 5 Dec 2026. `docs/concepts/retro.md`, *What it worked with*.
**Additive on the wire**: one optional field on `RetroWritten`, twelve types, and two operations.
There is no number to bump: the protocol ID moves with `crates/ipc/src`.
Types live in `crates/ipc/src/retro_worked.rs`. Pocket holds none of them.

| Where | Side | Carries |
| --- | --- | --- |
| `WorkedWith` | Fleet | `entries`, each a `WorkedEntry` with its one `WorkedSuggestion`. An entry with none is not served, and its name is in `nothing_to_add`, in the record's order. Absent is none |
| `WorkedEntry` | Fleet | `id` (`feature:<slug>` or `design:<entry>`), `kind` (`feature` or `design`), `name`, `touched` (`read` or `changed`) and `how`, one plain line saying how Fleet knows |
| `WorkedSuggestion` | Fleet | `id` (`r<n>:<entry id>`), `kind` (`section`, `pattern` or `doc`), `section` on a section, `words`, `place` (a feature's slug or a file's path), `lands` (`armada` or `repository`), `handed`, `change` and `lines` |
| `WorkedSuggestion.change`, `WorkedChange` | Fleet | `replace` where it takes lines out and has words, `remove` where it takes lines out and has none, else `add`. Absent is `add` |
| `WorkedSuggestion.lines`, `WorkedLine`, `WorkedMark` | Fleet | A `section` drawn in place: the section's lines as the feature library holds them now, each `{ text, mark }` with `mark` `kept`, `removed` or `added`, the added after the last removed or at the section's end. Absent for a `pattern` or `doc`, for the glossary, and where a line it takes out is no longer on the page. Bridge then shows `words` alone |
| `RetroWritten.worked`, `WorkedAnswered` | The model answers | One update per entry it was handed: `entry`, `kind`, `section`, `words`, `place` and `removes`, the lines of the section, word for word, it takes out. Absent is none, and one that will not read costs only itself. It is handed each feature's written sections as `page` to quote from |
| `get_retro_worked_with`, `GET /sessions/:session_id/retro/worked_with` | Bridge reads | The newest retro's part. `entries: []` where no retro is written. 404 `fleet.no_such_session` |
| `hand_retro_worked_with`, `POST /sessions/:session_id/retro/worked_with/hand` | Bridge sends | `HandWorked { suggestion_ids }`. Sends the Job one message of the person's naming each update and each line it takes out, keeps each `handed`, and answers the `WorkedWith`. 422 `fleet.retro_suggestions_none` for no ids, 422 `fleet.retro_suggestion_unknown` for one the newest retro does not hold, 403 `api.the_persons_own` for a Job's caller |

**Design entries are the ones he tagged.** Fleet keeps no record of a Job reading the design catalogue, so `design` entries are `read`, from Design tags in his own messages, and none is ever `changed`.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event. The message handed is a thread row like any he sends.
