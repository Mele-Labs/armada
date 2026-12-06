# Quiz

**What it is:** Rounds of questions a Job puts to the person through Fleet to settle a design, each answered in the question card, with every answer kept on a page Fleet writes.

---

**Kind:** Concept.

**Part of:** [Job](session.md).

Since 1 Dec 2026. The owner approved the shape on the sketch *Where a quiz lives in Bridge* in Job s-a797ef94, and plan v1 there.
The wire is `crates/ipc/src/quiz.rs`.
Fleet's half is `crates/fleet/src/session_host/quiz.rs` and `quiz_page.rs`, the store's is `crates/store/src/quizzes.rs`, and the card is `crates/bridge-native/src/job_view/deck.rs` and `deck_quiz.rs`.

## Status

| Part | State |
|---|---|
| The `quiz` act, the kept rounds, the Needs you item, the answer and Discuss routes | Built in Fleet |
| The quiz page with its Decisions rows, Discuss and More like this on each row, and Not settled | Built in Fleet |
| The question card: boxes on a several-pick, costs, a note, Discuss, More like this, Skip question, Next then Send round, the round end | Built in native; walk `quiz-card` |
| Discuss from a page row opening a talk on that row | A message to the Job today; a native margin thread on the page is owed |
| `features.quizzes`, the switch in Settings: off refuses `quiz` with `fleet.quizzes_off` and raises no round; a kept round comes back once it is on | Built in Fleet and native |

## How a round goes

**Rule.** A quiz settles decisions. It is not a test of what the person knows: no answer is right, nothing is scored, and nothing gates on it.
Why: the owner asked for a tool that runs the quizzes Jobs already settled designs with, one decision a question.

**Rule.** A round is one to four questions, each with two to four options, the agent's pick first and a cost on each. Fleet refuses a round that breaks this and names each part.
Why: it is the shape the owner answered fifteen rounds in, and the card draws it without scrolling.

**Rule.** The agent is not held while a round waits. It calls `quiz` and ends its turn, and Fleet tells it when the person sends the round.
Why: a question held on an open tool call was lost when Armada restarted. A round kept in Fleet's store is read again after a restart.

**Rule.** A round is one Needs you item, `quiz:<round>`, titled `Quiz: <title>, round <n>`.
It opens the question card over the message box, and it is a row under Waiting on you in For you.
It never goes in the review sheet.
Why: the owner placed it in the screens he already has (1 Dec 2026), and the review sheet holds only things to review.

**Rule.** On the card, a one-pick question moves on when he presses its number.
More like this marks a question and does not answer it.
Skip question skips only that question.
Discuss opens a talk on the question in the card, before he answers.
After the last question, Send round shows one more step, keep going or wrap up, with the topics the agent named as left and its pick first; Go on sends the round.
Why: each is the owner's ruling on the sketch, one revision each (1 Dec 2026).

**Rule.** What the Job is told is one message: each question with his picks, his Other words, his note, Skipped and More like this where they apply, then his keep going, wrap up or own words.
His Discuss words open a margin thread on that question's row of the page, and the agent answers with `answer_thread`.
Why: one talk store, read the same on the card and on the page.

## The quiz page

**Rule.** Fleet writes the page, `.armada/documents/quiz-<title>.html`: the agent's summary at the top, a Decisions row per question with his answer and the round, Discuss and More like this on each answered row, and Not settled from the last round's topics when he wraps up.
Why: every answer is kept whether or not the agent copies it. The agent writes only the summary, through the act's `summary`.

**Rule.** The page never asks for his Approve, not even when he wraps up. It is a page for reading.
Why: his answers are the decision, and he said he should not have to approve the results of a quiz (2 Dec 2026).

**Rule.** Once the quiz is answered, the agent sends `quiz` with only `quiz` and `summary` to put its summary at the top of the page. Nothing is asked.
Why: Fleet's message at Wrap up tells it to, and a call it is told to make is never refused.

**Rule.** The agent takes back a round it opened with `withdraw_quiz`, naming the round id `quiz` answered with, when the round no longer applies. The round leaves his Needs you list and the Job's open asks, and the Job is sent nothing. A round that is not the Job's, or is answered, dismissed or withdrawn already, is refused with the reason.
Why: two open rounds block him, and until now only he could close one (`armada-jywx`).

## One-off questions

A single AskUserQuestion outside a quiz gets the same card, with no page and no round end (the owner, 1 Dec 2026).
