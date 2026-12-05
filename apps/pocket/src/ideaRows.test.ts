import { describe, expect, it } from "vitest";

import type { IdeaMove, ProjectRow } from "./wire";

import { byStage, ideasOf, movedOf, projectOf, STAGES } from "./ideaRows";

const task = (id: string, stage?: string, extra: object = {}): ProjectRow =>
  ({
    kind: "task",
    id,
    manifest_id: "armada",
    title: id,
    notes: "",
    state: "open",
    ...(stage === undefined
      ? {}
      : {
          stage,
        }),
    ...extra,
  }) as ProjectRow;

describe("byStage", () => {
  it("lists the stages in the order an idea moves, and none that holds nothing", () => {
    const groups = byStage(
      ideasOf([
        task("a", "done"),
        task("b", "building"),
        task("c", "idea"),
        task("d", "building"),
      ]),
    );
    expect(groups.map((one) => one.stage)).toEqual([
      "idea",
      "building",
      "done",
    ]);
    expect(groups[1]?.ideas.map((one) => one.id)).toEqual([
      "b",
      "d",
    ]);
  });

  it("puts an idea with no stage, or one this app does not know, in Idea", () => {
    const groups = byStage(
      ideasOf([
        task("a"),
        task("b", "frozen"),
      ]),
    );
    expect(groups.map((one) => one.stage)).toEqual([
      "idea",
    ]);
    expect(groups[0]?.ideas).toHaveLength(2);
  });

  it("leaves a linked issue out", () => {
    const rows = [
      {
        kind: "issue",
        id: "x",
        manifest_id: "armada",
        issue: "7",
      } as ProjectRow,
    ];
    expect(ideasOf(rows)).toEqual([]);
  });

  it("orders Done last", () => {
    expect(STAGES.at(-1)).toBe("done");
  });
});

describe("movedOf", () => {
  const at = "2026-12-05T10:00:00.000Z";
  const now = Date.parse(at) + 3 * 3_600_000;
  const by = (value: IdeaMove["by"]): IdeaMove => ({
    id: "m",
    from: "idea",
    to: "shaping",
    by: value,
    at,
  });

  it("says who moved it, then how long ago", () => {
    expect(
      movedOf(
        by({
          kind: "person",
        }),
        now,
      ),
    ).toMatch(/^You, /);
    expect(
      movedOf(
        by({
          kind: "fleet",
          fact: {
            kind: "in_build",
            build: "b",
          },
        }),
        now,
      ),
    ).toMatch(/^Fleet, /);
    expect(
      movedOf(
        by({
          kind: "job",
          holder: {
            session_id: "s",
            title: "Design it",
          },
        }),
        now,
      ),
    ).toMatch(/^Design it, /);
  });

  it("says nothing of an idea never moved", () => {
    expect(movedOf(undefined, now)).toBe("");
  });
});

describe("projectOf", () => {
  const mac = (origin: string, paired: boolean, live: object[]) =>
    ({
      machine: {
        origin,
      },
      paired,
      live,
    }) as never;

  it("names the project a Job in it carries the id of", () => {
    const macs = [
      mac("http://a", true, [
        {
          project: "Armada",
          project_id: "armada",
        },
      ]),
    ];
    expect(projectOf(macs, "Armada")).toEqual({
      origin: "http://a",
      project: "armada",
    });
  });

  it("names none for a project no Job is in", () => {
    expect(
      projectOf(
        [
          mac("http://a", true, [
            {
              project: "Docs",
            },
          ]),
        ],
        "Docs",
      ),
    ).toBeUndefined();
    expect(
      projectOf(
        [
          mac("http://a", false, [
            {
              project: "Armada",
              project_id: "x",
            },
          ]),
        ],
        "Armada",
      ),
    ).toBeUndefined();
  });
});
