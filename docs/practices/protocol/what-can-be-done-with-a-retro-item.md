# What can be done with a retro item: `reader`, `reopened`, `file_lesson` and `keep_lesson`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 2 Dec 2026. `docs/concepts/retro.md`, *Who reads an item* and *Agree and disagree*.
**Additive on the wire**: optional fields on `RetroItem`, `Lesson`, `RetroAnswered` and `RetroRecord`, three types, and two operations.
There is no number to bump: the protocol ID moves with `crates/ipc/src`.
Types live in `crates/ipc/src/retro.rs`. Pocket holds none of them.

| Where | Side | Carries |
| --- | --- | --- |
| `RetroItem.reader`, `Lesson.reader` | Fleet | `owner`, `future_jobs` or `first_mate`. Absent on an item kept before this change |
| `reopened`, a `ReopenedLesson` | Fleet | `lesson_id`, the earlier item, and `session_proposed`, `issue_filed` or `logbook_entry`, what it was resolved with. Present on an item that comes back, and such items lead `Retro.items` |
| `issue_filed` | Fleet | The issue `file_lesson` filed, on an `agreed` item |
| `logbook_entry` | Fleet | The entry `keep_lesson` kept the line as, on an `accepted` item |
| `RetroAnswered.reader`, `RetroAnswered.repeats` | The model answers | Who reads the item, `owner` where absent; the id of an earlier item off the list it was handed |
| `RetroRecord.brief`, `landed`, `promises`, `laters` | Fleet | What the Job may have missed: `RecordSaid`, `RecordLanded` and `RecordLater` rows, with a `cite` each |
| `file_lesson`, `POST /lessons/:lesson_id/file` | Bridge sends | No body. Answers the `Lesson`. 422 `fleet.lesson_not_filable`, 500 `fleet.lesson_not_filed` |
| `keep_lesson`, `POST /lessons/:lesson_id/keep` | Bridge sends | No body. Answers the `Lesson`. 422 `fleet.lesson_nothing_to_keep` |
| `start_lesson_session` | Bridge sends | A `kit` item starts in the repository its own Job was in. `fleet.lesson_session_nothing_to_work_on` is not raised |

**An item that is a Later item settles it** when it is filed, dropped or a Job is started for it, so `SessionChanged` carries the Job's `later` without it.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event.
