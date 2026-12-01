# UAT rounds

**What it is:** A round runs one suite of test cases toward a release against one environment, in sessions that are Jobs on the `uat` workflow, keeping evidence for every step until the person signs it off.

---

**Kind:** Concept.

Since 30 Nov 2026, armada-90r5.3.
The design the owner approved is the UAT sessions page of 29 Nov 2026; its *What you decided* table holds his rulings.
The wire is `docs/practices/protocol/uat-rounds.md`. The rules over a round are `crates/fleet-feature-library/src/uat_rounds.rs`, and the claim is `crates/acceptance/tests/uat_rounds.rs`.
Test cases are `feature-catalog.md`, *Test cases*; environments are `requests.md`, *What a round reaches*.

## A round

> **Rule.** A round runs each case at the version he confirmed when it started, and never one he has not confirmed.
> Why: a result is against the words he read, so a case edited during a round cannot change what passed.

A round names its suite, a release, the version the release is expected to run, and an environment.

| Part | What it holds |
|---|---|
| Suite | A feature's cases, or a sub project's: its own cases and those of each feature its Jobs touched |
| Release and expected version | Such as `0.9` and `0.9.0`; Set up checks each site runs the version |
| Environment | One of the repository's Requests environments, by name. **A production one is refused** |
| Cases | Each pinned at its newest confirmed version. A case with none confirmed is left out |

Pre-flight may trim a case out of the round before it runs.
A case that has run stays in the round: a failure is waived by him, never trimmed away.

## Sessions

> **Rule.** A session is a Job on the `uat` workflow, and a round has one live session at a time.
> Why: the workflow carries no code, so the Job takes no branch, slot or pull request, and one live session keeps one writer of the round's results.

The first session runs every case not trimmed.
Each after it is a retest, and runs only the cases still failed, blocked or never run.
The Job's first message names the round, the environment, the release and each case it runs, at the pinned version's steps and expected result.
Only the round's newest session keeps results, and only for its own cases.

## Results and evidence

> **Rule.** Every step keeps its evidence in one format: the step, how it was checked, what was looked at, how it came out, and what it left.
> Why: a reviewer, a retest and the round's report read the same record, whoever ran the case.

| A step checked by | Leaves |
|---|---|
| The screen | A screenshot, kept on this Mac with the session |
| A log | The matching lines, where they were read from, and when |
| A request | The request and its response, secrets shown as `{{name}}` |
| A command | The command and what it printed |

A case's result is passed, failed or blocked, with a one-line note.
Every run of a case is kept, and the round reads the newest, so a case's history across rounds stays in Armada.
`record_case_result` is how a Job hands a result in. A case run any other way would hand in the same result and step evidence through the same rule.

## Set up

> **Rule.** Set up only reads: Armada never deploys.
> Why: the owner ruled on 29 Nov 2026 that a round checks the version it finds, and a deploy is someone else's act.

Set up checks that each site answers and runs the expected version, that the log source gives a recent line, that each allowed command exists without running it, and how each test account signs in.
A version or log command runs only once he has allowed the environment's commands, the same Allow its command secrets ask for.
Set up signs each account in for the session, as `requests.md`, *Signing in*, says; an account naming no way to sign in is his to sign in once, and only its cases wait.

## Asking first

> **Rule.** Anything a case does through the app's own screens needs no OK. An allowed command, and an API write to the round's environment, ask him first, and each is logged with how it was put back.
> Why: the screens are the test itself, and a command or a direct write changes the environment under it.

A session asks to run one of the environment's allowed commands by name, and each run asks on its Needs you.
An API write a session sends to its round's environment, any method but GET, HEAD and OPTIONS, asks once per request per session.
Every change, whether Fleet ran it or the session says it made it, is kept on the round with how it was put back.
A command an agent types in its own terminal is not seen by Fleet, so the `uat` workflow tells it to run environment commands through Fleet, and armada-90r5.9 refuses the rest.

## Sign-off

> **Rule.** He waives a case and signs a round off, and no Job does either. A signed-off round is frozen.
> Why: the sign-off is his statement that the release passed, and a waiver is his reason it may pass without a case.

Sign-off waits until every case not trimmed passed or is waived with a reason.
After it, a round takes no session, result, trim, waiver or change.

## Who calls what

| Act | Who |
|---|---|
| `start_uat_round`, `start_uat_session`, `trim_round_case` | He from Bridge, or a Job on his words |
| `get_uat_round`, `list_uat_rounds` | Bridge or any Job |
| `record_case_result`, `set_up_uat_round`, `run_allowed_command`, `record_environment_change` | The round's session Job |
| `waive_round_case`, `sign_off_uat_round` | He, from Bridge |

## Not built

| Follow-up | Issue |
|---|---|
| The round's Google Sheet, and masking evidence before it uploads | armada-90r5.5 |
| Bridge's round board, case evidence, Review and sign-off | armada-90r5.6 |
| A hook that refuses an agent's own terminal commands in a `uat` Job | armada-90r5.9 |
