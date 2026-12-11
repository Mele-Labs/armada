# The review tools a rule runs on a pull request: `mark_check_finding`, the `pr_checks` row and `review_checks`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 30 Nov 2026, the triggers, blocking, disputes, the owner's acts, the cap and the leftovers card since 2 Dec 2026, and `off` and `others` since 3 Dec 2026. `docs/concepts/pull-review.md`, *Agent runs*.
**Additive only**: one operation, one route, one thread row kind, one notice and the types they carry, then new fields and variants that all read as absent from what was kept.
The protocol ID moves with `crates/ipc/src`, the operation file and the route table, and there is no number to take.
The act itself, `run_review_tools`, is the rule's and was added with the rule files; this page is what Fleet does when it is done.

| Where | Side | Change |
| --- | --- | --- |
| `mark_check_finding` (`POST /sessions/check_findings`, `agent_access = "Yes"`) | An agent writes | `MarkCheckFinding` `{ session_id?, number, finding, fixed?, for_owner, disputed, why? }`, with exactly one of `fixed` (a commit), `for_owner` (`true`) and `disputed` (`true`). A dispute's reason is `why`, which it requires. `session_id` is read only where the connection places no hosted session. Answers `CheckFindingMarked` `{ number, finding, mark }` |
| `SessionRow::PrChecks` (`kind` `pr_checks`) | Fleet writes, Bridge reads | `{ id, at, number, head, state, tools[] }`, one row for each set, `state` `running`, `finished` or `held_at_cap`. `finished` is every tool `done` or `failed`, and does not wait on the Job. `held_at_cap` is a run that would pass the rule's `cap_cents`, waiting for the owner |
| `PrCheckTool` | Fleet writes, Bridge reads | `{ id, name, state, blocking?, failed?, findings[] }`. `state` is `running`, `done` or `failed`; `blocking` is `true` where the rule sets the tool blocking and is left out where it is advisory; `failed` is Fleet's reason, and `findings` is left out while the tool runs, where it found nothing and where it failed |
| `PrCheckFinding` | Fleet writes, Bridge reads | `{ id, text, place?, mark, why?, blocking? }`. `id` is the tool's id, a hyphen and the finding's place in the tool's list from 1, so `risks-1`. `text` is the finding's title, `place` is a `ReviewPlace`, `why` is the sentence the Job gave with its mark, and `blocking` is its tool's |
| `FindingMark` | Fleet writes, Bridge reads | Tagged by `kind`: `fixed` with `commit`, `for_owner`, `unmarked`, `disputed`, `waived` with `reason`, or `sent_back`. **`unmarked` is what nobody has said**, and Bridge draws it as for the owner. The Job writes `fixed`, `for_owner` and `disputed`; the owner's acts write `waived` and `sent_back` |
| `ready_for_checks` (`POST /sessions/checks_ready`, `agent_access = "Yes"`) | An agent writes | `ReadyForChecks` `{ session_id? }`: the Job says its pull request is ready, which runs the tools whose `on` holds `ready` on the newest pull request it holds. Answers `ChecksStarted` |
| `ChecksStarted` | Fleet writes | `{ number, head?, tools[], refused[] }`: the tools started, or answered from a result kept for the head, and each that would not start with Fleet's reason |
| `waive_check_finding` (`POST /review_checks/waive`, Bridge only) | Bridge writes | `WaiveCheckFinding` `{ repository, number, finding, reason }`. The finding is `waived` with his `reason` |
| `send_back_check_finding` (`POST /review_checks/send_back`, Bridge only) | Bridge writes | `SendBackCheckFinding` `{ repository, number, finding }`. The finding is `sent_back`, and the Job is told and has one more round for it |
| `rule_on_dispute` (`POST /review_checks/dispute`, Bridge only) | Bridge writes | `RuleOnDispute` `{ repository, number, finding, agree }`. `agree` makes it `waived`, with the Job's `why` as the `reason`; not agreeing makes it `sent_back` |
| `dismiss_check_finding` (`POST /review_checks/dismiss`, Bridge only) | Bridge writes | `DismissCheckFinding` `{ repository, number, finding }`. The finding leaves the card while its set stands, kept in `check_finding_dismissals` by set, and its mark is unchanged. The Job is not told, and a blocking finding holds the merge as before. Dismissing the card's item (`dismiss_waiting`) dismisses each finding on it. Answers the `DismissCheckFinding` |
| `release_check_cap` (`POST /review_checks/release_cap`, Bridge only) | Bridge writes | `ReleaseCheckCap` `{ repository, number }`: the runs held past the pull request's cap go on, and so does any the rule starts until the next push. Answers `ChecksStarted` |
| `CheckLeftovers` | Fleet writes, Bridge reads | The card in Needs you for one pull request, a `WaitingItem` of source `check_leftovers` with id `check_leftovers:<repository>#<number>` that carries it as `check_leftovers`: `{ repository, number, title, findings[], fixed, merge_held?, held_at_cap?, cap_cents? }`. `fixed` counts the findings the Job fixed in its round, `merge_held` is `true` while a blocking finding is open, and `held_at_cap` while runs wait past the cap, when the card is raised with no finding too. `cap_cents` is the rule's cap, absent where it names none |
| `CheckLeftover` | Fleet writes, Bridge reads | One finding on the card: `{ id, tool, blocking?, place?, title, detail, mark, why?, lines? }`. `tool` is the tool's name, `detail` a sentence or two, or Fleet's reason for a tool that failed to run, `why` the Job's sentence, which for `disputed` is its reason, and `lines` up to 12 of the lines `place` names from its start, read from the repository at the head its tool ran on, absent where they would not read |
| `run_asked_checks` (`POST /review_checks/run_asked`, Bridge only) | Bridge writes | `RunAskedChecks` `{ repository, number, tools[] }`: the Ask me checks named start now, counted toward the cap, and every other check of the ask is skipped in the same act. Answers `CheckAskAnswered` |
| `skip_asked_checks` (`POST /review_checks/skip_asked`, Bridge only) | Bridge writes | `SkipAskedChecks` `{ repository, number, tools? }`: the checks named are skipped, every one where `tools` is absent, and the ask shrinks or goes. Answers `CheckAskAnswered` |
| `CheckAskAnswered` | Fleet writes | `{ number, head?, started[], skipped[], refused[] }`: the checks started at `head`, the ids skipped, and each that would not start or was not asked, with Fleet's reason |
| `CheckAsk` | Fleet writes, Bridge reads | The ask in Needs you for one pull request whose Ask me checks matched a moment, a `WaitingItem` of source `check_ask` with id `check_ask:<repository>#<number>` that carries it as `check_ask`: `{ repository, number, title, checks[], merge_held? }`. One a pull request: another moment adds its checks to it, each once. `merge_held` is `true` while a blocking check waits, which holds the merge and `all_done` |
| `AskedCheck` | Fleet writes, Bridge reads | One check waiting: `{ id, name, model, scope?, blocking? }`. `model` is its file's own or the project's review model, and `scope` the rule's `only`, absent where it narrows nothing |
| `RuleAct::RunReviewTools` | Bridge writes, Fleet reads | `{ tools[], cap_cents? }`. `cap_cents` is the most one pull request's runs may cost, and absent is no cap |
| `RuleReviewTool` | Bridge writes, Fleet reads | `{ id, only?, on, blocking?, off?, ask? }`. `on` is a list of `ReviewTrigger`, `opened`, `push`, `ready` or `others`, and absent reads as `["opened"]`, so a rule saved before triggers runs as it did; an empty list runs the tool only by hand. `others` runs nothing: it offers the tool on a pull request no Job opened, as `review_on_new_pr` did ([Projects](projects.md), *Review on a new pull request*), and holds nothing. `blocking` absent is advisory. `off` is `true` for a tool kept with its settings that Fleet never runs, at any moment or in a fix round's re-run, and is left out where it runs. `ask` is `true` for Ask me, a tool that waits on the pull request's `CheckAsk` where a moment matches, and is left out for Auto. Scope stays `only.paths` |
| `ReviewTool` | Fleet writes, Bridge reads | `model?`: the model the tool file's front matter names, which its runs use. Absent runs it on the project's review model |

**Where the reason travels.** A dispute's reason is the finding's `why`, the Job's own sentence, as every mark of the Job's already carried one.
A waive's reason is the owner's, so it rides in the mark, `waived` with `reason`, as `fixed` carries its commit, and a waive with no reason cannot be spelled.
A finding that was disputed and then waived keeps both.

**The owner's acts name the repository.** A finding id is unique within one pull request only, and Bridge acts from no session, so each act names `repository` (`owner/name`, as the forge names it) and `number` beside `finding`.
Where the forge gave the repository no name, the card names it by its manifest id, and the acts take either, so Bridge passes back what the card says.
A tool that failed to run is left on the card under the tool's own id, and the acts take that id for its failure.

**The cap counts every run kept for the pull request**, the ones the owner pressed by hand included, by the cost each recorded.
At or past `cap_cents`, a tool the rule would start is kept in its set with no run (`check_set_held`), the set is `held_at_cap`, and the card says so; a result kept for the head is no run and still answers.
**A release lasts until the next push**: Fleet keeps the head the forge says when the owner lets the runs go (`check_cap_releases`), starts every held tool, and starts any the rule asks for at that head whatever the spend.
A push moves the head, so the next run past the cap is held again.
Both tables are migration `20261203T0120Z-check_sets.cap.sql`, new tables only.
| `Notice::ReviewChecks` (`review_checks`) | Fleet sends | The one word to the Job when the last tool of a set ends. A notice about code delivery, so a Job on a workflow that carries no code is sent none |

**Refusals.**

| Code | When |
| --- | --- |
| 422 `fleet.check_finding_refused` | A pull request the job has no set on; a finding id the set does not have; not exactly one of `fixed`, `for_owner` and `disputed`; a `disputed` with no `why`; a `fixed` that is not at least seven hexadecimal characters; a `why` that is blank or past 280 characters; a `fixed` that is not on the pull request's branch as the forge lists its commits. Nothing is kept |
| 409 `fleet.check_set_running` | A tool of the set is still queued or reading. The Job is told when the last ends |
| 422 `fleet.checks_not_started` | `ready_for_checks` from a Job that holds no pull request, or whose repository is not served. Nothing starts |
| 409 `fleet.merge_held_by_checks` | Armada's merge, auto-merge, or a rule's merge write on a pull request its review tools hold. The message names the pull request and the finding, or the tool that failed to run |
| 409 `fleet.done_held_by_checks` | `all_done` from a Job whose review tools hold one of its pull requests, named with the finding. Nothing is given back or kept |
| 422 `fleet.check_act_refused` | An owner's act naming a repository Fleet does not serve, a finding no set of the pull request has, or one whose tool is still going; a waive whose reason is blank or past 280 characters; `rule_on_dispute` on a finding the Job did not dispute. Nothing is kept |

**A set is the tools one act started on one head.** Each tool runs at the moments its `on` names: the pull request opened, a push that touches its `only.paths`, or the Job's `ready_for_checks`.
Each picked tool whose narrowing admits the Job starts as `start_review_run` starts it, at the head the forge says, and a run kept for that head is answered as it stands and not spent again.
Narrowing reads the Job's workflow, the files the pull request changes and the features those files belong to in the library of the Job's project.
A rule that names no tool the narrowing admits starts nothing and keeps no set.
A rule is only run where the owner saved one, and there is no fallback.

**A tool the owner starts by hand joins the set.** `start_review_run` of a tool, with no range, keeps the tool in the set of each live Job that holds the pull request, at the head the run reads and before the run can end.
A set already told is opened again while the run is going, so the Job is told once more when it ends, with every tool of the set.
A run kept for the head that answers at once tells a Job only if it was never told, and a pull request no live Job holds keeps no set.
The rule's own starts keep their set as before.

**The Job is told once.** `told_at` on the set is claimed in the store before the word is sent, so two runs ending together tell the Job once.
A word nobody heard, as when the Job is muted or waiting for a slot, gives the claim back and the next Fleet start tells it.
The word lists each tool's findings with their ids, places and a sentence of detail, names a tool that failed with Fleet's reason, and says what to do with them: fix the clear ones, commit and push, and mark each with the commit; bring the rest to the owner and mark each for him.
It is sent even where no tool found anything, and then says there is no finding to mark.

**The Job has one round.** The round ends once every finding of the told set is marked and, where one is marked `fixed`, the pull request's head has moved past the set's.
Fleet then runs again, at the new head, each tool that found something whose scope the push touched, whatever its `on`, and each tool set on `push` whose scope it touched.
That re-run is a set of its own, told to nobody, and there is no second round: a push while the round is open is the round's, and a later push runs only the tools set on `push`.
A set with no finding ends its round as soon as the Job is told.

**What stands is each tool's newest ended run**, across the Job's sets on the pull request: a re-run that comes back clean clears every finding its tool had, and one that does not stands with what it found, unmarked.
Once the round and any re-run have ended, Fleet raises the card of what stands, if anything does: a finding not `waived`, or a tool that failed to run and was not waived.
A round that leaves nothing raises no card, and the card is replaced each time a finding moves and taken down when nothing is left.
The cards are kept in `check_cards` (migration `20261203T0110Z-check_sets.rounds.sql`, which also adds `rerun` and `round_ended_at` to `check_sets` and `reason` and `sent_back_at` to `check_set_marks`, every column defaulted).

**The owner's acts.** A waive keeps his reason in the mark.
A send back tells the Job, in a `review_checks` notice that names the finding, that it has one more round for it; once the Job marks it again, and has pushed where it marks it fixed, its tool runs again once at the new head.

**Fleet reads what it is told.** A `fixed` commit must be one the forge lists on the pull request, or its head, which Fleet reads when the mark is made.
A mark is never made against findings still coming, and a second mark replaces the first.
The row is replaced by id each time a tool moves and each time a mark is kept, and the Job is published again.

**An open blocking finding holds the merge.** Armada does not land a pull request while a finding with `blocking` is open, and the Job cannot call `all_done` past one.
A finding is open while it is `unmarked`, `for_owner`, `disputed`, `sent_back` or `fixed`, and a clean re-run or `waived` clears it: a fix is taken as done only when its tool says so.
A blocking tool that failed to run holds too, until it runs again or the owner waives it.
The hold is read from every Job's sets on the pull request, each tool where its newest run ended, and refuses `merge_pull_request_by_number`, `enable_auto_merge` and a rule's `merge` or `auto_merge` act.
Auto-merge the forge was already asked for is not taken back.

**A Fleet that stopped mid-set finishes it.** The store keeps each set (`check_sets`, `check_set_tools` and `check_set_marks`, migration `20261130T0300Z-check_sets.kept.sql`, new tables and nothing altered).
At start Fleet ends the runs of each untold set that nothing holds, draws the set, and tells the Job if every tool has ended.

**Every new field reads from what was kept.** `on` absent is `["opened"]`, `blocking`, `off` and `disputed` absent are `false`, and `cap_cents`, `model` and `merge_held` absent are none, so rule files, rows and marks written before this read as they did.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
A Bridge that does not know `pr_checks` meets a row kind it cannot read, which is the skew refusing before it can.

**The event stream.** Untouched: the row is a `SessionRow` event and the notice is a thread message, both as every row and notice is.
The push trigger adds runs and so rows, a few small events for each push to a Job's pull request, which leaves the unbounded sink no better and slightly busier.
