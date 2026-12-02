import { describe, expect, it } from "vitest";
import {
  bandsOf,
  conditionSaid,
  dotted,
  droppedAfter,
  elapsedSaid,
  familyBandsOf,
  foldedOf,
  isThis,
  lineOf,
  ownRowsOf,
  stepOf,
  waitedOf,
  waitsOf,
} from "./mapBands";
import { bigMap, childMap, phoneMap } from "./fixture/jobMap";

const NOW = Date.parse("2026-11-30T12:00:00Z");
const map = phoneMap(NOW);
const node = (id: string) => map.nodes.find((one) => one.id === id)!;

describe("bandsOf", () => {
  it("sorts the nodes into the four bands, Next by its queue order", () => {
    const shuffled = {
      ...map,
      nodes: [
        ...map.nodes,
      ].reverse(),
    };
    const bands = bandsOf(shuffled);
    expect(bands.now.map((one) => one.node.title).sort()).toEqual([
      "Environments",
      "Migrate the cache",
      "Test library",
      "Update the changelog",
    ]);
    expect(bands.next.map((node) => node.order)).toEqual([
      1,
      2,
      3,
    ]);
    expect(bands.later.map((node) => node.title).sort()).toEqual([
      "Docs pass",
      "Release notes",
    ]);
    expect(bands.done.map((node) => node.title).sort()).toEqual([
      "Spike the sync engine",
      "Wire the types",
    ]);
  });

  it("nests a Job its starter started inside the starter's box and nowhere else", () => {
    const { now } = bandsOf(map);
    expect(now.find((one) => one.node.id === "c1")?.inside.map((node) => node.id)).toEqual([
      "c3",
    ]);
    expect(now.find((one) => one.node.id === "c2")?.inside).toEqual([]);
    expect(now.some((one) => one.node.id === "c3")).toBe(false);
  });

  it("leaves a grandchild standing in its own band where its starter is not in Now", () => {
    const moved = {
      ...map,
      nodes: map.nodes.map((node) =>
        node.id === "c1"
          ? {
              ...node,
              band: "done" as const,
              state: "ended" as const,
            }
          : node,
      ),
    };
    expect(bandsOf(moved).now.map((one) => one.node.id)).toEqual([
      "c3",
      "c4",
      "c5",
      "c2",
    ]);
  });
});

describe("foldedOf", () => {
  it("names the Job that asks, the newest working Job's step, and a dot per node in band order", () => {
    const folded = foldedOf(map);
    expect(folded.asking?.title).toBe("Environments");
    expect(folded.working).toBe("Test library: Build");
    expect(dotted(map).map((node) => node.id)).toEqual([
      "c1",
      "c3",
      "c4",
      "c5",
      "c2",
      "h1",
      "q1",
      "q2",
      "plan:p1:g3",
      "plan:p1:g4",
      "d1",
      "e1",
    ]);
    expect(folded.dots.map((dot) => dot.kind)).toEqual([
      "asking",
      "working",
      "stuck",
      "paused",
      "working",
      "queued",
      "queued",
      "queued",
      "planned",
      "planned",
    ]);
    expect(folded.done).toBe(true);
    expect(folded.more).toBe(false);
    expect(folded.dots[0]?.label).toBe("Environments, asking");
  });

  it("is bare where nothing asks or runs", () => {
    const folded = foldedOf({
      ...map,
      nodes: map.nodes.filter((node) => node.band === "done"),
    });
    expect(folded.asking).toBeUndefined();
    expect(folded.working).toBeUndefined();
    expect(folded.dots).toHaveLength(0);
    expect(folded.done).toBe(true);
  });

  it("draws no done glyph where nothing is done", () => {
    const folded = foldedOf({
      ...map,
      nodes: map.nodes.filter((node) => node.band !== "done"),
    });
    expect(folded.done).toBe(false);
    expect(folded.dots.length).toBeGreaterThan(0);
  });

  it("gives a working Job with no step its title alone", () => {
    const { track: _, ...bare } = node("c2");
    expect(
      foldedOf({
        ...map,
        nodes: [
          bare,
        ],
      }).working,
    ).toBe("Test library");
  });
});

describe("sixty Jobs on the folded line", () => {
  const big = bigMap(NOW);
  const live = (count: number): typeof big => ({
    ...big,
    nodes: [
      ...Array.from(
        {
          length: count,
        },
        (_, at) => ({
          id: `l${String(at)}`,
          session_id: `l${String(at)}`,
          parent: "big",
          title: `Live ${String(at)}`,
          band: "now" as const,
          state: "working" as const,
        }),
      ),
      ...big.nodes.filter((node) => node.band === "done"),
    ],
  });

  it("folds the done Jobs into one flag and draws a dot for each of the rest", () => {
    expect(big.nodes).toHaveLength(60);
    const folded = foldedOf(big);
    expect(folded.dots).toHaveLength(8);
    expect(folded.dots.some((dot) => dot.kind === "done")).toBe(false);
    expect(folded.done).toBe(true);
    expect(folded.more).toBe(false);
  });

  it("draws at most twelve dots, the done flag and the one that says there are more", () => {
    const folded = foldedOf(live(30));
    expect(folded.dots).toHaveLength(12);
    expect(folded.dots.map((dot) => dot.id)).toEqual(
      Array.from(
        {
          length: 12,
        },
        (_, at) => `l${String(at)}`,
      ),
    );
    expect(folded.done).toBe(true);
    expect(folded.more).toBe(true);
  });

  it("draws no more flag at exactly twelve", () => {
    expect(foldedOf(live(12)).more).toBe(false);
    expect(foldedOf(live(13)).more).toBe(true);
  });

  it("keeps this Job's dot where the cut would drop it, in the twelfth place", () => {
    const folded = foldedOf(live(30), "l25");
    expect(folded.dots).toHaveLength(12);
    expect(folded.dots[11]).toMatchObject({
      id: "l25",
      self: true,
    });
    expect(folded.dots.slice(0, 11).map((dot) => dot.id)).toEqual(
      Array.from(
        {
          length: 11,
        },
        (_, at) => `l${String(at)}`,
      ),
    );
    expect(folded.more).toBe(true);
  });

  it("keeps this Job's dot where it is itself done, and draws no done flag for it alone", () => {
    const only = {
      ...big,
      nodes: big.nodes.filter((node) => node.band !== "done" || node.id === "b-d3"),
    };
    const folded = foldedOf(only, "b-d3");
    expect(folded.dots.at(-1)).toMatchObject({
      id: "b-d3",
      kind: "done",
      self: true,
    });
    expect(folded.done).toBe(false);
    expect(foldedOf(big, "b-d3").done).toBe(true);
  });
});

describe("this Job among the map's Jobs", () => {
  it("rings the dot of the Job the card is drawn in, and no other", () => {
    const { dots } = foldedOf(map, "c2");
    expect(dots.filter((dot) => dot.self).map((dot) => dot.id)).toEqual([
      "c2",
    ]);
    expect(dots.find((dot) => dot.id === "c2")?.label).toBe("Test library, working, this Job");
    expect(dots.find((dot) => dot.id === "c1")?.label).toBe("Environments, asking");
  });

  it("rings a Job drawn inside its starter's box, and none where the Job is not in the map", () => {
    expect(
      foldedOf(map, "c3")
        .dots.filter((dot) => dot.self)
        .map((dot) => dot.id),
    ).toEqual([
      "c3",
    ]);
    expect(foldedOf(map, "elsewhere").dots.some((dot) => dot.self)).toBe(false);
    expect(foldedOf(map).dots.some((dot) => dot.self)).toBe(false);
  });

  it("marks a Job's box by its session, and no box where there is no Job to mark", () => {
    expect(isThis(node("c2"), "c2")).toBe(true);
    expect(isThis(node("c1"), "c2")).toBe(false);
    expect(isThis(node("c2"), undefined)).toBe(false);
    expect(isThis(node("plan:p1:g3"), "plan:p1:g3")).toBe(false);
  });
});

describe("waits", () => {
  it("lists the edges that end at a node and says each condition", () => {
    const edges = waitsOf(map, node("q2"));
    expect(edges.map((edge) => conditionSaid(edge))).toEqual([
      "lands",
      "PR pushed",
    ]);
    expect(waitsOf(map, node("q1"))[0]?.held_on_you).toBe(true);
    expect(waitsOf(map, node("h1"))).toEqual([]);
    expect(
      conditionSaid({
        condition: {
          kind: "group_done",
          group: "g1",
        },
      }),
    ).toBe("group done");
  });
});

describe("what a queued Job waits on", () => {
  it("names the Job waited on and the state it stands in, or the map's own Job with none", () => {
    const [first] = waitsOf(map, node("q2"));
    expect(waitedOf(map, first!, "This Job")).toEqual({
      title: "Test library",
      state: "working",
    });
    const own = waitsOf(map, node("q2"))[1]!;
    expect(waitedOf(map, own, "This Job")).toEqual({
      title: "This Job",
    });
  });
});

describe("the line under a box", () => {
  it("says what each state reads as, with the minutes where Fleet kept them", () => {
    expect(lineOf(node("c2"), NOW)).toEqual({
      tone: "working",
      text: "Writing the round tests · 4m",
    });
    expect(lineOf(node("c4"), NOW)).toEqual({
      tone: "stuck",
      text: "Waiting on the test run · 18m",
    });
    expect(lineOf(node("c5"), NOW)).toEqual({
      tone: "paused",
      text: "Paused by you · 25m",
    });
    expect(lineOf(node("h1"), NOW)).toEqual({
      tone: "held",
      text: "On its start card",
    });
  });

  it("is absent for a Job that asks, is queued, or has done nothing to say", () => {
    expect(lineOf(node("q1"), NOW)).toBeUndefined();
    expect(lineOf(node("d1"), NOW)).toBeUndefined();
    const { activity: _, ...quiet } = node("c2");
    expect(lineOf(quiet, NOW)).toBeUndefined();
  });

  it("gives a paused Job no elapsed where Fleet kept no time, and a stuck one its quiet", () => {
    const { activity: _, ...bare } = node("c5");
    expect(lineOf(bare, NOW)?.text).toBe("Paused by you");
    const { activity: __, ...stuck } = node("c4");
    expect(lineOf(stuck, NOW)?.text).toBe("Nothing happening");
  });
});

describe("steps and time", () => {
  it("reads the step a Job is on", () => {
    expect(stepOf(node("c1"))).toBe("Build");
    expect(stepOf(node("q1"))).toBeUndefined();
  });

  it("says the minutes since the account was written", () => {
    const since = (minutes: number) => new Date(NOW - minutes * 60_000).toISOString();
    expect(elapsedSaid(since(0.2), NOW)).toBe("<1m");
    expect(elapsedSaid(since(4), NOW)).toBe("4m");
    expect(elapsedSaid(since(125), NOW)).toBe("2h");
  });
});

describe("the family card's bands", () => {
  it("puts this Job first in its band and leaves the rest in the order they were", () => {
    const bands = familyBandsOf(map, "c2")!;
    expect(bands.now.map((one) => one.node.id)).toEqual([
      "c2",
      "c1",
      "c4",
      "c5",
    ]);
    expect(familyBandsOf(map, "q2")!.next.map((one) => one.id)).toEqual([
      "q2",
      "h1",
      "q1",
    ]);
    expect(familyBandsOf(map, "e1")!.done.map((one) => one.id)).toEqual([
      "e1",
      "d1",
    ]);
  });

  it("leaves the bands as they are where this Job already comes first", () => {
    expect(familyBandsOf(map, "c1")!.now.map((one) => one.node.id)).toEqual(
      bandsOf(map).now.map((one) => one.node.id),
    );
  });

  it("has none where the map holds no box for the Job", () => {
    expect(familyBandsOf(map, "elsewhere")).toBeUndefined();
  });
});

describe("the rows inside this Job's box", () => {
  const own = childMap(NOW);
  const said = (rows: ReturnType<typeof ownRowsOf>) =>
    rows.map((row) => (row.kind === "done" ? "Done" : `${row.node.id}:${row.line?.text ?? ""}`));

  it("lists the Jobs it started, Now then Next in order then done, each with its one line", () => {
    expect(said(ownRowsOf(own, NOW))).toEqual([
      "c3:Measuring the Draft screen · 2m",
      "c6:Waiting on the test run · 14m",
      "c7:Paused by you",
      "c8:On its start card",
      "c9:",
      "c10:",
      "c11:",
      "c12:Ended, nothing to land",
    ]);
  });

  it("keeps a row for each of three done Jobs and folds more into one Done row", () => {
    const done = (id: string) => ({
      id,
      session_id: id,
      parent: "c1",
      title: id,
      band: "done" as const,
      state: "merged" as const,
    });
    const three = {
      ...own,
      nodes: [
        ...own.nodes.filter((one) => one.band !== "done"),
        done("d1"),
        done("d2"),
        done("d3"),
      ],
    };
    expect(said(ownRowsOf(three, NOW)).slice(-3)).toEqual([
      "d1:",
      "d2:",
      "d3:",
    ]);
    const four = {
      ...three,
      nodes: [
        ...three.nodes,
        done("d4"),
      ],
    };
    expect(said(ownRowsOf(four, NOW)).slice(-2)).toEqual([
      "c10:",
      "Done",
    ]);
  });

  it("draws no row for a Job one of its Jobs started, nor a plan group", () => {
    const rows = ownRowsOf(
      {
        ...own,
        nodes: [
          ...own.nodes,
          {
            id: "gc",
            session_id: "gc",
            parent: "c3",
            title: "Grandchild",
            band: "next",
            state: "queued",
          },
          {
            id: "plan:c1:g1",
            group: "g1",
            parent: "c1",
            title: "Docs",
            band: "later",
            state: "planned",
          },
        ],
      },
      NOW,
    );
    expect(said(rows).some((one) => one.startsWith("gc") || one.startsWith("plan"))).toBe(false);
  });

  it("says the question of a Job that asks", () => {
    const [row] = ownRowsOf(
      {
        ...own,
        nodes: [
          {
            ...own.nodes[0]!,
            state: "asking",
            ask: {
              id: "q",
              text: "Which sheet first?",
            },
          },
        ],
      },
      NOW,
    );
    expect(row?.kind === "job" && row.line?.text).toBe("Which sheet first?");
  });
});

describe("the head's optional parts", () => {
  it("drops one more where a name is cut short, and no more than there are parts", () => {
    expect(droppedAfter(0, true)).toBe(1);
    expect(droppedAfter(1, true)).toBe(2);
    expect(droppedAfter(2, true)).toBe(2);
    expect(droppedAfter(1, true, 1)).toBe(1);
  });

  it("drops none where the names fit", () => {
    expect(droppedAfter(0, false)).toBe(0);
  });
});
