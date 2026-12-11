# The delivery question

**Part of:** [Job](../session.md).

Since 19 Oct 2026. A bug or feature Job is asked how its work leaves the branch before it edits anything, unless its first message already says.
**Three answers.** *Auto land* opens a pull request, watches `ci` and merges it.
*Open PR only* stops at the open pull request.
*Keep local* stops at the commit on the Job's branch, and nothing is pushed.

**A held Job is the first place it is answered.**
A [held Job](the-start-card.md) pins Delivery above its composer, filled with the landing his words name, else his usual for that kind of work in that repository, else Auto land.
Start keeps it as the answer, so the plan step asks nothing and the question never reaches the thread.
The usual, the picks it is read from and the Jobs that are held are in that page.

**A Job that is not held is asked at its plan step.**
A start with `root` is not held, and the question below stands for it.

**A step asks, a workflow does not.** The step key is `asks_delivery`, false where absent, and `bug` and `feature` set it on their first step.
Entering that step is the start: Fleet does not send the step's `instructions` then.
It tells the agent to stop and not to edit, commit or push, and puts the question on the Job's `waiting_for` as a `delivery` item.
It tells the agent the question is asked already, so the agent never puts a second copy on `waiting_for` or asks it with AskUserQuestion.
The answer sends the choice and the held instructions in one held line from Fleet, which rides the head of the Job's next turn and wakes nothing (owner, 10 Dec 2026).
A Job whose Delivery was settled at Start is sent the choice with the step's instructions in its first turn, and the step asks nothing.

**The first message can answer it.** Fleet reads the Job's first message from the person for a short list of phrases: `keep it local`, `do not push` for Keep local; `open a PR`, `PR only` for Open PR only; `land it`, `auto merge`, `merge it` for Auto land.
Exactly one delivery named is the answer, kept with `named` set, and nothing is asked.
No phrase, two different deliveries, or a negation such as `do not merge` is not read: the owner is asked.

**A project can answer it for good.** The key is `delivery`, a value of a project's file and of Kit's `values.yml`: `auto_land`, `open_pr`, `keep_local` or `ask`.
Where a Job's first message names no delivery and the start card wrote none, Fleet reads the key live for the Job's project and its repository, the project over Kit.
A word that is not `ask` answers the question: the row is written answered with `named` off, the choice is kept as his usual, Auto land turns the flag on as above, no item is put and the agent is told in its first turn, as of the project's setting.
The row carries `said`, Fleet's sentence for the person: `Auto land, as Shop is set.` and where to change it, or `as set in Settings` where Kit's word answered.
**The first message and the start card still win**: a named delivery or a landing chosen on the card is kept as it was, and the setting is not said over it.

**A first answer is learned.** Where the Job is in a project and no layer sets `delivery`, the answer is written to the project's file as its `delivery`, every other value and member left as it was, and the row carries `said`: `Kept for Shop: its Jobs land this way from now on.` The next Job in the project is not asked.
**`ask` turns learning off.** A project that says `ask`, or Kit that does, still puts the question each time and keeps nothing.
A Job in no project learns nothing, and a failed write is on Fleet's log and never undoes the answer.
Neither `pr_mode` nor `auto_merge` is read or written for it.

**The answer is one `delivery` row in the Job's thread**, replaced by id when the owner answers.
The row is the only place it is kept, so a restart keeps the question standing and the answer read.
Auto land, answered or named, turns the Job's Auto land flag on, the same flag `set_session_auto_land` sets, so the forge's auto-merge follows it. Open PR only and Keep local leave the flag as it is.
A forge refusal does not undo the answer: the forge's words go to the agent.
**Auto land merges a pull request however it was attached (#2679, 21 Oct 2026).** One the agent opened itself is reported by its mod, and nothing asked the forge then.
So the pull reading asks for auto-merge on each pull request a Job with Auto land holds, once its checks pass, it conflicts with nothing and nothing merges it.
It asks once a commit: a commit it saw queued or on auto-merge is not asked again, so a merge somebody stopped stays stopped.
It first merge-tests the pull request against each one ahead of it in the merge queue, and a clash holds it: the Job is told once a commit which pull request it waits on and the files, and a held pull request is asked again when the test is clean ([Fleet](../fleet.md), *A Job's Auto land flag*).
Fleet otherwise acts on it only by telling the agent. The agent delivers by it at `land`, the last step of `bug` and `feature`, whose instructions name what each answer means.
A change the owner would see in Bridge is walked and approved before any of the three runs.
`land` is declared `human_always`, and nothing in Fleet blocks on that gate.
The agent reads the answer from the `deliver` step's instructions: Auto land merges on a green `ci` without asking, and a change the owner would see has already been walked and approved before it.
