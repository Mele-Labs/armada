# An agent lists features in a line each

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

`list_features` through the agent's door answered 65,755 bytes for armada's 95 features, past the door's 64 KiB cap, so an agent read a cut list (armada-7oxr).
The commit refusal tells a Job to pick a `Feature:` slug from that list.
**Additive only**: one query parameter and three types.
No operation is added, and the protocol ID moves with the wire files.
Bridge sends no `view` and is answered the library it was.

| Where | Carries | Notes |
| --- | --- | --- |
| `list_features` (`GET /features?project=&view=`) | `view` is `full` (absent) or `summary` | `full` is `FeatureLibrary`, as before. `summary` is `FeatureCatalog` |
| `FeatureCatalog` | `project`, `areas`: each `CatalogArea` is `slug`, `title` and `features` | No `librarian` |
| `CatalogFeature` | `slug`, `title`, `summary`, `state`, `planned` where set | No `health`, `jobs_now`, `stale_since`, `retire` or `cover`: `get_feature_page` reads one feature whole |
| The agent's door, `list_features` | Asks for `view=summary` | `view` is not among the tool's parameters, so an agent cannot ask for the wide row |

**A row that does not grow.** Health reasons and live Jobs are what made a row long, and they grow with the project's activity, not its feature count.
A catalog row is a slug, a title and a line, so the answer grows with the count alone.
`crates/ipc/src/tests/features.rs` holds the bound: a library past the cap gives a catalog under a third of it.
The door forces the view, as it does for [`list_sessions`](an-agent-lists-jobs-in-a-line-each.md), so Bridge's list is unchanged.
