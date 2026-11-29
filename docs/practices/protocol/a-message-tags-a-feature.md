# A message tags a feature: `TagKind::Feature`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 28 Nov 2026. `docs/concepts/feature-catalog.md`, *A feature tagged in a message*.
**Additive only**: one `TagKind`; no operation, route, event kind or field.
There is no number to bump: the protocol ID moves with `crates/ipc/src`, the operation files and the route table.
Only the native Bridge sends it; Pocket's `apps/pocket/src/wire/hosted-sessions.ts` is generated, so its `TagKind` gains `feature` by `cargo xtask verify-wire --write`.

| Where | Side | Carries |
| --- | --- | --- |
| `TagKind::Feature` (`feature`) on a `SessionTag` | Bridge sends, Fleet reads | `id` is `<project id>/<slug>`, as `get_feature_brief` takes the two, and `title` is the feature's title |

Fleet adds a line of its own for each, after the lines for requests.
`The person tagged the feature "<title>": read its page with `get_feature_brief` (project `<project>`, feature `<slug>`).`
An `id` with no slash, or a slash that leaves either half empty, adds no line; the person's words still say what they meant.
The feature stays out of the `The person named:` list, which holds Jobs, pull requests, issues, reports, branches and terminals.

The thread keeps the tag on his row.
**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream:** untouched.
