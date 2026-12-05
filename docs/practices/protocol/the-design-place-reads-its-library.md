# The Design place reads its library: `get_design_library`, `propose_component` and `answer_component`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 5 Dec 2026. [Design library](../../concepts/design-library.md).
**Additive only**: three operations, three routes, the types they carry, the `component` `WaitingSource` and `WaitingActKind`, and the `open_component` `NeedsYouAct`. No event kind is new.

| Where | Side | Carries |
| --- | --- | --- |
| `get_design_library` (`GET /sessions/design_library?project=`, `agent_access = "No"`) | Bridge reads | `DesignLibrary` `{ components[] }`; an unknown project is an empty library; a file that does not parse is a 422 `fleet.component_library_unreadable` |
| `components[]` | Fleet answers | `DesignComponent`: a `ComponentEntry` flattened, then `standing` and `changes[]?` |
| `ComponentEntry` | Both | `{ name, kind, files[]?, tokens[]?, used_in[]?, states[]? }`, `kind` one of `block`, `card`, `part`; `files[]` of `{ path, holds }`, `states[]` of `{ label, specimen }` |
| `standing` | Fleet answers | `"library"`, or `{ "proposed": { by_job_id, by_title, at, changes_asked } }` |
| `changes[]` | Fleet answers | `ComponentChange` `{ number, title, merged_at, job, repository, manifest }`, newest first, at most 5 |
| `propose_component` (`POST /sessions/component`, `agent_access = "Yes"`) | Job writes | `ProposeComponent`: a `ComponentEntry` flattened, and `session_id?`. 200 with the row; through the door a receipt `{ session_id, component }`, the item's id |
| `answer_component` (`POST /sessions/component/answer`, `agent_access = "No"`) | Bridge writes | `AnswerComponent` `{ project, name, verdict }`, `verdict` `"approve"` or `{ "changes": { words } }`. 204 once the Job is told |
| `WaitingItem.source` | Fleet writes | `component`, id `component:<project>/<name>`, text `Approve the <name> component?`, a `component` act |
| `WaitingActKind` | Fleet writes | `component`, Fleet's own: `target` is `<project>/<name>`, the project by its id |
| `NeedsYouAct` (`get_needs_you`) | Fleet answers | `open_component { project, name }`: the press opens that component's page in the Design place; Pocket opens the Job |

**Refusals.**
`propose_component`: 422 `fleet.component_unnamed`, 422 `fleet.component_unplaced` for a Job in no project, 409 `fleet.component_in_library`, 409 `fleet.component_proposed_elsewhere`.
`answer_component`: 422 `fleet.component_not_proposed`, 422 `fleet.component_answer_empty`.
`answer_waiting` refuses a `component` item with 422 `fleet.session_waiting_empty`, since it is answered on the component's page.
`waiting_for` refuses an item with a `component` act with 422 `fleet.session_waiting_fleet_act`, as it refuses `queue_stuck`.

**Nothing rides on an event.** A proposal publishes the Job's row, as any Needs you change does; the library itself is read on request.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream is neither better nor worse.**
