# Words for the new Armada

Use this alongside the [product plan](PRODUCT-PLAN.md). The first table records meanings supported by the [working model](WORKING-MODEL.md) and [Voyage discovery rulings](VOYAGE-DISCOVERY-HANDOFF.md). The second table is a working crosswalk for design and engineering. Final labels for the open questions need Nick’s input.

## Meanings already in use

| Term | Meaning in the product | Example |
| --- | --- | --- |
| Armada | The new Mac project workspace. Armada Classic is the existing app. | Open the project in Armada. |
| Project | The durable home for repositories, scoped folders, rules, crew, pages and work history. It can contain several smaller efforts. | The project still owns the recovery contract after the Voyage ends. |
| Voyage | A body of work with a brief, a revisioned plan, crew assignments, evidence and reviewed outcomes. | Two Voyages can contribute to the same project document. |
| First mate | The Voyage-level role that discusses scope, proposes the full plan and brings changes back for decisions. | Discuss the finding with the First mate. |
| Sitting | A project review that brings together items requiring decisions. A single item can also be reached from Inbox or its Voyage. | Open a Sitting, select the recovery item, review its evidence and record a decision. |
| Skiff | An independent or linked agent session. The owner can explicitly share a result back to a Voyage. | Investigate a failing check in a Skiff. |
| Fleet | The service responsible for running and remembering approved work. The new Armada and Classic have independent Fleet daemons, workflow state and command surfaces. | Fleet resumes the eligible assignment after capacity returns. |

## Product language and system language

| What the person encounters | What engineering needs to distinguish |
| --- | --- |
| A crew Post, such as Lookout, has work to do. | A Post identifies a project role. An assignment records a particular responsibility. A session or attempt can end while that responsibility remains open. Harness and model describe how it runs. |
| “Approve this plan” and “Sign off on this outcome” | Plan revision approval authorizes eligible work to start once. Outcome sign-off records a delivery decision against evidence. Project landing rules determine release. |
| An Inbox alert opens a decision. | An event reports a change; an alert surfaces it; a decision has its own identity and state; a receipt records what was decided. Several surfaces can open the same decision. |
| A document is reachable from a page, a Voyage and a receipt. | Artifact identity, page placement, source Voyage, and revision are distinct. Which revision each link opens is a current discovery question. |
| A quiz helps the owner discuss a choice. | A round, question, clarification, answer and proposed plan revision have different lifetimes. Answering a question that affects scope leads to revision review. |

## Terms to settle with Nick

1. **Project and smaller effort.** Use one example across the discussion: an Armada project contains Offline recovery and Pocket sync, and a Voyage produces a contract both use. Decide what the two smaller efforts are called and what belonging to one means.
2. **Crew, Post and agent.** Decide what the owner is assigning work to, which name follows it across a harness handoff, and when the individual session should be visible.
3. **Page, document, file and artifact.** Decide what someone asks for when retrieving a contract and which distinctions help them locate or organize it.
4. **Quiz, discussion, decision and approval.** Decide which words the First mate uses when asking for input, confirming an interpretation, or requesting authority to change the plan.

Test candidate words in a rail label, a First mate sentence and a recovery message. If the same word points to different things, record the distinction here before changing UI copy or naming an API. Historical handoffs retain their original vocabulary.
