# A plan's headline and its stops: `headline`, `you_see`, `look`, `preview` and `rounds`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 30 Nov 2026. The plan card leads with one sentence and one line of what the person will see, then a track of steps with his stops between them.
Each stop opens to a line saying what he will look at, and a preview stop shows how many times the Job offered its branch.
**Additive only**: eight fields, each serde default and left out when absent, blank or zero. No operation, route, event kind or error code is new.

| Where | Side | Carries |
| --- | --- | --- |
| `RecordPlan.headline` | The agent sends, Fleet reads | One sentence, trimmed, at most 90 characters, on one line. Blank reads as absent |
| `RecordPlan.you_see` | The agent sends, Fleet reads | One line of what he will see change, trimmed, at most 120 characters, on one line. Blank reads as absent |
| `RecordPlan.summary` | The agent sends, Fleet reads | Unchanged, and now needed only where there is no `headline`. A plan with neither is 422 `fleet.plan_refused` |
| `PlanGroupInput.look`, `SessionPlanGroup.look` | The agent sends, Fleet reads and writes, Bridge reads | One line of what he will look at when the group stops for him, at most 160 characters |
| `PlanGroupInput.preview`, `SessionPlanGroup.preview` | The agent sends, Fleet reads and writes, Bridge reads | The group's `you_approved` gate is the Ready to try preview, not an Approve item. Refused on a group with any other gate |
| `SessionPlan.headline`, `SessionPlan.you_see` | Fleet writes, Bridge reads | As the agent wrote them. Absent for a plan kept before them |
| `SessionPlanGroup.rounds` | Fleet writes, Bridge reads | How many offers for the preview the Job made while this group was the first open one in plan order. Only on a group with `preview` |

**Rounds are counted, not derived.**
`preview_offered` keeps one row a branch, replaced by each new offer, so the offers carry no history to compare against a gate's time.
Fleet adds one to the group's `rounds` when an `offer_preview` is accepted, on the first group in plan order whose gate is open, and only if that group is a `preview` group.
A new version of the plan carries the count to the group it matches, and a group that is not a `preview` group reads 0.

**Skew.** The wire surface changed, so the protocol ID moves and a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**A store from before** reads every plan with the new fields absent: the columns are new and additive.
