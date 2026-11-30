import { describe, expect, it } from "vitest";
import { bandsOf, conditionSaid, dotted, elapsedSaid, foldedOf, stepOf, waitsOf } from "./mapBands";
import { phoneMap } from "./fixture/jobMap";

const NOW = Date.parse("2026-11-30T12:00:00Z");
const map = phoneMap(NOW);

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
      "Test library",
    ]);
    expect(bands.next.map((node) => node.order)).toEqual([
      1,
      2,
    ]);
    expect(bands.later.map((node) => node.title).sort()).toEqual([
      "Docs pass",
      "Release notes",
    ]);
    expect(bands.done.map((node) => node.title)).toEqual([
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
      "c2",
      "q1",
      "q2",
      "plan:p1:g3",
      "plan:p1:g4",
      "d1",
    ]);
    expect(folded.dots.map((dot) => dot.kind)).toEqual([
      "asking",
      "working",
      "working",
      "queued",
      "queued",
      "planned",
      "planned",
      "done",
    ]);
    expect(folded.dots[0]?.label).toBe("Environments, asking");
  });

  it("is bare where nothing asks or runs", () => {
    const folded = foldedOf({
      ...map,
      nodes: map.nodes.filter((node) => node.band === "done"),
    });
    expect(folded.asking).toBeUndefined();
    expect(folded.working).toBeUndefined();
    expect(folded.dots).toHaveLength(1);
  });

  it("gives a working Job with no step its title alone", () => {
    const { track: _, ...bare } = map.nodes[2]!;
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

describe("waits", () => {
  it("lists the edges that end at a node and says each condition", () => {
    const settings = map.nodes.find((node) => node.id === "q2")!;
    const edges = waitsOf(map, settings);
    expect(edges.map((edge) => conditionSaid(edge))).toEqual([
      "lands",
      "PR pushed",
    ]);
    expect(waitsOf(map, map.nodes.find((node) => node.id === "q1")!)[0]?.held_on_you).toBe(true);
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

describe("steps and time", () => {
  it("reads the step a Job is on", () => {
    expect(stepOf(map.nodes[0]!)).toBe("Build");
    expect(stepOf(map.nodes[3]!)).toBeUndefined();
  });

  it("says the minutes since the account was written", () => {
    const since = (minutes: number) => new Date(NOW - minutes * 60_000).toISOString();
    expect(elapsedSaid(since(0.2), NOW)).toBe("<1m");
    expect(elapsedSaid(since(4), NOW)).toBe("4m");
    expect(elapsedSaid(since(125), NOW)).toBe("2h");
  });
});
