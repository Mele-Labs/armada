# A thread on several lines

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 4 Dec 2026. `docs/concepts/pull-review.md`, *A review*.
**Additive only**: one optional field on a thread the forge holds.
The protocol ID moves with `crates/ipc/src`, and there is no number to take.

| Where | Side | Change |
| --- | --- | --- |
| `PullReviewThread.start_line?` | Fleet writes, Bridge reads | The first line of a thread on a range of lines on `side`, before `line`. Left out on one line, and wherever `line` is left out, as on an outdated thread |

**The forge's `startLine` is read on both paths.** The threads are one GraphQL read through `gh` and through the API, and both fold `startLine` the same way: kept only where it is before `line`, so a range of one line is that line.
`ReviewThreadFacts` in `adapter-traits` carries `start_line` from the adapter to Fleet.

**Bridge draws the range.** A thread on Files outlines its lines, `start_line` to `line`, and says them on its card.
A Bridge built before this reads a thread as on its last line alone, as it did.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves. Nothing here touches the four `/v0/` routes.
