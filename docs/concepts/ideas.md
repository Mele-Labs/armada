# Ideas

**What it is:** One place per project for his ideas, feedback and notes, each idea a row with a stage and a page he writes in, kept apart from the faults agents file in beads.

---

**Kind:** Concept.

The wire is [Projects](../practices/protocol/projects.md), *Ideas* and *Pages*, and this page does not repeat its fields.
Ideas are the project's tasks ([Project](project.md), *The model*), so they are kept in Fleet's store on the Mac that holds the project.
Test cases and rounds are their own feature, epic `armada-90r5` ([UAT rounds](uat-rounds.md)).

## An idea

**A task is an idea, and a subtask is a sub idea.**
There is no second table: an idea is the task row with a stage, links and a page added.

| Piece | What it is |
|---|---|
| Idea | A row with a title, a stage and a page. It names its project and repository |
| Sub idea | An idea under an idea, one level deep |
| Page | The idea's living document, written in blocks |
| Stage | Where the idea stands, one of seven |
| Move | One change of stage, with who made it |
| Link | A feature, a design, a Job, a pull request, an issue or a test case the idea names |

> **Rule.** The stage is the truth, and the task state is derived from it.
> Why: a client that reads only the state reads the same row as before.

## Stages

| Stage | Fleet moves an idea here when |
|---|---|
| Idea | He writes it down |
| Shaping | A quiz on it opens |
| Planned | A plan for it is approved |
| Building | A pull request for it opens |
| Landed | The pull request merges |
| In your build | The merge is in the build he runs |
| Done | He signs off its test cases, or moves it |

There is no Testing stage: a test result is a chip on a card in In your build, not a place.

> **Rule.** Fleet moves an idea only on a fact it saw, and the move names the fact.
> Why: a move he cannot trace to something is a move he cannot trust.

> **Rule.** A Job's move is proposed until he confirms it, and he moves an idea at any time.
> Why: the Job reports what it did, and the stage is his.

> **Rule.** Every move says who made it and can be undone, and an undone Fleet move holds the idea against that fact.
> Why: the same fact does not move it again, and only a later fact or he does.

## Done

**An idea is Done when its linked test cases pass in a UAT round he signs off.**
It then folds into the features it touched and stays as history, with its page.
An idea with no cases moves to Done on his own move.

Cards in In your build carry a test chip, Passing, Failing or Not tested, and Sign off.
The chip is absent until rounds exist.

## Adding and removing

> **Rule.** The Job he tells an idea to adds it, and a Job never adds back an idea he removed.
> Why: a Job writes down what he said, and a removal is his answer.

He adds an idea himself in the Ideas tab, and removes any idea, which takes its page with it.
Pocket reads ideas and adds one by voice or typing ([Pocket](pocket.md)).

## Pages

**A page is one block document he writes in as in Notion.**
Blocks are text, images and lists, `/` adds a block, and `@` tags a feature, a design or a Job.
A file block opens the shared file viewer beside the page ([File panel](file-panel.md)).

| Page | Where it comes from |
|---|---|
| An idea's page | The idea's row, and it goes with the row |
| A note | A title he gives it, kept in the project |
| A sub project's page | The sub project, kept by its id |

> **Rule.** A page saves on the revision the edit was made on, and a save on an older revision is refused.
> Why: a page open in two places does not lose the first save.

A sub project is a group of Jobs ([Feature catalog](feature-catalog.md), *Sub projects*).
Its page holds ideas, notes, links, files, docs and artifacts, and it has an optional lead and a release date.

## What a person sees

| Surface | What it draws |
|---|---|
| The Ideas tab | In the Project place after Dashboard, with its pages listed on its left |
| The table | Every idea as a row, with filter, sort, group and saved views |
| The board | Ideas as cards in a column for each stage |
| An idea's page | His page on the left. On top the stage track, the last move on one line, Undo and History. Down the right, the Jobs on the idea with Start a Job, then Linked grouped by Features, Designs and Pull requests |

**Start a Job on an idea takes the idea as the brief.**

## Sharing

**Ideas and pages are shared across his own Macs, and a copy sends its acts to the Mac that holds the project** ([Project](project.md), *Sharing with his other Macs*).
Teammates are not built.
