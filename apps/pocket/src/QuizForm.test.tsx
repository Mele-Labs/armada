// @vitest-environment happy-dom
// A Job's quiz round on the phone, drawn as the native card draws it: one question at a time, its options as radios or
// checkboxes with their costs, a note, Discuss and More like this, Skip question, then the round's end. The round is
// sent once, from the end, with every question's answer in the order asked.

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { QuizForm } from "./QuizForm";
import type { QuizAnswer, QuizEnd, QuizView } from "./wire";

(
  globalThis as {
    IS_REACT_ACT_ENVIRONMENT?: boolean;
  }
).IS_REACT_ACT_ENVIRONMENT = true;

const round = (wrap_pick = false, left: string[] = []): QuizView => ({
  round: "first-mate-2",
  quiz: "First mate",
  number: 2,
  page: ".armada/documents/quiz-first-mate.html",
  left,
  wrap_pick,
  questions: [
    {
      id: "verbs",
      question: "Which verbs should the first mate have?",
      header: "Verbs",
      multi: true,
      talk: [],
      options: [
        {
          label: "Start a Job",
          cost: "One press from the Operator, and it runs at once.",
        },
        {
          label: "Message a Job",
          cost: "Any Job can be reached, so a wrong target costs a note.",
        },
      ],
    },
    {
      id: "wait",
      question: "How long does Fleet wait on an errand?",
      header: "Waiting",
      multi: false,
      talk: [
        {
          by: "you",
          text: "Does a long errand block the others?",
        },
        {
          by: "agent",
          text: "No. Each errand waits on its own.",
        },
      ],
      options: [
        {
          label: "Until it ends",
          cost: "Nothing is cut short.",
        },
        {
          label: "Ten minutes, then ask",
          cost: "A slow errand comes back to him once.",
        },
      ],
    },
    {
      id: "switch",
      question: "Who flips a switch?",
      header: "Switches",
      multi: false,
      talk: [],
      options: [
        {
          label: "Only he does",
          cost: "Nothing changes behind his back.",
        },
        {
          label: "The first mate, with a card",
          cost: "One more card for him each time.",
        },
      ],
    },
  ],
});

let host: HTMLElement;
let root: Root;
let answer: ReturnType<typeof vi.fn<(answers: QuizAnswer[], end: QuizEnd) => Promise<boolean>>>;
let discuss: ReturnType<typeof vi.fn<(question: string, text: string) => Promise<boolean>>>;

beforeEach(() => {
  window.localStorage.clear();
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  answer = vi.fn(async () => true);
  discuss = vi.fn(async () => true);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

// Each show is its own round to the drafts kept, so what one test typed is not put back in the next.
let shown = 0;
const show = (view: QuizView) =>
  act(() =>
    root.render(
      <QuizForm
        view={view}
        keep={`quiz-test:${String(shown++)}`}
        answer={answer}
        discuss={discuss}
      />,
    ),
  );
const rows = () =>
  [
    ...host.querySelectorAll("[role=radio]"),
  ].map((one) => one.querySelector(".pk-choice__words")?.firstChild?.textContent);

const named = (selector: string, said: string): HTMLElement => {
  const found = [
    ...host.querySelectorAll<HTMLElement>(selector),
  ].find((one) => (one.textContent ?? "").trim().startsWith(said));
  if (found === undefined) throw new Error(`no ${selector} starting ${said}`);
  return found;
};
const press = (selector: string, said: string) =>
  act(() => {
    named(selector, said).click();
  });
const button = (said: string) => press("button", said);
const pick = (label: string) => press("[role=radio],[role=checkbox]", label);
const type = (label: string, text: string) =>
  act(() => {
    const box = host.querySelector<HTMLTextAreaElement>(`textarea[aria-label="${label}"]`);
    if (box === null) throw new Error(`no box ${label}`);
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set?.call(box, text);
    box.dispatchEvent(
      new Event("input", {
        bubbles: true,
      }),
    );
  });
const primary = () => host.querySelector<HTMLButtonElement>("[data-primary]");

describe("the quiz card", () => {
  it("draws one question with its options, a several-pick as checkboxes and a single pick as radios", () => {
    show(round());
    expect(host.textContent).toContain("Which verbs should the first mate have?");
    expect(host.textContent).not.toContain("How long does Fleet wait");
    expect(host.querySelectorAll("[role=checkbox]")).toHaveLength(3);
    expect(host.querySelector("[role=radio]")).toBeNull();
    expect(host.textContent).toContain("One press from the Operator, and it runs at once.");
    pick("Start a Job");
    button("Next");
    expect(host.querySelectorAll("[role=radio]")).toHaveLength(3);
    expect(host.querySelector("[role=checkbox]")).toBeNull();
  });

  it("goes on only once the question in front is settled, and says Send round on the last", () => {
    show(round());
    expect(primary()?.textContent).toBe("Next");
    expect(primary()?.disabled).toBe(true);
    pick("Start a Job");
    expect(primary()?.disabled).toBe(false);
    button("Next");
    pick("Ten minutes, then ask");
    expect(host.textContent).toContain("Who flips a switch?");
    expect(primary()?.textContent).toBe("Send round");
    expect(primary()?.disabled).toBe(true);
    pick("Only he does");
    expect(primary()?.disabled).toBe(false);
    expect(answer).not.toHaveBeenCalled();
  });

  it("sends every answer in the order asked, with picks and notes, once the end is chosen", async () => {
    show(round());
    pick("Start a Job");
    pick("Message a Job");
    type("Note", "Keep it small");
    button("Next");
    pick("Ten minutes, then ask");
    pick("The first mate, with a card");
    button("Send round");
    expect(host.textContent).toContain("Round 2 sent. Keep going, or wrap up?");
    expect(primary()?.textContent).toBe("Go on");
    expect(primary()?.disabled).toBe(true);
    pick("Keep going");
    await act(async () => {
      primary()?.click();
    });
    expect(answer).toHaveBeenCalledTimes(1);
    expect(answer).toHaveBeenCalledWith(
      [
        {
          question: "verbs",
          chosen: [
            "Start a Job",
            "Message a Job",
          ],
          note: "Keep it small",
        },
        {
          question: "wait",
          chosen: [
            "Ten minutes, then ask",
          ],
        },
        {
          question: "switch",
          chosen: [
            "The first mate, with a card",
          ],
        },
      ],
      {
        kind: "keep_going",
      },
    );
  });

  it("answers a question skipped as skipped, with no pick, and goes on to the next", async () => {
    show(round());
    button("Skip question");
    expect(host.textContent).toContain("How long does Fleet wait on an errand?");
    pick("Until it ends");
    pick("Only he does");
    button("Send round");
    pick("Keep going");
    await act(async () => {
      primary()?.click();
    });
    expect(answer.mock.calls[0]?.[0]).toEqual([
      {
        question: "verbs",
        skipped: true,
      },
      {
        question: "wait",
        chosen: [
          "Until it ends",
        ],
      },
      {
        question: "switch",
        chosen: [
          "Only he does",
        ],
      },
    ]);
  });

  it("takes More like this as a toggle that does not answer, and sends it with the question", async () => {
    show(round());
    const more = () => named("button", "More like this");
    expect(more().getAttribute("aria-pressed")).toBe("false");
    button("More like this");
    expect(more().getAttribute("aria-pressed")).toBe("true");
    expect(answer).not.toHaveBeenCalled();
    expect(primary()?.disabled).toBe(true);
    pick("Start a Job");
    button("Next");
    pick("Until it ends");
    pick("Only he does");
    button("Send round");
    pick("Keep going");
    await act(async () => {
      primary()?.click();
    });
    expect(answer.mock.calls[0]?.[0][0]).toEqual({
      question: "verbs",
      chosen: [
        "Start a Job",
      ],
      more_like_this: true,
    });
    expect(answer.mock.calls[0]?.[0][1]).not.toHaveProperty("more_like_this");
  });

  it("takes his own words as Other, and sends them as the question's other", async () => {
    show(round());
    pick("Other");
    expect(primary()?.disabled).toBe(true);
    type("Other", "Only what he asks for");
    expect(primary()?.disabled).toBe(false);
    button("Next");
    pick("Until it ends");
    pick("Only he does");
    button("Send round");
    pick("Keep going");
    await act(async () => {
      primary()?.click();
    });
    expect(answer.mock.calls[0]?.[0][0]).toEqual({
      question: "verbs",
      other: "Only what he asks for",
    });
  });
});

describe("Discuss", () => {
  it("opens the question's talk in place, reads as on, and sends his words with the question's id, then empties the box", async () => {
    show(round());
    pick("Start a Job");
    button("Next");
    expect(host.textContent).toContain("Does a long errand block the others?");
    expect(host.textContent).toContain("No. Each errand waits on its own.");
    const discussing = () => named("button", "Discuss");
    expect(discussing().getAttribute("aria-pressed")).toBe("false");
    button("Discuss");
    expect(discussing().getAttribute("aria-pressed")).toBe("true");
    type("Reply", "And a stuck one?");
    await act(async () => {
      named("button", "Send reply").click();
    });
    expect(discuss).toHaveBeenCalledWith("wait", "And a stuck one?");
    expect(answer).not.toHaveBeenCalled();
    expect(host.querySelector<HTMLTextAreaElement>("textarea[aria-label=Reply]")?.value).toBe("");
    button("Discuss");
    expect(discussing().getAttribute("aria-pressed")).toBe("false");
    expect(host.querySelector("textarea[aria-label=Reply]")).toBeNull();
  });
});

describe("the round's end", () => {
  const toEnd = async (view: QuizView) => {
    show(view);
    button("Skip question");
    button("Skip question");
    button("Skip question");
    button("Send round");
  };

  it("puts the agent's pick first, and Wrap up first when it picks that", async () => {
    await toEnd(round());
    expect(rows()).toEqual([
      "Keep going",
      "Wrap up",
      "Other",
    ]);
    expect(host.textContent).toContain("My pick");
    act(() => root.unmount());
    root = createRoot(host);
    await toEnd(
      round(true, [
        "Where errands run",
      ]),
    );
    expect(rows()).toEqual([
      "Wrap up",
      "Keep going",
      "Other",
    ]);
    expect(host.textContent).toContain("Left to settle: Where errands run");
    expect(host.textContent).toContain("Next round: Where errands run");
  });

  it("sends Wrap up, and sends his own words as Other", async () => {
    await toEnd(round());
    pick("Wrap up");
    await act(async () => {
      primary()?.click();
    });
    expect(answer.mock.calls[0]?.[1]).toEqual({
      kind: "wrap_up",
    });
    act(() => root.unmount());
    root = createRoot(host);
    answer.mockClear();
    await toEnd(round());
    pick("Other");
    expect(primary()?.disabled).toBe(true);
    type("Other", "Ask me on Friday");
    await act(async () => {
      primary()?.click();
    });
    expect(answer.mock.calls[0]?.[1]).toEqual({
      kind: "other",
      text: "Ask me on Friday",
    });
  });

  it("goes back to a question from its dot, and the round is not sent until Go on", () => {
    show(round());
    button("Skip question");
    button("Skip question");
    button("Skip question");
    button("Send round");
    expect(answer).not.toHaveBeenCalled();
    act(() => {
      host.querySelector<HTMLElement>("[aria-label^='Verbs']")?.click();
    });
    expect(host.textContent).toContain("Which verbs should the first mate have?");
  });
});
