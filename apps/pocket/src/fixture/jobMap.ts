// What `/api/sessions/job_map` serves for the Job `p1`: two working Jobs, one asking and with a Job of its own,
// two queued behind them, two plan groups no Job has been handed, and one merged.

import type { JobMap } from "../wire";

const ago = (now: number, minutes: number) => new Date(now - minutes * 60_000).toISOString();

const STEPS = [
  "Plan",
  "Build",
  "Test",
  "Review",
];

export const phoneMap = (now: number): JobMap => ({
  session_id: "p1",
  places: 3,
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
      id: "q1",
      session_id: "q1",
      parent: "p1",
      title: "Draft screen",
      band: "next",
      state: "queued",
      order: 1,
    },
    {
      id: "q2",
      session_id: "q2",
      parent: "p1",
      title: "Settings sheet",
      band: "next",
      state: "queued",
      order: 2,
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
