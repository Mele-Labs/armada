// @vitest-environment happy-dom
// A score vote's takes on the phone: one take picked, the parts he keeps from the others, Send once a take is picked with
// a keep on the picked take's and the kept parts and a drop on the rest, and the pick and keeps read back once sent.

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { ArtifactParts } from "./Artifact";
import { foldedSaid } from "./artifacts";
import { call } from "./client";
import { scoreArtifact } from "./fixture/artifacts";
import type { Machine } from "./machines";
import { castOf, marksOf, pickOf, toggled } from "./score";
import type { JobArtifact } from "./wire";

vi.mock("./client", async (real) => ({
  ...(await real<typeof import("./client")>()),
  call: vi.fn(),
  getJson: vi.fn(() => new Promise(() => undefined)),
}));

(
  globalThis as {
    IS_REACT_ACT_ENVIRONMENT?: boolean;
  }
).IS_REACT_ACT_ENVIRONMENT = true;

const machine = {
  origin: "https://studio.tail0.ts.net",
  name: "Studio",
} as Machine;
const posted = vi.mocked(call);
const NOW = Date.parse("2026-12-03T12:00:00Z");
const SHAPE = scoreArtifact(NOW).parts![0]!;
const TAKES = SHAPE.kind === "takes" ? SHAPE.takes : [];

const NAMES = [
  "header",
  "cards",
  "footer",
];

describe("a score vote's marks", () => {
  it("toggle a kept part on and off by the part's name", () => {
    const kept = toggled({}, "weekly", "cards");
    expect(kept).toEqual({
      weekly: {
        cards: true,
      },
    });
    expect(toggled(kept, "weekly", "cards")).toEqual({
      weekly: {},
    });
  });

  it("send keep for the picked take and the kept parts, and drop for every other named part", () => {
    const kept = toggled(toggled({}, "decision", "footer"), "weekly", "cards");
    expect(marksOf("weekly", kept, TAKES, NAMES)).toEqual([
      {
        take: "weekly",
        part: "header",
        keep: true,
      },
      {
        take: "weekly",
        part: "cards",
        keep: true,
      },
      {
        take: "weekly",
        part: "footer",
        keep: true,
      },
      {
        take: "decision",
        part: "header",
        keep: false,
      },
      {
        take: "decision",
        part: "cards",
        keep: false,
      },
      {
        take: "decision",
        part: "footer",
        keep: true,
      },
    ]);
  });

  it("name the picked take of a cast as the one take kept whole, and none when that is not one", () => {
    const whole = () =>
      Object.fromEntries(
        NAMES.map((name) => [
          name,
          true,
        ]),
      );
    expect(
      pickOf(
        {
          weekly: whole(),
          decision: {
            footer: true,
          },
        },
        TAKES,
        NAMES,
      ),
    ).toBe("weekly");
    expect(
      pickOf(
        {
          weekly: whole(),
          decision: whole(),
        },
        TAKES,
        NAMES,
      ),
    ).toBeUndefined();
    expect(pickOf({}, TAKES, NAMES)).toBeUndefined();
  });

  it("are read back from the artifact's score cast of the part", () => {
    const sent = scoreArtifact(NOW, {
      revision: 1,
      vote: "shape",
      form: "score",
      result: {
        form: "score",
        marks: [
          {
            take: "decision",
            part: "cards",
            keep: false,
          },
        ],
      },
      at: new Date(NOW).toISOString(),
    });
    expect(castOf(sent, "shape")).toEqual({
      decision: {
        cards: false,
      },
    });
    expect(castOf(sent, "other")).toBeUndefined();
  });
});

describe("a score part in the reader", () => {
  let host: HTMLDivElement;
  let root: Root;
  const draw = async (artifact: JobArtifact) => {
    await act(async () =>
      root.render(
        <ArtifactParts
          machine={machine}
          id="f2"
          artifact={artifact}
          keep="k"
          reread={() => undefined}
        />,
      ),
    );
  };
  const button = (label: string, within: ParentNode = host) =>
    Array.from(within.querySelectorAll("button")).find((one) => one.textContent?.trim() === label);
  const take = (title: string) =>
    Array.from(host.querySelectorAll("li.pk-art__take")).find(
      (one) => one.querySelector(".pk-art__take-title")?.textContent === title,
    )!;
  const press = async (one: Element | undefined) => {
    await act(async () => (one as HTMLElement).click());
  };
  const sent = () =>
    posted.mock.calls
      .filter(([, path]) => path === "/api/sessions/artifacts/part/answer")
      .map(([, , init]) => init?.body);

  beforeEach(() => {
    posted.mockReset();
    posted.mockResolvedValue(new Response("{}"));
    host = document.createElement("div");
    document.body.append(host);
    root = createRoot(host);
  });
  afterEach(() => {
    act(() => root.unmount());
    host.remove();
  });

  const spots = (title: string, name: string) =>
    Array.from(
      host.querySelectorAll<HTMLButtonElement>(`[aria-label="Parts of ${title}"] .pk-score__spot`),
    ).filter((one) => one.getAttribute("aria-label")?.startsWith(`${name}:`));
  const boxed = () =>
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(
      DOMRect.fromRect({
        x: 0,
        y: 0,
        width: 40,
        height: 20,
      }),
    );
  const picked = () =>
    Array.from(host.querySelectorAll("li.pk-art__take[data-picked]")).map(
      (one) => one.querySelector(".pk-art__take-title")?.textContent,
    );

  it("sends nothing until a take is picked, then moves the pick from one take to the other", async () => {
    await draw(scoreArtifact(NOW));
    expect((button("Send") as HTMLButtonElement).disabled).toBe(true);
    expect(host.textContent).toContain("Pick a take and keep parts");
    expect(host.textContent).toContain("Send your pick to the Job");
    expect(button("Keep all")).toBeUndefined();
    expect(button("Drop all")).toBeUndefined();
    await press(button("Pick", take("Weekly status")));
    expect((button("Send") as HTMLButtonElement).disabled).toBe(false);
    expect(picked()).toEqual([
      "Weekly status",
    ]);
    expect(take("Weekly status").textContent).toContain("Your pick");
    expect(button("Pick", take("Weekly status"))?.getAttribute("aria-pressed")).toBe("true");
    await press(button("Pick", take("Decision")));
    expect(picked()).toEqual([
      "Decision",
    ]);
    expect(take("Weekly status").textContent).not.toContain("Your pick");
    expect(button("Pick", take("Weekly status"))?.getAttribute("aria-pressed")).toBe("false");
    expect(host.querySelector(".pk-score__untouched")).toBeNull();
  });

  it("sends keep for the picked take and the parts kept on the other, and drop for the rest", async () => {
    boxed();
    await draw(scoreArtifact(NOW));
    await press(button("Pick", take("Weekly status")));
    await vi.waitFor(() => expect(spots("Decision", "footer")).toHaveLength(1));
    await press(spots("Decision", "footer")[0]);
    await press(button("Send"));
    expect(sent()).toEqual([
      {
        session_id: "f2",
        artifact: "sketch:Report shape",
        part: "shape",
        drawn: "shape-1",
        how: "picked",
        marks: [
          {
            take: "weekly",
            part: "header",
            keep: true,
          },
          {
            take: "weekly",
            part: "cards",
            keep: true,
          },
          {
            take: "weekly",
            part: "footer",
            keep: true,
          },
          {
            take: "decision",
            part: "header",
            keep: false,
          },
          {
            take: "decision",
            part: "cards",
            keep: false,
          },
          {
            take: "decision",
            part: "footer",
            keep: true,
          },
        ],
      },
    ]);
    vi.restoreAllMocks();
  });

  it("keeps a part of the other take on a tap of any element of its name, and lets it go on the next", async () => {
    // The phone lays the frame out; this one only says each element stands somewhere.
    boxed();
    await draw(scoreArtifact(NOW));
    await press(button("Pick", take("Weekly status")));
    await vi.waitFor(() => expect(spots("Decision", "cards")).toHaveLength(2));
    await press(spots("Decision", "cards")[1]);
    expect(spots("Decision", "cards").map((one) => one.getAttribute("data-mark"))).toEqual([
      "keep",
      "keep",
    ]);
    expect(spots("Decision", "cards")[0]!.getAttribute("aria-label")).toBe("cards: Kept");
    expect(spots("Decision", "header")[0]!.getAttribute("aria-label")).toBe("header: Not kept");
    await press(spots("Decision", "cards")[0]);
    expect(spots("Decision", "cards")[0]!.getAttribute("data-mark")).toBeNull();
    expect(spots("Decision", "cards")[0]!.getAttribute("aria-label")).toBe("cards: Not kept");
    vi.restoreAllMocks();
  });

  it("shows every part of the picked take kept, and a tap on one of them does nothing", async () => {
    boxed();
    await draw(scoreArtifact(NOW));
    await press(button("Pick", take("Weekly status")));
    await vi.waitFor(() => expect(spots("Weekly status", "cards")).toHaveLength(2));
    const whole = Array.from(
      host.querySelectorAll('[aria-label="Parts of Weekly status"] .pk-score__spot'),
    );
    expect(whole).toHaveLength(4);
    expect(whole.every((one) => one.getAttribute("data-mark") === "keep")).toBe(true);
    expect(spots("Weekly status", "cards").every((one) => one.disabled)).toBe(true);
    await press(spots("Weekly status", "cards")[0]);
    expect(spots("Weekly status", "cards")[0]!.getAttribute("data-mark")).toBe("keep");
    vi.restoreAllMocks();
  });

  it("once sent, draws the pick and the kept parts greyed with no Pick and no Send, and says it is marked", async () => {
    boxed();
    await draw(
      scoreArtifact(NOW, {
        revision: 1,
        vote: "shape",
        form: "score",
        result: {
          form: "score",
          marks: [
            ...NAMES.map((part) => ({
              take: "weekly",
              part,
              keep: true,
            })),
            {
              take: "decision",
              part: "header",
              keep: false,
            },
            {
              take: "decision",
              part: "cards",
              keep: false,
            },
            {
              take: "decision",
              part: "footer",
              keep: true,
            },
          ],
        },
        at: new Date(NOW).toISOString(),
      }),
    );
    expect(button("Send")).toBeUndefined();
    expect(button("Pick")).toBeUndefined();
    expect(host.querySelector(".pk-art__settled")?.textContent).toBe("Marked");
    expect(host.querySelector('.pk-score__picture[data-sent="true"]')).toBeTruthy();
    expect(picked()).toEqual([
      "Weekly status",
    ]);
    expect(take("Weekly status").textContent).toContain("The take you picked");
    expect(host.textContent).not.toContain("Pick a take and keep parts");
    await vi.waitFor(() => expect(spots("Decision", "footer")).toHaveLength(1));
    expect(spots("Decision", "footer")[0]!.getAttribute("data-mark")).toBe("keep");
    expect(spots("Decision", "cards")[0]!.getAttribute("data-mark")).toBeNull();
    expect(
      Array.from(host.querySelectorAll<HTMLButtonElement>(".pk-score__spot")).every(
        (one) => one.disabled,
      ),
    ).toBe(true);
    vi.restoreAllMocks();
  });
});

describe("an answered score part folded", () => {
  it("reads Marked, not Approved", () => {
    const sent = scoreArtifact(NOW, {
      revision: 1,
      vote: "shape",
      form: "score",
      result: {
        form: "score",
        marks: [
          {
            take: "decision",
            part: "cards",
            keep: false,
          },
        ],
      },
      at: new Date(NOW).toISOString(),
    });
    expect(foldedSaid(sent)).toBe("Marked");
    expect(foldedSaid(scoreArtifact(NOW))).not.toBe("Marked");
  });
});
