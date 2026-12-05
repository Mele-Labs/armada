// A Job that showed native walks in every state its thread's card draws. Its own file, so the fixtures other branches add at
// the end of `wire.ts` do not meet it there.

import type { SessionRow, SessionThread } from "../wire";
import type { PhoneSession } from "../gateway";
import { ago, message, phone, record, WINDOW, type FixtureMedia } from "./wire";

export const WALKS_JOB = "w1";

/**
 * A Job that showed native walks in every state its thread's card draws: building, ready with the Job's line, changing for
 * his notes, building his changes, ready again, built with no change; one he asked changes on, one shown again after, one he
 * approved and Fleet closed, one he approved that Fleet has not closed yet, one he shipped, one whose build failed, and a web
 * page, which plays in the Mac's browser and has no card. The built ones carry step pictures, which `files` serves from
 * `fixture/media/`.
 */
export function walksJob(now: number): {
  listed: PhoneSession;
  thread: SessionThread;
  files: Record<string, FixtureMedia>;
} {
  const listed = phone({
    id: WALKS_JOB,
    title: "Walk the native Needs you band",
    repository: "armada",
    kind: "hosted",
    waiting: true,
    working: false,
    started_at: ago(now, 120),
    waiting_since: ago(now, 3),
    context_tokens: 140_000,
    context_window: WINDOW,
  });
  const commit = "3f9c2ab";
  const walk = (
    id: string,
    minutes: number,
    name: string,
    title: string,
    build: Record<string, unknown> | undefined,
    more: Record<string, unknown> = {},
  ): SessionRow =>
    ({
      kind: "window",
      id,
      at: ago(now, minutes),
      title,
      url: `armada://walk/${name}`,
      ...(build === undefined
        ? {}
        : {
            build: {
              commit,
              at: ago(now, minutes),
              ...build,
            },
          }),
      ...more,
    }) as unknown as SessionRow;
  const noted = (minutes: number, on: string, changing: boolean) => ({
    noted: {
      at: ago(now, minutes),
      on,
      changing,
    },
  });
  // Each step's picture, where a build keeps it on the Mac, and the fixture file served for it.
  const shots = (
    name: string,
    steps: readonly (readonly [
      say: string,
      file: string,
    ])[],
  ) =>
    steps.map(([say, file], at) => ({
      say,
      picture: `/Users/user/Library/Application Support/Armada/walk-builds/armada/shots/${commit}/${name}/${String(at + 1)}.png`,
      file,
    }));
  const band = shots("needs-band", [
    [
      "The band is one line, with the Job's title cut short",
      "landscape.jpg",
    ],
    [
      "The chip stays on the right at a narrow width",
      "portrait.jpg",
    ],
    [
      "",
      "landscape.jpg",
    ],
  ]);
  const chat = shots("side-chat", [
    [
      "Side chat opens beside the thread",
      "portrait.jpg",
    ],
    [
      "It answers without the Job seeing",
      "landscape.jpg",
    ],
  ]);
  const split = shots("pane-split", [
    [
      "The panes split at the middle",
      "landscape.jpg",
    ],
  ]);
  const held = (taken: ReturnType<typeof shots>) => ({
    shots: taken.map(({ say, picture }) => ({
      say,
      picture,
    })),
  });
  return {
    listed,
    files: Object.fromEntries(
      [
        ...band,
        ...chat,
        ...split,
      ].map(({ picture, file }) => [
        picture,
        {
          file,
        },
      ]),
    ),
    thread: {
      session: record(now, WALKS_JOB, listed.title!, 120, {
        waiting_for: [
          {
            id: "walk:armada://walk/needs-band",
            text: "Needs you band",
            since: ago(now, 3),
            source: "walk",
            act: {
              kind: "walk",
              target: "armada://walk/needs-band",
            },
          },
          {
            id: "walk:http://127.0.0.1:5173/?walk=phone-home",
            text: "Phone home page",
            since: ago(now, 4),
            source: "walk",
            act: {
              kind: "walk",
              target: "http://127.0.0.1:5173/?walk=phone-home",
            },
          },
        ],
      }),
      rows: [
        message("w1-1", ago(now, 118), "you", "Walk me through the Needs you band on the Mac."),
        walk(
          "w1-2",
          110,
          "slot-pool",
          "Slot pool",
          {
            state: "ready",
          },
          {
            ended_at: ago(now, 100),
          },
        ),
        message("w1-3", ago(now, 100), "you", "Approved: armada://walk/slot-pool"),
        walk(
          "w1-4",
          98,
          "plan-usage",
          "Plan usage rings",
          {
            state: "ready",
          },
          {
            ended_at: ago(now, 95),
          },
        ),
        message("w1-5", ago(now, 95), "you", "Shipped: armada://walk/plan-usage"),
        walk("w1-6", 90, "needs-band", "Needs you band", {
          state: "ready",
        }),
        message(
          "w1-7",
          ago(now, 85),
          "you",
          "Changes asked on the walk armada://walk/needs-band:\n\nThe band is too tall at two rows. Make it one line, and keep the chip on the right.",
        ),
        walk("w1-8", 80, "toast-pile", "Toast pile", {
          state: "ready",
        }),
        message(
          "w1-9",
          ago(now, 70),
          "you",
          "Changes asked on the walk armada://walk/toast-pile:\n\nStack the toasts from the bottom.",
        ),
        walk("w1-10", 60, "failed-build", "Settings overlay", {
          state: "failed",
          why: "error[E0425]: cannot find value `look` in this scope",
        }),
        walk("w1-11", 50, "job-rail", "Job rail", {
          state: "building",
        }),
        walk("w1-12", 45, "waiting-card", "Waiting card", {
          state: "ready",
          ...noted(40, commit, true),
        }),
        walk("w1-13", 35, "account-page", "Account page", {
          state: "building",
          ...noted(36, "1a2b3c4", false),
        }),
        walk("w1-14", 25, "side-chat", "Side chat", {
          state: "ready",
          ...held(chat),
          ...noted(30, "1a2b3c4", false),
        }),
        walk("w1-15", 15, "pane-split", "Pane split", {
          state: "ready",
          ...held(split),
          ...noted(20, commit, false),
        }),
        walk("w1-15b", 12, "toggle-row", "Toggle row", {
          state: "ready",
          ...held(split),
        }),
        message("w1-15c", ago(now, 11), "you", "Approved: armada://walk/toggle-row"),
        {
          kind: "window",
          id: "w1-16",
          at: ago(now, 4),
          title: "Phone home page",
          url: "http://127.0.0.1:5173/?walk=phone-home",
        },
        message(
          "w1-17",
          ago(now, 3),
          "agent",
          "The band is one line now. It waits on you on the Mac.",
        ),
        walk(
          "w1-18",
          3,
          "needs-band",
          "Needs you band",
          {
            state: "ready",
            ...held(band),
          },
          {
            brief:
              "The band is one line at every width, with the chip on the right. Look at it beside a long Job title.",
          },
        ),
      ],
    },
  };
}
