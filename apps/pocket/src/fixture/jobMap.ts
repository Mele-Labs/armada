// What `/api/sessions/job_map` serves for the Job `p1`: one Job asking and with a Job of its own working inside it,
// one stuck, one paused and one working; one held on its start card and two queued behind others, one of them
// on a Job that waits on the person; two plan groups no Job has been handed; one merged and one ended.

import type { JobMap, JobMapNode } from "../wire";

const ago = (now: number, minutes: number) => new Date(now - minutes * 60_000).toISOString();

const STEPS = [
  "Plan",
  "Build",
  "Test",
  "Review",
];

export const phoneMap = (now: number): JobMap => ({
  session_id: "p1",
  places: 4,
  nodes: [
    {
      id: "c1",
      session_id: "c1",
      parent: "p1",
      title: "Environments",
      band: "now",
      state: "asking",
      track: {
        steps: STEPS,
        current: 1,
      },
      ask: {
        id: "base-image",
        text: "Which base image does the preview build on?",
      },
      pull: {
        number: 4182,
        state: "running",
      },
    },
    {
      id: "c3",
      session_id: "c3",
      parent: "c1",
      title: "Measure on a phone",
      band: "now",
      state: "working",
      track: {
        steps: STEPS,
        current: 2,
      },
      activity: {
        text: "Measuring the Draft screen",
        since: ago(now, 2),
      },
    },
    {
      id: "c4",
      session_id: "c4",
      parent: "p1",
      title: "Migrate the cache",
      band: "now",
      state: "stuck",
      track: {
        steps: STEPS,
        current: 2,
      },
      activity: {
        text: "Waiting on the test run",
        since: ago(now, 18),
      },
    },
    {
      id: "c5",
      session_id: "c5",
      parent: "p1",
      title: "Update the changelog",
      band: "now",
      state: "paused",
      track: {
        steps: STEPS,
        current: 0,
      },
      activity: {
        text: "Reading the release notes",
        since: ago(now, 25),
      },
    },
    {
      id: "c2",
      session_id: "c2",
      parent: "p1",
      title: "Test library",
      band: "now",
      state: "working",
      track: {
        steps: STEPS,
        current: 1,
      },
      activity: {
        text: "Writing the round tests",
        since: ago(now, 4),
      },
      pull: {
        number: 4190,
        state: "passed",
      },
    },
    {
      id: "h1",
      session_id: "h1",
      parent: "p1",
      title: "Release branch",
      band: "next",
      state: "held",
      order: 1,
    },
    {
      id: "q1",
      session_id: "q1",
      parent: "p1",
      title: "Draft screen",
      band: "next",
      state: "queued",
      order: 2,
    },
    {
      id: "q2",
      session_id: "q2",
      parent: "p1",
      title: "Settings sheet",
      band: "next",
      state: "queued",
      order: 3,
    },
    {
      id: "plan:p1:g3",
      group: "g3",
      parent: "p1",
      title: "Docs pass",
      band: "later",
      state: "planned",
    },
    {
      id: "plan:p1:g4",
      group: "g4",
      parent: "p1",
      title: "Release notes",
      band: "later",
      state: "planned",
    },
    {
      id: "d1",
      session_id: "d1",
      parent: "p1",
      title: "Wire the types",
      band: "done",
      state: "merged",
      pull: {
        number: 4170,
        state: "merged",
      },
    },
    {
      id: "e1",
      session_id: "e1",
      parent: "p1",
      title: "Spike the sync engine",
      band: "done",
      state: "ended",
    },
  ],
  edges: [
    {
      from: "c1",
      to: "q1",
      condition: {
        kind: "ends",
      },
      met: false,
      held_on_you: true,
    },
    {
      from: "c2",
      to: "q2",
      condition: {
        kind: "pr_lands",
      },
      met: false,
      held_on_you: false,
    },
    {
      from: "p1",
      to: "q2",
      condition: {
        kind: "pr_pushed",
      },
      met: true,
      held_on_you: false,
    },
  ],
});

/**
 * What `/api/sessions/job_map` serves for the Job `c1`, which another Job started and which started Jobs of its own:
 * one working, one stuck, one paused, one held on its start card, two queued and two done, so its view draws one card,
 * the tree, with these inside its box.
 */
export const childMap = (now: number): JobMap => ({
  session_id: "c1",
  places: 2,
  nodes: [
    {
      id: "c3",
      session_id: "c3",
      parent: "c1",
      title: "Measure on a phone",
      band: "now",
      state: "working",
      track: {
        steps: STEPS,
        current: 2,
      },
      activity: {
        text: "Measuring the Draft screen",
        since: ago(now, 2),
      },
    },
    {
      id: "c6",
      session_id: "c6",
      parent: "c1",
      title: "Cut the sheet's shadows",
      band: "now",
      state: "stuck",
      activity: {
        text: "Waiting on the test run",
        since: ago(now, 14),
      },
    },
    {
      id: "c7",
      session_id: "c7",
      parent: "c1",
      title: "Check the keyboard on a phone",
      band: "now",
      state: "paused",
    },
    {
      id: "c8",
      session_id: "c8",
      parent: "c1",
      title: "Draft screen copy",
      band: "next",
      state: "held",
      order: 1,
    },
    {
      id: "c9",
      session_id: "c9",
      parent: "c1",
      title: "Send button states",
      band: "next",
      state: "queued",
      order: 2,
    },
    {
      id: "c10",
      session_id: "c10",
      parent: "c1",
      title: "Discard confirmation",
      band: "next",
      state: "queued",
      order: 3,
    },
    {
      id: "c11",
      session_id: "c11",
      parent: "c1",
      title: "Wire the Draft types",
      band: "done",
      state: "merged",
      pull: {
        number: 4175,
        state: "merged",
      },
    },
    {
      id: "c12",
      session_id: "c12",
      parent: "c1",
      title: "Spike the keyboard",
      band: "done",
      state: "ended",
    },
  ],
  edges: [],
});

/**
 * What `/api/sessions/job_map` serves for the Job `big`, which started sixty: 52 done, three running, one asking,
 * two queued behind them (one of them `s1`, the Job a phone opens) and two plan groups no Job has been handed.
 */
export const bigMap = (now: number): JobMap => {
  const node = (
    id: string,
    band: "now" | "next" | "later" | "done",
    state: JobMapNode["state"],
    extra: Partial<JobMapNode> = {},
  ): JobMapNode => ({
    id,
    session_id: id,
    parent: "big",
    title: `Job ${id}`,
    band,
    state,
    ...extra,
  });
  return {
    session_id: "big",
    places: 4,
    nodes: [
      node("b-run1", "now", "working", {
        title: "Move the slot pool",
        track: {
          steps: STEPS,
          current: 1,
        },
        activity: {
          text: "Writing the pool tests",
          since: ago(now, 3),
        },
      }),
      node("b-run2", "now", "working", {
        title: "Move the lease table",
      }),
      node("b-run3", "now", "working", {
        title: "Move the walk engine's queue",
      }),
      node("b-ask", "now", "asking", {
        title: "Move the store",
        ask: {
          id: "b-ask-1",
          text: "Which table does the store move to first?",
        },
      }),
      node("b-q1", "next", "queued", {
        title: "Move the logs",
        order: 1,
      }),
      node("s1", "next", "queued", {
        title: "Move the walk engine",
        order: 2,
      }),
      {
        id: "plan:big:g1",
        group: "g1",
        parent: "big",
        title: "Docs pass",
        band: "later",
        state: "planned",
      },
      {
        id: "plan:big:g2",
        group: "g2",
        parent: "big",
        title: "Release notes",
        band: "later",
        state: "planned",
      },
      ...Array.from(
        {
          length: 52,
        },
        (_, at) =>
          node(`b-d${String(at + 1)}`, "done", "merged", {
            title: `Move table ${String(at + 1)}`,
          }),
      ),
    ],
    edges: [],
  };
};
