// A question nobody answered in time stays his until a message answers that question: answering one of several from
// To review leaves the rest on the Job page's deck. Fleet's `lapsed_asks` reads the same rule.

import { describe, expect, it } from "vitest";

import { lapsedAnswerText, lapsedOf } from "./kit/screens/sessions-wire";
import type { SessionRow } from "./wire";

const question = (text: string) => ({
  question: text,
  header: text,
  multi_select: false,
  options: [
    {
      label: "Yes",
      description: "",
    },
    {
      label: "No",
      description: "",
    },
  ],
});

const kept = {
  kind: "ask",
  id: "r1",
  at: "2026-11-29T10:00:00Z",
  state: "kept",
  ask: {
    call: "c1",
    manifest_id: "m",
    asked_at: "2026-11-29T10:00:00Z",
    tool: "AskUserQuestion",
    detail: "Where can secrets come from?",
    truncated: false,
    questions: [
      question("Where can secrets come from?"),
      question("Which sign-in methods?"),
    ],
  },
} as unknown as SessionRow;

const his = (text: string) =>
  ({
    kind: "message",
    id: `m-${text.length}`,
    at: "2026-11-29T11:00:00Z",
    from: {
      kind: "you",
    },
    text,
  }) as unknown as SessionRow;

describe("lapsedOf", () => {
  it("keeps a kept question until a message answers that question", () => {
    expect(
      lapsedOf([
        kept,
        his("Something else"),
      ])?.questions.map((one) => one.question),
    ).toEqual([
      "Where can secrets come from?",
      "Which sign-in methods?",
    ]);
    const one = lapsedAnswerText([
      {
        question: "Where can secrets come from?",
        chosen: [
          "Yes",
        ],
      },
    ]);
    expect(
      lapsedOf([
        kept,
        his(one),
      ])?.questions.map((left) => left.question),
    ).toEqual([
      "Which sign-in methods?",
    ]);
    const both = lapsedAnswerText([
      {
        question: "Where can secrets come from?",
        chosen: [
          "Yes",
        ],
      },
      {
        question: "Which sign-in methods?",
        chosen: [
          "No",
        ],
      },
    ]);
    expect(
      lapsedOf([
        kept,
        his(both),
      ]),
    ).toBeUndefined();
  });

  it("takes his answer to an item that asked the question again as its answer", () => {
    expect(
      lapsedOf([
        kept,
        his("Re: Which sign-in methods?\nNo"),
      ])?.questions.map((left) => left.question),
    ).toEqual([
      "Where can secrets come from?",
    ]);
  });
});
