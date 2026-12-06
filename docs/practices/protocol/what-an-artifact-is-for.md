# What an artifact is for: `for_line` and `ArtifactFor`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 13 Nov 2026. A sketch, a draft or a page says what it is for in one sentence, with links. `docs/concepts/artifact.md`, *The For line*.
**Additive only**: two optional fields on two agent bodies and one optional field on four served shapes. No route, event kind or error kind is new; `fleet.draft_refused` is a new 422 code.
Bridge's half is `classic-final:packages/protocol/src/job-artifacts.ts`, written by hand. The Electron Bridge does not read it.

| Where | Side | Carries |
| --- | --- | --- |
| `ShowSketch.for?`, `ProposeDraft.for?` | Agent writes | One sentence, at most 200 characters. Over that is 422 `fleet.sketch_refused` or `fleet.draft_refused`, naming the limit |
| `ShowSketch.links?`, `ProposeDraft.links?` | Agent writes | `ForLink[]`: `label`, `url`. At most 2, each `http://` or `https://`; else 422 naming the link. One whose address is not a pull request's or an issue's is dropped |
| `JobArtifact.for_line?` | Fleet writes, Bridge reads | `ArtifactFor` of the newest revision |
| `ThreadSketch.for_line?` | Fleet writes, Bridge reads | On the latest card of the title only, as `asked` and `settled` are |
| `ThreadDocument.for_line?` | Fleet writes, Bridge reads | The page's, read off its head |
| `SessionRow::Draft.for_line?` | Fleet writes, Bridge reads | The draft's, kept with the row |

**`ArtifactFor`** is `text?` and `links`, at most 2: the plan, then pull requests, then issues. **`ArtifactLink`** is `kind`, `label` and `target`.
`kind` is `link` (the agent's address of a pull request or an issue), `plan_step` (the Job's plan, target `plan`) or `pull_request` (`#<n>`).
Since 3 Dec 2026 Fleet writes no `task`, and `plan_step` no longer names a group; a revision kept before holds a task's or a group's id.

**Kept in the artifact's `detail` under `for`**, as JSON text, so it rides in `SessionRecord.attachments` as any detail key does.
Sketches, pages and drafts rewrite their detail whole on a new revision, so each revision has its own, and the attachment history keeps the earlier ones.

**A page is read, not refused.** Its `<meta name="armada-for">` and `<link rel="armada-for">` tags are read where its title is, a link that is not `http(s)`, not to a pull request or an issue, or past the second is dropped, and the Job is told which in the `document_sketch` notice.

**Fleet's links** are read from the Job's plan (one link where it holds one) and its `pr` attachments not given back and not merged or closed.

**The event stream.** No event kind is new and no publish is added: the line rides on the writes that already publish. The unmeasured sink risk is no worse.

**Skew.** The wire surface changes, so the protocol ID moves and a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
