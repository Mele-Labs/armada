// @vitest-environment happy-dom
// A document written as blocks, drawn on the phone from the native Bridge's own fixtures: every kind draws, a kind only the
// Mac draws says so in a line, and Send pick casts the take on the takes block as Bridge's does.

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { castPick } from "./blocks";
import { call } from "./client";
import { blockSources, CHECK_BAY, LAYOUT, WORKING } from "./fixture/blocks";
import {
  BlockPage,
  headsOf,
  type BlockWorld,
} from "./kit/components/compositions/BlockPage/BlockPage";
import type { Machine } from "./machines";
import type { BlockDocument, CastPageVote } from "./wire";

vi.mock("./client", async (real) => ({
  ...(await real<typeof import("./client")>()),
  call: vi.fn(() => Promise.resolve(new Response("{}"))),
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
const SOURCES = blockSources();
const newest = (path: string) => SOURCES[path]!.at(-1) as BlockDocument;
const world = (revision: number): BlockWorld => ({
  revision,
  project: "Armada",
  when: "4 Dec",
  live: true,
  votes: {},
  jobs: {},
});

let host: HTMLDivElement;
let root: Root;
beforeEach(() => {
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
  vi.mocked(call).mockClear();
});

const draw = (
  path: string,
  onVote: (block: string, take: string) => Promise<string | null> = () => Promise.resolve(null),
) =>
  act(() =>
    root.render(
      <BlockPage document={newest(path)} world={world(SOURCES[path]!.length)} onVote={onVote} />,
    ),
  );
const kinds = () =>
  new Set(
    [
      ...host.querySelectorAll<HTMLElement>("[data-type]"),
    ].map((one) => one.dataset.type),
  );

describe("a document of blocks on the phone", () => {
  it("draws the head: the title, one quiet line, and what changed folded behind Show", () => {
    draw(CHECK_BAY);
    expect(host.querySelector("h1")?.textContent).toBe("Sample: a living document");
    // The Live tooltip's words follow it in the page.
    expect(host.querySelector(".pk-blk__quiet")?.textContent).toMatch(
      /^Findings · Armada · Revision 2 · 4 Dec · Live/,
    );
    expect(host.querySelector(".pk-blk__changes-said")?.textContent).toBe(
      "Changed since revision 1",
    );
    expect(host.querySelector(".pk-blk__changes-list")).toBeNull();
    act(() =>
      [
        ...host.querySelectorAll("button"),
      ]
        .find((one) => one.textContent === "Show")!
        .click(),
    );
    expect(host.querySelectorAll(".pk-blk__changes-list li")).toHaveLength(3);
  });

  it("draws every kind the Check bay's findings hold, its chart as a plot", () => {
    draw(CHECK_BAY);
    expect(kinds()).toEqual(
      new Set([
        "prose",
        "heading",
        "chart",
        "grid",
        "job",
        "table",
        "callout",
        "quote",
        "code",
        "takes",
      ]),
    );
    expect(host.querySelector("svg.pk-blk__plot polyline")).not.toBeNull();
    expect(host.querySelectorAll(".pk-blk__card")).toHaveLength(3);
    expect(host.querySelector(".pk-blk__status")?.textContent).toBe("Failed");
    expect(
      host.querySelector("button[aria-label='Copy'], .pk-blk__code-top button")?.textContent,
    ).toBe("Copy");
    expect(host.textContent).not.toContain("opens on the Mac");
  });

  it("draws a table's text cells as inline markdown and keeps a status a dot and a word", () => {
    draw(CHECK_BAY);
    const first = host.querySelector("tbody tr")!;
    const [car, job, result] = [
      ...first.querySelectorAll("td"),
    ];
    expect(car!.querySelector("code.pk-blk__code-inline")?.textContent).toBe(
      "armada/blocks-schema",
    );
    expect(job!.querySelector("strong")?.textContent).toBe("Block schema");
    expect(car!.textContent).not.toContain("`");
    expect(job!.textContent).not.toContain("*");
    expect(result!.querySelector(".pk-blk__status-dot")).not.toBeNull();
    expect(result!.textContent).toBe("Failed");
    expect(host.querySelector("tbody a")?.textContent).toBe("Plugin manifest");
  });

  it("draws the plan's pull request cards and code in a grid", () => {
    draw(WORKING);
    expect(kinds()).toEqual(
      new Set([
        "prose",
        "callout",
        "heading",
        "table",
        "code",
        "grid",
        "pr",
      ]),
    );
    expect(
      [
        ...host.querySelectorAll(".pk-blk__card-number"),
      ].map((one) => one.textContent),
    ).toEqual([
      "#4245",
      "#4310",
    ]);
  });

  it("draws stacks and surfaces, and says in a line what only the Mac draws", () => {
    draw(LAYOUT);
    expect(kinds()).toEqual(
      new Set([
        "prose",
        "stack",
        "heading",
        "grid",
        "job",
        "pr",
        "chart",
        "diagram",
      ]),
    );
    expect(host.querySelectorAll(".pk-blk__surface")).toHaveLength(3);
    expect(
      [
        ...host.querySelectorAll(".pk-blk__elsewhere"),
      ].map((one) => one.textContent),
    ).toEqual([
      "This chart opens on the Mac.",
      "This block opens on the Mac.",
    ]);
  });

  it("lists its sections for the contents, each by the element a press scrolls to", () => {
    draw(CHECK_BAY);
    const heads = headsOf(newest(CHECK_BAY));
    expect(heads.map((one) => one.text)).toEqual([
      "Queue, live",
      "Jobs on the train",
      "Every check run",
      "How it was measured",
      "Decide",
    ]);
    for (const head of heads) expect(host.querySelector(`#${head.id}`)).not.toBeNull();
  });
});

describe("Send pick on a takes block", () => {
  it("casts the take he chose as his pick, the block's id the vote's, and marks it picked", async () => {
    draw(CHECK_BAY, (block, take) => castPick(machine, "b4", CHECK_BAY, 2, block, take));
    const two = host.querySelector<HTMLInputElement>("input[value='two']")!;
    act(() => two.click());
    const send = [
      ...host.querySelectorAll("button"),
    ].find((one) => one.textContent === "Send pick")!;
    await act(async () => send.click());
    const [, path, init] = vi.mocked(call).mock.calls[0]!;
    expect(path).toBe("/api/sessions/artifacts/vote");
    expect(init?.body as CastPageVote).toEqual({
      session_id: "b4",
      artifact: CHECK_BAY,
      revision: 2,
      vote: "bays",
      result: {
        form: "pick",
        take: "two",
      },
    });
    expect(host.querySelector(".pk-blk__picked")?.textContent).toBe("You picked Two bays");
    expect(send.hasAttribute("disabled")).toBe(true);
  });

  it("keeps his pick and says why where Fleet refuses it", async () => {
    draw(CHECK_BAY, () => Promise.resolve("The Job revised this page."));
    const send = [
      ...host.querySelectorAll("button"),
    ].find((one) => one.textContent === "Send pick")!;
    await act(async () => send.click());
    expect(host.querySelector(".pk-blk__takes .pk-bc__says")?.textContent).toBe(
      "The Job revised this page.",
    );
    expect(host.querySelector(".pk-blk__picked")).toBeNull();
  });
});
