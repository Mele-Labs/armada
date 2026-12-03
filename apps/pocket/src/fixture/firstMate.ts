// The fixture's first mates: Armada's on the studio Mac with four items in two areas, its thread, a Record of thirteen acts, held
// starts, notes, errands, a reminder and a whole contract; a lead with three phases and a Job under it; and two more projects'
// first mates, one past its daily cap and one off. Added to the studio Mac by the fixture server alone (`markWaiting`), so the
// lists the tests count are unchanged. Every first mate route answers here, saves and undo included.

import type {
  BringsExample,
  Errand,
  FirstMateAct,
  FirstMateContract,
  FirstMateNote,
  FirstMateReminder,
  HeldStart,
  LaterWaiting,
  SendSessionMessageBody,
  SessionRecord,
  SessionRow,
  SessionThread,
  WaitingItem,
} from "../wire";

import type { PhoneSession } from "../gateway";
import type { Answered, Posted } from "./gateway";
import { type FixtureMac, HARNESS } from "./wire";

export const MATE = "fm1";
export const LEAD = "ld1";
const PROJECT = "armada";

const ago = (now: number, minutes: number) => new Date(now - minutes * 60_000).toISOString();

const json = (value: unknown, status = 200): Answered => ({
  status,
  type: "application/json",
  body: JSON.stringify(value),
});
const said = (status: number, sentence: string): Answered => ({
  status,
  type: "text/plain",
  body: sentence,
});

/** The first mates' world, held on the studio Mac once it is seeded. */
export type Mates = {
  contracts: Record<string, FirstMateContract>;
  examples: Record<string, BringsExample[]>;
  errands: Record<string, Errand[]>;
  reminders: Record<string, FirstMateReminder[]>;
  acts: Record<string, FirstMateAct[]>;
  starts: Record<string, HeldStart[]>;
  notes: FirstMateNote[];
};

const listed = (session: Omit<PhoneSession, "held" | "kind">): PhoneSession => ({
  held: false,
  kind: "hosted",
  last_turn_at: session.waiting_since ?? session.started_at,
  ...session,
});

/** The Jobs the list holds for them: three first mates, a lead and its Job, and a Job in each of the other two projects. */
export function mateJobs(now: number): PhoneSession[] {
  return [
    listed({
      id: MATE,
      title: "First mate",
      repository: "armada",
      project: "Armada",
      project_id: PROJECT,
      first_mate: true,
      waiting: true,
      working: false,
      started_at: ago(now, 600),
      waiting_since: ago(now, 4),
    }),
    listed({
      id: LEAD,
      title: "Pocket sync",
      repository: "armada",
      project: "Armada",
      project_id: PROJECT,
      waiting: false,
      working: true,
      started_at: ago(now, 300),
      lead: {
        goal: "Phones keep working offline and catch up when back.",
        phases: [
          {
            title: "Sync model",
            state: "landed",
            tasks: [
              {
                title: "Sync model types",
                state: "landed",
              },
            ],
          },
          {
            title: "Offline queue",
            state: "building",
            tasks: [
              {
                title: "Queue store",
                state: "building",
              },
              {
                title: "Replay on reconnect",
                state: "building",
              },
              {
                title: "Queue limits",
                state: "next",
              },
            ],
          },
          {
            title: "Push relay",
            state: "next",
            tasks: [],
          },
        ],
      },
    }),
    listed({
      id: "ld2",
      title: "Queue store",
      repository: "armada",
      project: "Armada",
      project_id: PROJECT,
      from: {
        id: LEAD,
        title: "Pocket sync",
      },
      waiting: false,
      working: true,
      standing: "working",
      step: "build",
      now: "Writing the queue's store",
      started_at: ago(now, 120),
    }),
    listed({
      id: "fm2",
      title: "First mate",
      repository: "store",
      project: "Store",
      project_id: "store",
      first_mate: true,
      waiting: true,
      working: false,
      started_at: ago(now, 900),
    }),
    listed({
      id: "st1",
      title: "Claims expire after a week",
      repository: "store",
      project: "Store",
      project_id: "store",
      waiting: false,
      working: true,
      standing: "working",
      started_at: ago(now, 45),
    }),
    listed({
      id: "fm3",
      title: "First mate",
      repository: "docs",
      project: "Docs",
      project_id: "docs",
      first_mate: true,
      waiting: false,
      working: false,
      started_at: ago(now, 2000),
    }),
    listed({
      id: "dc1",
      title: "Index the journeys",
      repository: "docs",
      project: "Docs",
      project_id: "docs",
      waiting: false,
      working: false,
      standing: "idle",
      started_at: ago(now, 300),
    }),
  ];
}

function record(
  now: number,
  id: string,
  title: string,
  project: string,
  extra: Partial<SessionRecord> = {},
): SessionRecord {
  return {
    id,
    harness: HARNESS,
    origin: "bridge",
    manifest_id: project,
    cwd: `/Users/user/${project}`,
    title,
    state: "live",
    started_at: ago(now, 600),
    last_seen_at: ago(now, 1),
    usage: {},
    attachments: [],
    hosted: {
      turn: {
        state: "idle",
      },
      mode: "auto",
      running: true,
      project,
    },
    ...extra,
  };
}

let made = 0;
const message = (
  now: number,
  minutes: number,
  from: "you" | "agent",
  text: string,
  talk?: string,
): SessionRow => ({
  kind: "message",
  id: `fm-row-${made++}`,
  at: ago(now, minutes),
  from: {
    kind: from,
  },
  text,
  ...(talk === undefined
    ? {}
    : {
        talk,
      }),
});

const tool = (now: number, minutes: number, text: string): SessionRow => ({
  kind: "tool",
  id: `fm-row-${made++}`,
  at: ago(now, minutes),
  text,
});

const item = (
  now: number,
  id: string,
  text: string,
  order: number,
  options: string[],
  extra: Partial<WaitingItem> = {},
): WaitingItem => ({
  id,
  text,
  since: ago(now, 4 + order * 10),
  source: "agent",
  act: {
    kind: "answer",
    target: id,
  },
  options: options.map((label) => ({
    label,
  })),
  order,
  ...extra,
});

/** The first mates' threads, by session. */
export function mateThreads(now: number): Record<string, SessionThread> {
  const mate = record(now, MATE, "First mate", PROJECT, {
    waiting_for: [
      item(
        now,
        "fm-clash",
        "Land Trim the Drone pool before Index the librarian's gists?",
        1,
        [
          "Land Trim the Drone pool first",
          "Land the gists index first",
          "Put both on one branch",
        ],
        {
          area: "Fleet",
          about_jobs: [
            "a1",
            "m5",
          ],
          read: "Both write the pool's lease table. The pool is ready and the index is not; it loses half a day to rebase.",
        },
      ),
      item(
        now,
        "fm-rows",
        "Move the phone's Job rows from 8 px to 12 px apart?",
        2,
        [
          "Move to 12 px",
          "Keep 8 px",
        ],
        {
          area: "Pocket",
          about_jobs: [
            "m3",
          ],
          read: "The Jobs list on the Mac already uses 12 px. I would move them.",
        },
      ),
      item(
        now,
        "fm-switch",
        "Answer simple asks ran on Try for ten days with nothing undone. Move it to On?",
        3,
        [
          "Move it to On",
          "Keep it on Try",
        ],
        {
          area: "Fleet",
        },
      ),
      item(
        now,
        "fm-skip",
        "What should the nightly run leave out while the Drone pool moves?",
        4,
        [],
        {
          area: "Fleet",
          about_jobs: [
            "a1",
          ],
          read: "The pool's move takes the bays the nightly run uses until about 02:00.",
        },
      ),
    ],
  });
  const lead = record(now, LEAD, "Pocket sync", PROJECT);
  lead.hosted!.turn = {
    state: "working",
  };
  return {
    [MATE]: {
      session: mate,
      rows: [
        message(now, 300, "you", "Is the toast pile done?"),
        tool(now, 299.5, "list_jobs project=armada state=landed"),
        message(now, 299, "agent", "It landed this morning.", "fm-old"),
        message(now, 60, "you", "Did the nightly build pass?"),
        tool(now, 59.5, "get_health"),
        message(now, 59, "agent", "It did, in 41 minutes. Nothing failed.", ""),
        tool(now, 34, "waiting_for Land Trim the Drone pool before Index the librarian's gists?"),
        tool(now, 24, "waiting_for Move the phone's Job rows from 8 px to 12 px apart?"),
        tool(now, 14, "waiting_for Answer simple asks ran on Try for ten days. Move it to On?"),
        tool(
          now,
          12,
          "waiting_for What should the nightly run leave out while the Drone pool moves?",
        ),
        message(now, 9, "you", "How long is the rebase for the gists index?"),
        tool(now, 8.6, "message_job Index the librarian's gists: how long is your rebase?"),
        message(
          now,
          8,
          "agent",
          "I asked it. Its lease code changes in three places, about half a day.",
          "fm-clash",
        ),
      ],
    },
    [LEAD]: {
      session: lead,
      rows: [
        message(now, 50, "you", "Hold Push relay until the sync model lands."),
        message(
          now,
          49,
          "agent",
          "Held. Push relay starts once the sync model lands. I told the first mate.",
        ),
      ],
    },
    ld2: {
      session: record(now, "ld2", "Queue store", PROJECT, {
        started: {
          by: {
            id: LEAD,
            title: "Pocket sync",
          },
        },
      }),
      rows: [
        message(now, 120, "you", "Build the offline queue's store."),
      ],
    },
    fm2: {
      session: record(now, "fm2", "First mate", "store", {
        waiting_for: [
          item(now, "fm2-cap", "Raise today's token cap to finish the claims Job?", 1, [
            "Raise it to 6M",
            "Leave it",
          ]),
        ],
      }),
      rows: [],
    },
    st1: {
      session: record(now, "st1", "Claims expire after a week", "store"),
      rows: [],
    },
    fm3: {
      session: record(now, "fm3", "First mate", "docs"),
      rows: [],
    },
    dc1: {
      session: record(now, "dc1", "Index the journeys", "docs"),
      rows: [],
    },
  };
}

function act(
  now: number,
  id: string,
  minutes: number,
  operation: string,
  job: string | undefined,
  words: string,
  extra: Partial<FirstMateAct> = {},
): FirstMateAct {
  return {
    id,
    project: PROJECT,
    at: ago(now, minutes),
    operation,
    ...(job === undefined
      ? {}
      : {
          job,
        }),
    words,
    outcome: "done",
    ...extra,
  };
}

const contract = (project: string, extra: Partial<FirstMateContract>): FirstMateContract => ({
  project,
  on: true,
  switches: [
    {
      name: "answer_simple_asks",
      mode: "trial",
    },
    {
      name: "nudge_stuck_jobs",
      mode: "acting",
    },
    {
      name: "fold_duplicate_work",
      mode: "off",
    },
  ],
  nights: "keep_running",
  ...extra,
});

const example = (
  now: number,
  line: string,
  would_bring: string,
  would_not: string,
): BringsExample => ({
  line,
  would_bring,
  would_not,
  written_at: ago(now, 300),
});

const note = (
  now: number,
  id: string,
  title: string,
  minutes: number,
  settled: FirstMateNote["settled"] | undefined,
  project = PROJECT,
): FirstMateNote => ({
  id,
  kind: "annotation",
  title,
  words: "",
  session_id: "",
  job_title: "",
  project,
  held_at: ago(now, minutes),
  ...(settled === undefined
    ? {}
    : {
        settled,
      }),
});

export function mateWorld(now: number): Mates {
  const by = MATE;
  return {
    contracts: {
      [PROJECT]: contract(PROJECT, {
        words:
          "Bring me UI and wire changes, and anything that changes how a Job lands. Settle the rest.\nPause Jobs at 22:30 on weeknights.",
        brings: [
          "ui",
          "wire",
          "Anything that changes how a Job lands",
        ],
        pinned_paths: [
          "crates/ipc/**",
          "packages/tokens/**",
        ],
        rules: [
          "Never approve a look",
          "Ask before merging anything that touches the wire",
        ],
        daily_tokens: 4_000_000,
        nights: {
          pause_at: {
            at: "22:30",
          },
        },
        building_cap: 4,
        saved_at: ago(now, 1440),
      }),
      store: contract("store", {
        name: "Store mate",
        brings: [
          "database",
        ],
        daily_tokens: 2_000_000,
        past_cap_since: ago(now, 40),
      }),
      docs: contract("docs", {
        on: false,
      }),
    },
    examples: {
      [PROJECT]: [
        example(
          now,
          "ui",
          "A Job that moves the Jobs list's rows apart",
          "A Job that renames a test",
        ),
        example(
          now,
          "wire",
          "A new field on the phone's session row",
          "A field kept inside Fleet alone",
        ),
        example(
          now,
          "Anything that changes how a Job lands",
          "A change to the merge queue's order",
          "A Job's own pull request description",
        ),
      ],
    },
    errands: {
      [PROJECT]: [
        {
          id: "e1",
          project: PROJECT,
          words: "Hold the gists index until Trim the Drone pool lands",
          until: "when Trim the Drone pool lands",
          state: "open",
          set_at: ago(now, 200),
        },
        {
          id: "e2",
          project: PROJECT,
          words: "Close stale branches, Fridays",
          every: "Fridays",
          state: "open",
          set_at: ago(now, 3000),
        },
        {
          id: "e3",
          project: PROJECT,
          words: "Pause everything until the migration lands",
          state: "ended",
          set_at: ago(now, 5000),
          ended_at: ago(now, 4000),
          ended_why: "The migration landed.",
        },
      ],
    },
    reminders: {
      [PROJECT]: [
        {
          id: "r1",
          project: PROJECT,
          words: "Check the Pocket build on the phone",
          next_at: new Date(now + 120 * 60_000).toISOString(),
          set_at: ago(now, 30),
          for_him: true,
        },
        {
          id: "r2",
          project: PROJECT,
          words: "Read the nightly build",
          next_at: new Date(now + 900 * 60_000).toISOString(),
          daily: true,
          daily_at: "07:30",
          set_at: ago(now, 150),
        },
      ],
    },
    acts: {
      [PROJECT]: [
        act(
          now,
          "a01",
          400,
          "set_hold",
          undefined,
          "Nothing lands on Pocket until the toast pile is in",
          {
            undone_at: ago(now, 380),
          },
        ),
        act(now, "a02", 380, "tell_session", "m5", "Rebase on main", {
          outcome: "refused",
          why: "That Job has ended",
        }),
        act(now, "a03", 360, "start_another_session", "ld2", "Queue store"),
        act(now, "a04", 300, "approve", "a1", ""),
        act(
          now,
          "a05",
          260,
          "tell_session",
          "m4",
          "Keep the lamp on the leading edge; the clash is settled.",
        ),
        act(now, "a06", 230, "pause_session", "m2", ""),
        act(
          now,
          "a07",
          200,
          "lift_hold",
          undefined,
          "Hold the gists index until Trim the Drone pool lands",
        ),
        act(now, "a08", 150, "set_reminder", undefined, "Read the nightly build", {
          detail: "07:30",
        }),
        act(now, "a09", 120, "settle_start", LEAD, "Queued past the cap of 4, Push relay", {
          detail: "queued",
        }),
        act(now, "a10", 80, "command_started_sessions", "m2", "Run it after the build lands", {
          detail: "answer",
        }),
        act(now, "a11", 50, "tell_session", LEAD, "Hold Push relay until the sync model lands."),
        act(now, "a12", 20, "answer", "m5", ""),
        act(now, "a13", 10, "settle_start", "a1", "Pool metrics page", {
          detail: "dropped",
        }),
      ],
    },
    starts: {
      [PROJECT]: [
        {
          id: "s1",
          project: PROJECT,
          job: LEAD,
          title: "Push relay",
          message: "Relay pushes through the store.",
          held_at: ago(now, 120),
          state: "queued",
          outcome: {
            kind: "queued",
          },
          settled_at: ago(now, 120),
        },
        {
          id: "s2",
          project: PROJECT,
          job: "m4",
          title: "Lamp colours in the docs",
          message: "Write down the lamp colours.",
          held_at: ago(now, 6),
          state: "held",
        },
        {
          id: "s3",
          project: PROJECT,
          job: "a1",
          title: "Pool metrics page",
          message: "A page of the pool's metrics.",
          held_at: ago(now, 12),
          state: "settled",
          outcome: {
            kind: "dropped",
            reason: "The Cockpit already shows them.",
          },
          settled_at: ago(now, 10),
        },
      ],
    },
    notes: [
      note(now, "n1", "The toast covers the message box", 400, {
        outcome: {
          kind: "job",
          session_id: "ld2",
        },
        at: ago(now, 395),
        by,
      }),
      note(now, "n2", "Settings rows sit too close", 300, {
        outcome: {
          kind: "issue",
          reference: "armada-b71c",
        },
        at: ago(now, 298),
        by,
      }),
      note(now, "n3", "Pin numbers skip after a done note", 200, {
        outcome: {
          kind: "dropped",
          reason: "Fixed by #4250",
        },
        at: ago(now, 199),
        by,
      }),
      note(now, "n4", "Pocket should show leads", 90, {
        outcome: {
          kind: "held",
        },
        at: ago(now, 89),
        by,
      }),
      note(now, "n5", "The merge line chip flickers again", 30, {
        outcome: {
          kind: "merged_into",
          note: "n0",
        },
        at: ago(now, 29),
        by,
      }),
      note(now, "n6", "Claims list scrolls past its end", 40, undefined, "store"),
    ],
  };
}

/** Seeds the first mates on a Mac whose list `markWaiting` gave them, once. */
export function seedMates(mac: FixtureMac): void {
  if (mac.mates !== undefined || !mac.live.some((one) => one.first_mate === true)) return;
  const now = Date.now();
  mac.mates = mateWorld(now);
  Object.assign(mac.threads, mateThreads(now));
}

/** A first mate route, a Later, or a message to a first mate or the lead, answered; undefined for any other call. */
export function mateAnswered(
  mac: FixtureMac,
  posted: Posted[],
  method: string,
  path: string,
  body: string,
): Answered | undefined {
  const mates = mac.mates;
  if (mates === undefined) return undefined;
  const sent = body === "" ? {} : (JSON.parse(body) as Record<string, unknown>);
  if (method === "GET" && path === "/api/first_mate/notes")
    return json({
      notes: mates.notes,
    });
  if (method === "POST" && path === "/api/sessions/waiting/later") {
    posted.push({
      path,
      body: sent,
    });
    const later = sent as unknown as LaterWaiting;
    const thread = mac.threads[later.session_id];
    const items = thread?.session.waiting_for ?? [];
    const moved = items.find((one) => one.id === later.id);
    if (thread === undefined || moved === undefined)
      return said(409, "The Job no longer waits on this.");
    const last = Math.max(...items.map((one) => one.order ?? 0));
    moved.order = last + 1;
    moved.why = "You put it off for later.";
    return json(thread.session);
  }
  if (method === "POST" && path === "/api/sessions/message") {
    const message = sent as unknown as SendSessionMessageBody;
    const thread = mac.threads[message.session_id];
    if (thread === undefined || (message.session_id !== MATE && message.session_id !== LEAD))
      return undefined;
    posted.push({
      path,
      body: sent,
    });
    const now = Date.now();
    const at = new Date(now).toISOString();
    thread.rows.push({
      kind: "message",
      id: `fm-row-${made++}`,
      at,
      from: {
        kind: "you",
      },
      text: message.text,
    });
    if (message.session_id === LEAD) {
      // The lead does what it answers: Queue limits starts building beside Replay on reconnect.
      const lead = mac.live.find((one) => one.id === LEAD)?.lead;
      const task = lead?.phases[1]?.tasks.find((one) => one.title === "Queue limits");
      const starts = task?.state === "next";
      if (task !== undefined) task.state = "building";
      thread.rows.push({
        kind: "message",
        id: `fm-row-${made++}`,
        at,
        from: {
          kind: "agent",
        },
        text: starts
          ? "Queue limits starts now, beside Replay on reconnect. I told the first mate."
          : "Noted. I told the first mate.",
      });
      return json(thread.session);
    }
    // Its reply joins the talk of the item on his screen as he sent, which Fleet stamps on it (`join_talk`).
    const talk = message.on_screen ?? "";
    thread.rows.push({
      kind: "message",
      id: `fm-row-${made++}`,
      at,
      from: {
        kind: "agent",
      },
      text:
        talk === ""
          ? "Noted. Nothing waits on it now."
          : "Noted. I will ask the Jobs and come back on this.",
      talk,
    });
    return json(thread.session);
  }
  const route = /^\/api\/projects\/project\/([^/]+)\/first_mate(\/.*)?$/.exec(path);
  if (route === null) return undefined;
  const project = decodeURIComponent(route[1]!);
  const rest = route[2] ?? "";
  const held = mates.contracts[project];
  if (held === undefined) return said(404, "No project has that id on this Mac.");
  if (method === "GET")
    switch (rest) {
      case "":
        return json(held);
      case "/brings_examples":
        return json({
          examples: (mates.examples[project] ?? []).filter((one) =>
            (held.brings ?? []).includes(one.line),
          ),
        });
      case "/errands":
        return json({
          errands: mates.errands[project] ?? [],
        });
      case "/reminders":
        return json({
          reminders: mates.reminders[project] ?? [],
        });
      case "/acts":
        return json({
          acts: mates.acts[project] ?? [],
        });
      case "/starts":
        return json({
          starts: mates.starts[project] ?? [],
        });
    }
  if (method === "POST") {
    posted.push({
      path,
      body: sent,
    });
    if (rest === "") {
      const saved: FirstMateContract = {
        ...(sent as unknown as FirstMateContract),
        project,
        saved_at: new Date().toISOString(),
      };
      delete saved.past_cap_since;
      if (held.past_cap_since !== undefined && saved.daily_tokens === held.daily_tokens)
        saved.past_cap_since = held.past_cap_since;
      mates.contracts[project] = saved;
      return json(saved);
    }
    const undo = /^\/acts\/([^/]+)\/undo$/.exec(rest);
    if (undo !== null) {
      const done = (mates.acts[project] ?? []).find(
        (one) => one.id === decodeURIComponent(undo[1]!),
      );
      if (done === undefined) return said(404, "The first mate made no such act.");
      if (done.undone_at !== undefined)
        return json(
          {
            code: "fleet.act_undone",
            message: "That was undone already.",
          },
          409,
        );
      done.undone_at = new Date().toISOString();
      return json(done);
    }
  }
  return said(404, "Not found.");
}
