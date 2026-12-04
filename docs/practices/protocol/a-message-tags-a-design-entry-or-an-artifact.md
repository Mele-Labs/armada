# A message tags a design entry or an artifact: `TagKind::Design` and `TagKind::Artifact`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 3 Dec 2026. `docs/concepts/feature-catalog.md`, *A feature tagged in a message*, and `docs/concepts/artifact.md`, *Tagged and read across a project*.
**Additive only**: two `TagKind`s, and `url` on a `SessionTag` now also carries a design component's file; no operation, route, event kind or field.
There is no number to bump: the protocol ID moves with `crates/ipc/src`, the operation files and the route table.
Only the native Bridge sends them; Pocket's `apps/pocket/src/wire/hosted-sessions.ts` is generated, so its `TagKind` gains `design` and `artifact` by `cargo xtask verify-wire --write`.

| Where | Side | Carries |
| --- | --- | --- |
| `TagKind::Design` (`design`) on a `SessionTag` | Bridge sends, Fleet reads | `id` is `component/<name>` or `pattern/<name>`, `title` is the name, and `url` is a component's `file` from the repository's root; a pattern has none |
| `TagKind::Artifact` (`artifact`) on a `SessionTag` | Bridge sends, Fleet reads | `id` is `<job id>/<artifact id>`, split at the first slash since a page's id is a path, and `title` is the artifact's title |

Fleet adds a line of its own for each, after the lines for features.
A component: `The person tagged the design component "<title>" (file `<file>`): read it with `get_design_catalogue` (area `components`, match `<name>`).`
A pattern: `The person tagged the design pattern "<title>", which has no file of its own: read it with `get_design_catalogue` (area `patterns`, match `<name>`).`
An artifact: `The person tagged the <kind> "<title>" of the Job "<job title>": read it with `get_artifact` (job `<job>`, artifact `<artifact>`).`

**Fleet reads the kind and the Job's title.** The kind is `sketch` for an artifact id starting `sketch:`, `draft` for one starting `draft:`, and `page` for the rest.
The Job's title is looked up when the message is sent, and where Fleet does not know the Job the line says `the Job <job>`.
An `id` that is not `component/<name>` or `pattern/<name>`, one with the name empty, one with no slash and one with either half of an artifact id empty add no line; the person's words still say what they meant.
Neither kind enters the `The person named:` list, which holds Jobs, pull requests, issues, reports, branches and terminals.

The thread keeps the tag on his row.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream:** untouched.
