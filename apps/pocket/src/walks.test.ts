import { describe, expect, it } from "vitest";

import { walksJob } from "./fixture/walks";
import { sessionOfThread } from "./thread";
import { askedOf, readOf, sameWalk, walkCardsOf, walkCarded } from "./walks";
import type { WaitingItem, WalkBuild } from "./wire";

const built = (more: Partial<WalkBuild>): WalkBuild => ({
  state: "ready",
  commit: "3f9c2ab",
  at: "2026-12-04T09:00:00Z",
  ...more,
});
const noted = (on: string, changing: boolean) => ({
  noted: {
    at: "2026-12-04T09:00:00Z",
    on,
    changing,
  },
});

describe("where a walk stands", () => {
  it("reads as native's read_of does", () => {
    expect(readOf(undefined)).toBe("ready");
    expect(readOf(built({}))).toBe("ready");
    expect(
      readOf(
        built({
          state: "building",
        }),
      ),
    ).toBe("building");
    expect(
      readOf(
        built({
          state: "failed",
        }),
      ),
    ).toBe("failed");
    expect(
      readOf(
        built({
          state: "building",
          ...noted("1a2b3c4", false),
        }),
      ),
    ).toBe("building_changes");
    expect(readOf(built(noted("3f9c2ab", true)))).toBe("changing");
    expect(readOf(built(noted("1a2b3c4", false)))).toBe("ready_again");
    expect(readOf(built(noted("3f9c2ab", false)))).toBe("no_change");
  });

  it("knows his Ask for changes, and one walk under two addresses", () => {
    expect(askedOf("Changes asked on the walk armada://walk/keys:\n\nMake it one line.")).toEqual({
      url: "armada://walk/keys",
      note: "Make it one line.",
    });
    expect(askedOf("Changes asked on the walk two words:\n\nNo.")).toBeUndefined();
    expect(sameWalk("armada://walk/keys", "http://127.0.0.1:5173/?walk=keys")).toBe(true);
    expect(sameWalk("armada://walk/keys", "armada://walk/band")).toBe(false);
  });
});

describe("the cards a thread ends in", () => {
  const session = sessionOfThread(walksJob(Date.parse("2026-12-04T12:00:00Z")).thread);

  it("draws one card a walk from its newest showing, and none for a walk asked on since, failed, ended or a page", () => {
    const cards = walkCardsOf(session);
    expect(cards.map((one) => (one.kind === "walk" ? one.title : one.kind))).toEqual([
      "Needs you band",
      "Job rail",
      "Waiting card",
      "Account page",
      "Side chat",
      "Pane split",
    ]);
    expect(cards[0]).toMatchObject({
      form: "card",
      read: "ready",
      folded: false,
    });
  });

  it("stands for the walk's waiting item, and not for a page's or an ended walk's", () => {
    const item = (target: string) =>
      ({
        id: `walk:${target}`,
        text: "",
        since: "",
        source: "walk",
        act: {
          kind: "walk",
          target,
        },
      }) as WaitingItem;
    expect(walkCarded(session, item("armada://walk/needs-band"))).toBe(true);
    expect(walkCarded(session, item("http://127.0.0.1:5173/?walk=phone-home"))).toBe(false);
    expect(walkCarded(session, item("armada://walk/slot-pool"))).toBe(false);
  });
});
