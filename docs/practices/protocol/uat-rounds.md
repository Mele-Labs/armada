# UAT rounds: `start_uat_round`, `get_uat_round`, `list_uat_rounds`, `trim_round_case`, `start_uat_session`, `record_case_result`, `waive_round_case` and `sign_off_uat_round`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 30 Nov 2026. armada-90r5.3; the test cases a round runs are [A feature's test cases](a-features-test-cases.md).
**Additive only**: eight operations and routes, and their types; no event kind and no field on an existing type.
There is no number to bump: the protocol ID moves with `crates/ipc/src`, the operation files and the route table.
No Bridge draws them yet.

| Where | Side | Carries |
| --- | --- | --- |
| `start_uat_round`, `POST /features/uat_rounds/start` | Bridge or a Job sends `StartUatRound`, Fleet answers `UatRound` | One of `feature` (a slug) and `sub_project` (an id), `release`, `expected_version`, `environment`, and `repository`, `project` and `session_id` where needed |
| `get_uat_round`, `GET /features/uat_round?round=` | Bridge or a Job asks, Fleet answers `UatRound` | One round, whole |
| `list_uat_rounds`, `GET /features/uat_rounds?project=&feature=&sub_project=` | Bridge or a Job asks, Fleet answers `UatRounds` | A project's rounds, or one suite's, newest first |
| `trim_round_case`, `POST /features/uat_rounds/trim` | Bridge or a Job sends `TrimRoundCase`, Fleet answers `UatRound` | `round`, `case` and `trimmed`, false to put it back |
| `start_uat_session`, `POST /features/uat_rounds/session` | Bridge or a Job sends `StartUatSession`, Fleet answers `UatSessionStarted` | `round`. The answer: the `RoundSession`, whose `session` is the new Job |
| `record_case_result`, `POST /features/uat_rounds/result` | A session Job sends `RecordCaseResult`, Fleet answers `UatRound` | `round`, `case`, `result`, `note` and `steps`, each a `StepEvidence` |
| `waive_round_case`, `POST /features/uat_rounds/waive` | Bridge sends `WaiveRoundCase`, Fleet answers `UatRound` | `round`, `case` and `reason` |
| `sign_off_uat_round`, `POST /features/uat_rounds/sign_off` | Bridge sends `SignOffUatRound`, Fleet answers `UatRound` | `round` |

**The types.** A `UatRound` is `id`, `project`, `feature` or `sub_project`, `release`, `expected_version`, `repository`, `environment`, `started_at`, `started_by`, `cases`, `sessions`, `changes` and `signed_off_at`.
A `RoundCase` is `case`, `number`, `feature`, `title`, `version` (the one the round pinned), `trimmed`, `latest` and `waiver`.
A `CaseRun` is `session`, `result` (`passed`, `failed` or `blocked`), `note`, `steps` and `at`.
A `StepEvidence` is `step`, `checked_by`, `checked`, `result` and `artefact`, one of `screenshot`, `log`, `request` and `command`.
A `RoundSession` is `session`, `kind` (`full` or `retest`), `cases` and `started_at`.
`changes` stays empty until a session records a change to the environment.

**The rules.** Fleet reads the round from its store, applies one of `fleet::uat_rounds`' rules, and keeps what changed.
A round pins each case of the suite at the newest version he confirmed, and leaves out a case he has confirmed none of.
A sub project's suite is its own cases and those of each feature its Jobs touched.
An environment is read from both Requests files, and one marked `production` starts no round.
The first session runs every case not trimmed; each after it, a retest, runs only the cases still failed, blocked or not yet run.
**One session runs at a time**: a start is refused while the newest session's Job has not ended.
Only the newest session keeps results, and only for its own cases; every run is kept, and a case's `latest` is its newest.
Sign-off waits until every case not trimmed passed or is waived, and **a signed-off round is frozen**.

**A session is a Job.** `start_uat_session` starts a Job in the round's project and repository on the `uat` workflow, which carries no code and so leases no slot.
Its first message names the round, the release, the expected version, the environment and the repository, says whether it is the full run or a retest, and gives each case's steps and expected result at the pinned version.
A Job that calls it is the new Job's parent.

**Who calls what.** Every act but the waiver and the sign-off is offered to a Job, placed by its connection; `start_uat_round`, `trim_round_case` and `start_uat_session` on his words.
`waive_round_case` and `sign_off_uat_round` are his alone, `agent_access` `Bridge only`: a 403 `api.the_persons_own` from inside a Job at the door, and Fleet answers 422 `fleet.uat_round_his` to any call a connection places.

**The refusals.** 404 `fleet.uat_round_unknown`.
409 `fleet.uat_round_signed_off` and `fleet.uat_session_live`.
422 `fleet.uat_environment`, `fleet.uat_no_cases`, `fleet.uat_round_repository`, `fleet.uat_round_blank`, `fleet.uat_case_unknown`, `fleet.uat_session_not_running`, `fleet.uat_case_not_in_session`, `fleet.uat_no_evidence`, `fleet.uat_nothing_to_run`, `fleet.uat_not_ready`, `fleet.uat_case_passed`, `fleet.uat_no_reason` and `fleet.uat_round_his`.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event: a read after an act carries the round.
