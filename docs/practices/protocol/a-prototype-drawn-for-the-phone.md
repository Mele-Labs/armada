# A prototype drawn for the phone: `get_prototype_pictures` and `get_prototype_picture`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 29 Nov 2026. `docs/concepts/scenes.md`, *On the phone*.
**Additive only**: two read operations and their routes, and four types; no event kind and no field on an existing type.
There is no number to bump: the protocol ID moves with `crates/ipc/src`, the operation files and the route table.
Pocket reads it; the native Bridge draws the scene itself and reads none of it.

| Where | Side | Carries |
| --- | --- | --- |
| `get_prototype_pictures`, `GET /sessions/artifacts/prototype?session_id=&artifact=&part=&revision=` | Pocket asks, Fleet answers `PrototypePictures` | `drawn` (`PrototypeDrawing`: `drawing`, `drawn` or `trouble`), `states`, each a `PrototypeStatePicture` (`id`, `title`, `says`, `width` and `height` in pixels), and `trouble`, Fleet's words, only on `trouble` |
| `get_prototype_picture`, `GET /sessions/artifacts/prototype/picture?…&state=` | Pocket asks, Fleet answers the bytes | `image/png`, with `nosniff`. 404 `fleet.prototype_picture_unknown` where none is drawn |
| `PrototypeStateFile` | The native Bridge writes, Fleet reads | One line of `states.json` beside the pictures: a `PrototypeStatePicture` with its `file`. **Not on the wire** |

**The Mac draws, Fleet keeps, the phone shows.** The first ask of a revision runs the kept build's `--prototype-pictures <part.json> <dir>` and answers `drawing`.
Pocket asks again every couple of seconds until `drawn` or `trouble`.
A revision is drawn at most once at a time, and once drawn it is read from Armada's support folder, `prototype-pictures/`, and never drawn again.
`trouble` stands in memory until Fleet restarts, so a revision that would not draw is not drawn on every ask.

**The GET shares its path with `show_prototype`'s POST**, as `get_job_copy` shares one with `change_job_copy`.
The phone's door rules on both reads as on `/sessions/artifacts/page`: the Job is the query's `session_id`.
The Gateway forwards both, and a forward hands back Fleet's `Content-Type` and its bytes as they came.

**Skew.** The IDs differ, so a Pocket and a Fleet either side of this change refuse one another and the lifeboat serves.
A Fleet whose kept native build predates `--prototype-pictures` answers `trouble`, saying the build is older than drawing a prototype for the phone.
