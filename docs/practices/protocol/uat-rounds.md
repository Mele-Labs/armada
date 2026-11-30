# UAT rounds: `start_uat_round`, `get_uat_round`, `list_uat_rounds`, `trim_round_case`, `start_uat_session`, `record_case_result`, `waive_round_case`, `sign_off_uat_round`, `set_up_uat_round`, `run_allowed_command` and `record_environment_change`

**Part of:** [Protocol: the Fleet/Bridge seam](../protocol.md).

Since 30 Nov 2026. armada-90r5.3; the test cases a round runs are [A feature's test cases](a-features-test-cases.md).
**Additive only**: eleven operations and routes, and their types; no event kind.
The second part added `UatRound.set_up`, `EnvironmentChange.id`, `WaitingSource::UatCommand` and `UatWrite`, and `Notice::UatAsks`.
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
| `set_up_uat_round`, `POST /features/uat_rounds/set_up` | Bridge or a session Job sends `SetUpUatRound`, Fleet answers `UatSetUp` | `round`. The answer: `at`, `session` and `checks` |
| `run_allowed_command`, `POST /features/uat_rounds/command` | The newest session Job sends `RunAllowedCommand`, Fleet answers `UatAsked` | `name`. The answer: `round`, `item` and `said` |
| `record_environment_change`, `POST /features/uat_rounds/change` | A session Job sends `RecordEnvironmentChange`, Fleet answers `UatRound` | `round`, `put_back`, and `change` or `what` |

**The types.** A `UatRound` is `id`, `project`, `feature` or `sub_project`, `release`, `expected_version`, `repository`, `environment`, `started_at`, `started_by`, `cases`, `sessions`, `changes`, `set_up` and `signed_off_at`.
A `RoundCase` is `case`, `number`, `feature`, `title`, `version` (the one the round pinned), `trimmed`, `latest` and `waiver`.
A `CaseRun` is `session`, `result` (`passed`, `failed` or `blocked`), `note`, `steps` and `at`.
A `StepEvidence` is `step`, `checked_by`, `checked`, `result` and `artefact`, one of `screenshot`, `log`, `request` and `command`.
A `RoundSession` is `session`, `kind` (`full` or `retest`), `cases` and `started_at`.
An `EnvironmentChange` is `id`, `session`, `what`, `ran` (the allowed command or saved request Fleet ran), `put_back` and `at`.
A `UatSetUp` is `at`, `session` and `checks`; a `SetUpCheck` is `part` (`site`, `version`, `log`, `command` or `account`), `name`, `outcome` (`ready`, `not_ready` or `waiting`), `said` and, for an account, `sign_in`, whose `standing` is `signed_in` with its `profile`, `by_hand` or `yours` with its `why`, as `account_signed_in` answered it; with no session live, `yours`.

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

**Set up only reads**: Armada never deploys.
Each site is sent a `GET` as `send_request` sends one; any HTTP status is an answer, and a failure to connect is not.
Each version is read from its address and `pick`, or from its command's first line, and compared, trimmed, with `expected_version`.
The log source must give a recent line, and each allowed command's first word must be a command the login shell finds, or a file; it is never run.
A version or log command runs only once he allowed the environment's commands, the Allow its command secrets ask; until then its check is `waiting` and the ask is raised as a send raises it.
Each account's standing comes from the sign-in seam armada-90r5.4 fills; until then it is `yours`.

**Asked first.** Only the newest live session of a round not signed off asks, on its own Needs you.
`run_allowed_command` raises a `uat_command` item, *Run reset-db against staging?*; Allow runs it once in his login shell, logs it, and tells the Job what it printed.
A request that writes to the round's environment, from that session, is a 409 `fleet.uat_write_unallowed` until he allows it for the session (a `uat_write` item); a saved request is its own key, a request of the Job's own its method and address as written.
Every write sent is logged as a change, and the session says how each change was put back with `record_environment_change`.

**Who calls what.** Every act but the waiver and the sign-off is offered to a Job, placed by its connection; `start_uat_round`, `trim_round_case` and `start_uat_session` on his words.
`waive_round_case` and `sign_off_uat_round` are his alone, `agent_access` `Bridge only`: a 403 `api.the_persons_own` from inside a Job at the door, and Fleet answers 422 `fleet.uat_round_his` to any call a connection places.

**The refusals.** 404 `fleet.uat_round_unknown`.
409 `fleet.uat_round_signed_off`, `fleet.uat_session_live` and, on a send, `fleet.uat_write_unallowed`.
422 `fleet.uat_command_unknown`, `fleet.uat_change_unknown`, `fleet.uat_no_put_back`, `fleet.uat_no_change`, `fleet.uat_environment`, `fleet.uat_no_cases`, `fleet.uat_round_repository`, `fleet.uat_round_blank`, `fleet.uat_case_unknown`, `fleet.uat_session_not_running`, `fleet.uat_case_not_in_session`, `fleet.uat_no_evidence`, `fleet.uat_nothing_to_run`, `fleet.uat_not_ready`, `fleet.uat_case_passed`, `fleet.uat_no_reason` and `fleet.uat_round_his`.

**Skew.** The IDs differ, so a Bridge and a Fleet either side of this change refuse one another and the lifeboat serves.
**The event stream.** No new event: a read after an act carries the round.
