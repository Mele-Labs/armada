// @vitest-environment happy-dom
// A score vote's takes on the phone: each named part kept, dropped or left, a take's parts all at once, Send once anything
// is marked and a line first naming the takes left untouched, and his marks read back once sent.

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { ArtifactParts } from "./Artifact";
import { foldedSaid } from "./artifacts";
import { call } from "./client";
import { scoreArtifact } from "./fixture/artifacts";
import type { Machine } from "./machines";
import { allOf, castOf, cycled, marksOf, untouched, untouchedLine } from "./score";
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

describe("a score vote's marks", () => {
  it("cycle keep, drop and no mark on a tap, by the part's name", () => {
    const kept = cycled({}, "weekly", "cards");
    expect(kept).toEqual({
      weekly: {
        cards: true,
      },
    });
    const dropped = cycled(kept, "weekly", "cards");
    expect(dropped).toEqual({
      weekly: {
        cards: false,
      },
    });
    expect(cycled(dropped, "weekly", "cards")).toEqual({
      weekly: {},
    });
  });

  it("are all kept or all dropped on one take over what it held, and the other takes keep theirs", () => {
    const some = cycled(cycled({}, "weekly", "cards"), "decision", "footer");
    expect(
      allOf(
        some,
        "weekly",
        [
          "header",
          "cards",
          "footer",
        ],
        false,
      ),
    ).toEqual({
      weekly: {
        header: false,
        cards: false,
        footer: false,
      },
      decision: {
        footer: true,
      },
    });
  });

  it("go to Fleet take by take in the parts' order, leaving out a part with no mark", () => {
    const marks = {
      decision: {
        footer: false,
      },
      weekly: {
        cards: true,
        header: true,
      },
    };
    expect(
      marksOf(marks, TAKES, [
        "header",
        "cards",
        "footer",
      ]),
    ).toEqual([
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
        take: "decision",
        part: "footer",
        keep: false,
      },
    ]);
    expect(
      untouched(
        {
          weekly: {},
        },
        TAKES,
      ).map((take) => take.id),
    ).toEqual([
      "weekly",
      "decision",
    ]);
  });

  it("name the untouched takes in one line", () => {
    expect(
      untouchedLine([
        "Decision",
      ]),
    ).toBe("Decision has no marks yet");
    expect(
      untouchedLine([
        "Weekly status",
        "Decision",
      ]),
    ).toBe("Weekly status and Decision have no marks yet");
    expect(
      untouchedLine([
        "A",
        "B",
        "C",
      ]),
    ).toBe("A, B and C have no marks yet");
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

  it("sends nothing until a part is marked, then names the untouched take once, and sends after Dismiss", async () => {
    await draw(scoreArtifact(NOW));
    expect((button("Send marks") as HTMLButtonElement).disabled).toBe(true);
    await press(button("Keep all", take("Weekly status")));
    expect((button("Send marks") as HTMLButtonElement).disabled).toBe(false);
    await press(button("Send marks"));
    expect(host.querySelector(".pk-score__untouched")?.textContent).toContain(
      "Decision has no marks yet",
    );
    expect(sent()).toEqual([]);
    await press(button("Dismiss"));
    expect(host.querySelector(".pk-score__untouched")).toBeNull();
    await press(button("Send marks"));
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
        ],
      },
    ]);
  });

  it("sends at once when every take holds a mark, Drop all overwriting Keep all", async () => {
    await draw(scoreArtifact(NOW));
    await press(button("Keep all", take("Weekly status")));
    await press(button("Drop all", take("Weekly status")));
    await press(button("Keep all", take("Decision")));
    await press(button("Send marks"));
    expect(host.querySelector(".pk-score__untouched")).toBeNull();
    expect(
      (
        sent()[0] as {
          marks: {
            keep: boolean;
          }[];
        }
      ).marks.map((one) => one.keep),
    ).toEqual([
      false,
      false,
      false,
      true,
      true,
      true,
    ]);
  });

  it("cycles a part on a tap of any element of its name in the take's mock, and marks that take alone", async () => {
    // The phone lays the frame out; this one only says each element stands somewhere.
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(
      DOMRect.fromRect({
        x: 0,
        y: 0,
        width: 40,
        height: 20,
      }),
    );
    await draw(scoreArtifact(NOW));
    const spots = (title: string, name: string) =>
      Array.from(
        host.querySelectorAll<HTMLButtonElement>(
          `[aria-label="Parts of ${title}"] .pk-score__spot`,
        ),
      ).filter((one) => one.getAttribute("aria-label")?.startsWith(`${name}:`));
    await vi.waitFor(() => expect(spots("Weekly status", "cards")).toHaveLength(2));
    await press(spots("Weekly status", "cards")[1]);
    expect(spots("Weekly status", "cards").map((one) => one.getAttribute("data-mark"))).toEqual([
      "keep",
      "keep",
    ]);
    expect(spots("Decision", "cards")[0]!.getAttribute("aria-label")).toBe("cards: No mark");
    await press(spots("Weekly status", "cards")[0]);
    expect(spots("Weekly status", "cards")[0]!.getAttribute("aria-label")).toBe("cards: Drop");
    await press(spots("Weekly status", "cards")[0]);
    expect(spots("Weekly status", "cards")[0]!.getAttribute("data-mark")).toBeNull();
    vi.restoreAllMocks();
  });

  it("once sent, draws his marks greyed with no Send and no Keep all, and says it is marked", async () => {
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue(
      DOMRect.fromRect({
        x: 0,
        y: 0,
        width: 40,
        height: 20,
      }),
    );
    await draw(
      scoreArtifact(NOW, {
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
      }),
    );
    expect(button("Send marks")).toBeUndefined();
    expect(button("Keep all")).toBeUndefined();
    expect(host.querySelector(".pk-art__settled")?.textContent).toBe("Marked");
    expect(host.querySelector('.pk-score__picture[data-sent="true"]')).toBeTruthy();
    const dropped = () =>
      host.querySelectorAll<HTMLButtonElement>(
        '[aria-label="Parts of Decision"] .pk-score__spot[data-mark="drop"]',
      );
    await vi.waitFor(() => expect(dropped()).toHaveLength(2));
    expect(Array.from(dropped()).every((one) => one.disabled)).toBe(true);
    expect(host.querySelectorAll('[aria-label="Parts of Weekly status"] [data-mark]')).toHaveLength(
      0,
    );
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
