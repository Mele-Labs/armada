# The Workflows page: `get_workflow_steps`, `delete_workflow_copy`, `reset_workflow_copy` and the changes an agent drafts

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 27 Oct 2026. The System › Kit › Workflows page draws a workflow as its steps: the words, and what ends each.
**Three operations, and the changes an agent drafts (below), and one new field on `WorkflowCopy`.** The protocol ID moves with `crates/ipc/src`, `crates/ipc/operations/*.toml`, the route table and `classic-final:packages/protocol/src`, and there is no number to take.
Bridge's half is `classic-final:packages/protocol/src/setup.ts`, written by hand, field for field.

| Operation | Route | Side | Carries |
| --- | --- | --- | --- |
| `get_workflow_steps` | `GET /workflows/steps?workflow_id=&source=&manifest_id=` | Fleet answers | `WorkflowSteps`: the id, the place and `steps`, each a `StepReading`: `id`, `label`, `instructions?`, `ends_when?`, `ends_any?`, `passed_over_when?`, `warning?` |
| `delete_workflow_copy` | `POST /workflows/delete?manifest_id=` | Bridge sends `WorkflowCopy` (`workflow_id`, `source`, `file?`) | `WorkflowCopyDeleted`: the id, the place, the file and `runs_from?` |
| `reset_workflow_copy` | `POST /workflows/reset?manifest_id=` | Bridge sends `WorkflowCopy` | `WorkflowSaved`, since a reset is a save |

**A route of its own, and not fields on `get_workflow`.** That read is the file's text and not a tree, so what an editor sends back to `save_workflow` is the string it was given.
The steps are read from the parsed file and resolved against the repository's Checks as a Job would freeze them.
One a more specific place replaced is resolved on the read, since the catalogue never does.
`ends_when` and `passed_over_when` are `rail_ends`' reading of the rules the rail places a Job by, so the page does not restate them.
`ends_any`, since 28 Oct 2026, is every end of a step, in order, as the page says them, where any one of several ends it; left out where empty.
`warning`, since 20 Nov 2026, is what the editor warns of a step as written, and is left out where there is nothing to say: a step in the middle that nothing Fleet observes ends passes at once.
It warns and never refuses, so the definition loads; it is the only place the workflows page carries a warning.
Fleet kept the Jobs it nudged off a step until 5 Nov 2026 (`nudges?`, `mark_not_a_drift`); both are gone, and the `workflow_nudges` table is left unread.

**Refusals**, all 422 but the last:

| Code | Where |
| --- | --- |
| `fleet.no_such_workflow_definition` | `get_workflow_steps`, delete and reset, where that place holds none by that id; a definition that was left out is on `list_left_out_workflows` and is not here |
| `fleet.workflow_unfit` | `get_workflow_steps` of a replaced definition that names a Check this repository does not declare; reset, where Armada's does not fit here (nothing is written) |
| `fleet.workflow_is_armadas` | delete and reset with `source: armada` |
| `fleet.workflow_not_carried` | reset of a copy of an id Armada does not carry |
| `fleet.workflow_unwritable` (500) | delete, where a file cannot be removed |

**Make my copy needs no route.** `get_workflow` with `source=armada` reads Armada's text and `save_workflow` with `scope: kit` and `overwrite: false` writes it under the same id; 422 `fleet.workflow_exists` where Kit already holds one.
In the project's lanes the first change to one of Armada's makes the same copy, once, and the change is written to it; the column of steps keeps its row read-only.
It is checked against the Checks of the repository Armada's row was listed under, as every save is.

**Each copy is read and acted on under the Manifest Fleet listed it under**, the `manifest_id` on its `WorkflowSummary`, and not the pick's.
`list_workflows` answers every repository's whichever is picked.
With one picked Bridge keeps that repository's rows; on All it keeps Armada's and Kit's once and each repository's copies apart, and asks `list_left_out_workflows` of none.
The lanes on All are read for the picked copy's `manifest_id`.

**Delete and reset act on copies Fleet holds, or on one it left out by its file.** `WorkflowCopy.file`, Fleet's and Bridge's, is the file `list_left_out_workflows` names.
A copy that was left out for not fitting may declare no id Fleet can read, so it is found among those left out in that place by its file and not by its id.
A delete removes that one file.
A reset checks Armada's definition as a save does before it removes the file and writes Armada's in its place, so Armada not fitting here leaves what was there.
`workflow_id` is then Armada's id to reset to.
A `file` that is not left out in that place is 422 `fleet.no_such_workflow_definition`.
Fleet reads the three places again before answering, as `save_workflow` does. No store migration, no event.

**Agents.** The read is `Yes`, `get_workflow`'s terms; the three acts are `Bridge only`: they are the person's press.

**The event stream is untouched**, so this makes the unbounded sink neither better nor worse.

## The changes an agent drafts

Since 27 Oct 2026. He types a change, and an agent drafts the whole new definition.
He sees it beside what it was and approves it, dismisses it or sends it back with notes.
**Nothing saves without his Approve**, or, since 23.95, his Publish: a change he asked for also lands in his draft of the workflow, marked as the agent's ([protocol 23.95](protocol-23-95-a-workflow-edited-as-a-draft-and-published.md)).
Approve still saves the drafted definition at once, since the Electron Bridge uses it.

| Operation | Route | Side | Carries |
| --- | --- | --- | --- |
| `ask_workflow_change` | `POST /workflows/changes/ask?manifest_id=` | Bridge sends `AskWorkflowChange` (`workflow_id`, `source`, `project?`, `text`) | `WorkflowChange`, `drafting` |
| `propose_new_workflow` | `POST /workflows/changes/propose_new?manifest_id=` | A Job sends `ProposeNewWorkflow` (`workflow_id`, `definition`, `scope`) | `WorkflowChange`, `ready`, `origin` `new`, `before` empty |
| `propose_workflow_change` | `POST /workflows/changes/propose?manifest_id=` | A Job sends `ProposeWorkflowChange` (`workflow_id`, `source`, `definition`) | `WorkflowChange`, `ready`, `origin` `job`, `before` the file as it reads now |
| `keep_job_workflow` | `POST /sessions/copy/keep` | Bridge sends `KeepJobWorkflow` (`session_id`, `source?`) | `WorkflowChange`, `ready`, `origin` `job`, `after` the Job's own copy of its workflow (*A Job's own copy*, [protocol](../protocol.md)) |
| `keep_job_piece` | `POST /sessions/copy/keep_piece` | Bridge sends `KeepJobPiece` (`session_id`, `kind`, `id`) | `JobPieceProposed`: a rule or a lifecycle for Kit within the Job's repository, waiting on Approve on the Job's draft and listed by none of the operations below |
| `list_workflow_changes` | `GET /workflows/changes?workflow_id=&source=&project=&manifest_id=` | Fleet answers | `WorkflowChanges`: the open ones, oldest first |
| `approve_workflow_change` | `POST /workflows/changes/approve` | Bridge sends `WorkflowChangeRef` (`change`) | `WorkflowChangeApproved`: the `change` and the `saved` |
| `dismiss_workflow_change` | `POST /workflows/changes/dismiss` | Bridge sends `WorkflowChangeRef` | `WorkflowChange`, `dismissed` |
| `send_back_workflow_change` | `POST /workflows/changes/send_back` | Bridge sends `SendBackWorkflowChange` (`change`, `notes`) | `WorkflowChange`, `drafting` |
| `build_workflow_support` | `POST /workflows/changes/build` | Bridge sends `WorkflowChangeRef` | `WorkflowSupportBuilding`: `job_id` |
| `propose_workflow_to_armada` | `POST /workflows/propose` | Bridge sends `ProposeToArmada` (`workflow_id`, `definition`) | `ArmadaProposed`: `workflow_id`, `session_id`, `send_failed?` |

`WorkflowChange` is `id`, `workflow_id`, `source` (`repository`, `kit`, `project` or `armada`), `project?`, `step_id?`, `origin` (`{kind: asked, text}`, `{kind: drift, nudges}` on a change kept before 5 Nov 2026, `{kind: job}` or `{kind: new}`), `before`, `after?`, `state` (`drafting`, `ready`, `approved`, `dismissed`, `failed`, `cannot`), `reason?`, `missing?`, `before_steps?`, `after_steps?`, `after_name?`, `after_for_requests?`, `notes?`, `drafted?` (it landed in his draft) and `at`.
`ChangeStep` is `id`, `label`, `instructions?`, `ends_when?`, `ends_any?`, `passed_over_when?`, `about?`, `gate?` (absent for `none`), `asks_delivery?` and `delivers?`, each absent when empty or false.
`after_name` and `after_for_requests` are read off the drafted definition beside `after_steps`.
A step gated `you_approved` reads `ends_when` as `you approve`.
Fleet keeps it in `workflow_changes`; no event carries it.

**Drafting is one short model run and not a Job.** The call is the proposer's: its client, budget and `models.proposer`.
The input is the definition's text and his words (plus any notes and the draft he sent back); the output is the whole new definition.
`prompts.workflowChange` is the question, section 5h of the agent prompt contract.
**Fleet holds the answer to what a save holds it to**: `check_workflow_file`, the parse and resolve `save_workflow` uses, then the same `workflow_id`, then a difference from what it was made from, and for a change to one step a difference in that one step's `instructions` and nothing else (`WorkflowDef::differs_only_in_words_of`).
An answer that does not fit is asked for once more with the loader's sentence and the answer that did not fit.
After that the change is `failed` and `reason` is the last sentence.
An answer unchanged from the definition fails at once and is not asked for twice.

**A change Armada can't make is `cannot`, since 28 Oct 2026.** What ends a step and when one is passed over are read from its fields, never its words, and the question says so and lists what the fields can say.
Where the request needs something they cannot say, even in part, the agent answers `CAN'T` and one line per missing capability.
Fleet keeps those lines as `missing`, asks nothing again, and lists the change beside ready and failed ones; Dismiss settles it, and send back does not take it.
A `CAN'T` that names nothing leaves the change `failed`.

**Each side step by step.** On a `ready` change Fleet reads `before` and `after` through the rail, resolved against the repository as a Job would freeze them, into `before_steps` and `after_steps`, so a step the draft adds says what ends it; a `cannot` change carries `before_steps`.
A side whose text does not parse or resolve leaves its field absent, and Bridge reads the text.

**Build support** starts a Job on `armada`, as Propose to Armada does, titled `Build workflow support:` and the first missing line, and sends it a fixed brief: the workflow's id, the request and the missing lines as material, and the ask to build that support in Armada with tests and land it as a pull request.
The change is then dismissed. A brief that could not be sent is a line on the transcript, and the Job stands.

**A read the page polls while one is `drafting`, and no event.** The event stream is untouched, so this makes the unbounded sink neither better nor worse.
A change left drafting for longer than three proposer budgets is read as `failed`, since a Fleet that stopped mid-draft will never finish it; sending it back drafts it again.

**Approve writes `after` through `save_workflow`'s path with `overwrite`**, in the change's place and the repository it began under.
It is refused, and nothing is written, if the file no longer holds `before`: Fleet reads the three places again first.
He dismisses the draft and asks again.

Fleet no longer drafts a suggestion from nudges, on its own or on a press (`suggest_workflow_change` is gone, 5 Nov 2026).
**A change to one of Armada's own is accepted since 23.95** (`source: armada`), and lands in a draft that has no scope; the copy is made when the draft is published, at the scope he picks.
Approve refuses it, since Armada's is carried and there is no file to write.
The other ways to change one are Propose to Armada, Make my copy, or a first change in the lanes, which makes the copy.

**Propose to Armada** starts a Job on the repository Fleet serves as `armada`, the manifest id a retro's fix in Armada also looks for, with `start_session` and a brief that says to set the carried `.armada/workflows/` file for the id to the definition and land it as a pull request.
Nothing is written by Fleet.
Fleet holds no marker of which repository is Armada's, and a machine that serves it serves it under that id.

**Refusals**

| Code | Where |
| --- | --- |
| `fleet.workflow_is_armadas` (422) | approve of a change to Armada's own, which lands in a draft and is published |
| `fleet.no_such_workflow_definition` (422) | ask, where that place holds none |
| `fleet.workflow_change_empty` (422) | ask with blank words, send back with blank notes, propose with a blank definition |
| `fleet.workflow_change_no_agent` (422) | ask, send back, where no model could be asked |
| `fleet.workflow_armada_not_served` (422) | propose and build, where Fleet does not serve `armada` |
| `fleet.no_such_workflow_change` (404) | approve, dismiss, send back, build |
| `fleet.workflow_change_not_ready` (409) | approve of a change that is not `ready` |
| `fleet.workflow_changed_since` (409) | approve, the file no longer holds `before` |
| `fleet.workflow_change_settled` (409) | dismiss of an approved or dismissed change |
| `fleet.workflow_change_not_buildable` (409) | build of a change that is not `cannot` |
| `fleet.workflow_change_not_sendable` (409) | send back of a change that is drafting or settled |
| `fleet.workflow_unfit` (422) | approve, the checks refuse it now |
| `fleet.workflow_change_not_kept` (500) | the store would not answer |

**Agents.** `list_workflow_changes` is `Yes`, `get_workflow_steps`' terms. The seven acts are `Bridge only`: each spends a model run, writes a definition, or starts a Job, on his press.

## The switches: `features.workflows` and `workflows.off`

Since 29 Oct 2026. The page holds **Workflows for Jobs** at the top and a switch on each row.
**No operation, route or field is new.** Bridge reads both settings from the `get_settings` list it already holds and writes them with `save_settings`, the save every setting takes.

| Setting | Shape | Switch |
| --- | --- | --- |
| `features.workflows` | A boolean, on unless Fleet says off | Workflows for Jobs, the same setting as Settings › Features |
| `workflows.off` | A `Json` value, `{ "machine": ["<workflow id>"], "repositories": { "<manifest id>": ["<workflow id>"] } }` | A row's switch: in a repository's group, that repository's list; in Armada's and Yours, the machine's list on All and the picked repository's with one picked |

**The save is the whole value.** A row's press sends `workflows.off` with that one id added to or taken out of the list it concerns, and every other list as it was.
A repository whose last workflow is switched back on has no entry left, and a value that is absent, null or does not read is nothing off (`classic-final:apps/desktop/src/renderer/src/workflows-off.ts`).
**A workflow off on the machine is off in every repository**, so a row whose switch is a repository's says `Off on this machine` in place of a switch, and only the machine's switch turns it back on.

**Where it is edited.** Settings draws no row for `workflows.off`: a Json setting is never drawn by the generic form (`drawn` in `classic-final:packages/surfaces/settings/src/sections.ts`), and the Workflows section that holds nothing else is not offered.
This page is the one place it is edited.

**What reads it.** The start card's Workflow picker leaves out a workflow that is off for the machine or for the Job's repository, and keeps None.
Fleet's half, the proposer, `set_session_workflow` and the rail, is `crates/config/settings.toml`, *Workflows switched off*.
