// @vitest-environment happy-dom
// A quiz round in To review: its row carries no round, so the card is drawn from the Job's own list, and the round goes
// to `answer_quiz_round` and never to `answer_waiting`, which Fleet refuses for it.

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { call } from "./client";
import type { Mac } from "./fleet";
import { quizJob } from "./fixture/wire";
import { ReviewItem } from "./ReviewItem";
import type { ToReviewItem } from "./wire";

vi.mock("./client", async (real) => ({
  ...(await real<typeof import("./client")>()),
  call: vi.fn(),
  getJson: vi.fn(async () => ({
    groups: [],
  })),
}));
vi.mock("./fleet", async (real) => ({
  ...(await real<typeof import("./fleet")>()),
  loadLists: vi.fn(async () => {}),
}));
vi.mock("./jobState", async (real) => {
  const { quizJob: made } = await import("./fixture/wire");
  const reread = vi.fn();
  return {
    ...(await real<typeof import("./jobState")>()),
    useJob: () => [
      {
        thread: made(Date.now()).thread,
      },
      reread,
    ],
  };
});

(
  globalThis as {
    IS_REACT_ACT_ENVIRONMENT?: boolean;
  }
).IS_REACT_ACT_ENVIRONMENT = true;

const mac = {
  machine: {
    origin: "https://studio.tail0.ts.net",
    name: "Studio",
    deviceId: "phone",
  },
  paired: true,
  needs: [],
  live: [],
} as unknown as Mac;

const item: ToReviewItem = {
  kind: "question",
  row: {
    id: "quiz:first-mate-2",
    source: "quiz",
    text: "Quiz: First mate, round 2",
    since: "2026-12-01T10:00:00Z",
    glyph: {
      kind: "question",
      said: "Quiz: First mate, round 2",
    },
    act: {
      kind: "answer",
      options: [],
      other: false,
    },
    dismiss: "none",
  },
  order: 1,
  job: {
    id: quizJob(Date.now()).thread.session.id,
    title: "Quiz the first mate",
  },
  answer: {
    op: "answer_waiting",
  },
};

let host: HTMLElement;
let root: Root;

beforeEach(() => {
  window.localStorage.clear();
  host = document.createElement("div");
  document.body.replaceChildren(host);
  vi.mocked(call).mockReset();
  vi.mocked(call).mockResolvedValue({
    json: async () => ({}),
  } as Response);
});
afterEach(() => {
  act(() => root.unmount());
});

const press = async (selector: string, said: string) => {
  const found = Array.from(host.querySelectorAll<HTMLElement>(selector)).find((one) =>
    (one.textContent ?? "").trim().startsWith(said),
  );
  expect(found, said).toBeTruthy();
  await act(async () => {
    found!.click();
  });
};

describe("a quiz round in To review", () => {
  it("is the quiz card and no text box, and sends the round through answer_quiz_round", async () => {
    await act(async () => {
      root = createRoot(host);
      root.render(
        <ul>
          <ReviewItem mac={mac} item={item} several={false} />
        </ul>,
      );
    });
    expect(host.textContent).toContain("Which verbs should the first mate have?");
    expect(host.querySelector("textarea[aria-label=Answer]")).toBeNull();
    await press("[role=checkbox]", "Start a Job");
    await press("button", "Next");
    await press("[role=radio]", "Until it ends");
    await press("[role=radio]", "Only he does");
    await press("button", "Send round");
    await press("[role=radio]", "Wrap up");
    await press("button", "Go on");
    const posted = vi.mocked(call).mock.calls.map(([, path]) => path);
    expect(posted).toEqual([
      "/api/sessions/quiz/answer",
    ]);
    expect(vi.mocked(call).mock.calls[0]?.[2]).toEqual({
      method: "POST",
      body: {
        session_id: item.job.id,
        round: "first-mate-2",
        answers: [
          {
            question: "verbs",
            chosen: [
              "Start a Job",
            ],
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
        ],
        end: {
          kind: "wrap_up",
        },
      },
    });
  });
});
