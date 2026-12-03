// A project's first mate on the phone, as native's `jobs/first_mate.rs` and `first_mate/record.rs` read it: its routes on the
// Mac, how the thread splits into the item's talk and the plain conversation, and what each act of its Record says and needs
// to be undone. `.armada/documents/first-mate-bridge.html`, approved 2 and 3 Dec 2026.

import { useEffect, useState } from "react";

import type {
  FirstMateAct,
  FirstMateContract,
  FirstMateNote,
  HeldStart,
  SessionRow,
  WaitingItem,
} from "./wire";

import { getJson, refusal } from "./client";
import { onChange } from "./fleet";
import type { Machine } from "./machines";

/** A first mate's routes, under its project. */
export const mateRoute = (project: string, rest = "") =>
  `/api/projects/project/${encodeURIComponent(project)}/first_mate${rest}`;
export const NOTES_ROUTE = "/api/first_mate/notes";
export const LATER_ROUTE = "/api/sessions/waiting/later";

export type Read<T> = {
  value?: T;
  error?: string;
};

/** One read of the Mac, read again when its stream says something changed, and by `again`. Nothing is read without a Mac. */
export function useRead<T>(
  machine: Machine | undefined,
  path: string | undefined,
): [
  Read<T>,
  () => void,
  (value: T) => void,
] {
  const [read, setRead] = useState<Read<T>>({});
  const [epoch, setEpoch] = useState(0);
  useEffect(() => {
    if (machine === undefined) return;
    return onChange((origin) => {
      if (origin === machine.origin) setEpoch((was) => was + 1);
    });
  }, [
    machine?.origin,
  ]);
  useEffect(() => {
    if (machine === undefined || path === undefined) return;
    let gone = false;
    getJson<T>(machine, path).then(
      (value) =>
        !gone &&
        setRead({
          value,
        }),
      (why) =>
        !gone &&
        setRead((was) => ({
          ...was,
          error: refusal(why, machine),
        })),
    );
    return () => {
      gone = true;
    };
  }, [
    machine?.origin,
    path,
    epoch,
  ]);
  return [
    read,
    () => setEpoch((was) => was + 1),
    (value) =>
      setRead({
        value,
      }),
  ];
}

/** The first mate's own colours, by the contract's `accent`: blank is its own, each other a design-system token. Native's `COLOURS`. */
export const COLOURS = [
  {
    accent: "",
    said: "Violet",
  },
  {
    accent: "kind-setup",
    said: "Teal",
  },
  {
    accent: "kind-gate",
    said: "Rose",
  },
  {
    accent: "kind-delivery",
    said: "Green",
  },
] as const;

/** Its accent where the contract names one of the colours, else its own. */
export const accentOf = (contract: FirstMateContract | undefined): string =>
  COLOURS.some((one) => one.accent === contract?.accent) ? (contract?.accent ?? "") : "";

/** What its row and its view are called: the contract's name, else its session's title, else First mate. */
export const mateName = (contract: FirstMateContract | undefined, title: string | undefined) =>
  contract?.name?.trim() || title?.trim() || "First mate";

/** An item's read, the Jobs it is about and its area: the item's own, else the first mate's reading of it. */
export const readOf = (item: WaitingItem) => item.read ?? item.first_mate?.read;
export const aboutOf = (item: WaitingItem) => item.about_jobs ?? item.first_mate?.about_jobs ?? [];
export const areaOf = (item: WaitingItem) => item.area ?? item.first_mate?.area;

/** The areas for the chips: those of its items, in the items' order. */
export function areasOf(items: readonly WaitingItem[]): string[] {
  const areas: string[] = [];
  for (const area of broughtOf(items, undefined).map(areaOf))
    if (area !== undefined && !areas.includes(area)) areas.push(area);
  return areas;
}

/** The items it brings: the chosen area's first, then its order, Later's last (Fleet moves those to the end itself). */
export function broughtOf(items: readonly WaitingItem[], area: string | undefined): WaitingItem[] {
  const key = (item: WaitingItem) => [
    area !== undefined && areaOf(item) !== undefined && areaOf(item) !== area ? 1 : 0,
    item.order ?? 0,
  ];
  return [
    ...items,
  ].sort((a, b) => {
    const [ka, kb] = [
      key(a),
      key(b),
    ];
    return ka[0]! - kb[0]! || ka[1]! - kb[1]!;
  });
}

/** One message between him and the first mate, with the talk Fleet stamped on it: an item's id, or empty for the plain conversation. */
export type Said = {
  mine: boolean;
  words: string;
  talk?: string;
};

export function saidOf(rows: readonly SessionRow[]): Said[] {
  return rows.flatMap((row): Said[] => {
    if (row.kind !== "message") return [];
    if (row.from.kind !== "you" && row.from.kind !== "agent") return [];
    return [
      {
        mine: row.from.kind === "you",
        words: row.text,
        ...(row.talk === undefined
          ? {}
          : {
              talk: row.talk,
            }),
      },
    ];
  });
}

/** The first mate's replies in the plain conversation. */
export const plainReplies = (said: readonly Said[]) =>
  said.filter((one) => !one.mine && one.talk === "").length;

export type Talk = {
  mine: boolean;
  words: string;
}[];

/**
 * The thread split into the talk of `item` and the plain conversation, native's `sorted`. A reply goes where Fleet stamped it,
 * and one with no stamp stays under the item; his words go with the reply after them, and with the talk on screen (`aside` for
 * the plain one) where none answered yet. Talk of another item, one settled before, is left out.
 */
export function sorted(
  said: readonly Said[],
  item: string | undefined,
  aside: boolean,
): {
  about: Talk;
  plain: Talk;
} {
  const joined: (string | undefined)[] = said.map(() => undefined);
  let next: string | undefined;
  for (let at = said.length - 1; at >= 0; at--) {
    const one = said[at]!;
    if (!one.mine) next = one.talk ?? item ?? "";
    joined[at] = next ?? (aside ? "" : (item ?? ""));
  }
  const about: Talk = [];
  const plain: Talk = [];
  said.forEach((one, at) => {
    const talk = joined[at];
    const words = {
      mine: one.mine,
      words: one.words,
    };
    if (talk === "") plain.push(words);
    else if (talk !== undefined && talk === item) about.push(words);
  });
  return {
    about,
    plain,
  };
}

/** What an Undo of an act needs from him, by its operation, as `undo_first_mate_act` has them. */
export type Needs = "nothing" | "answer" | "choice" | "never";

export function needsOf(act: FirstMateAct): Needs {
  switch (act.operation) {
    case "pause_session":
    case "wait_on_job":
    case "set_hold":
    case "lift_hold":
    case "tell_session":
      return "nothing";
    // A start it folded, dropped or queued goes back to held; one it started or filed is past undoing.
    case "settle_start":
      return [
        "folded",
        "dropped",
        "queued",
      ].includes(act.detail ?? "")
        ? "nothing"
        : "never";
    case "command_started_sessions":
    case "answer":
    case "approve":
      return "answer";
    case "start_another_session":
      return "choice";
    default:
      return "never";
  }
}

/** Whether he can still undo the act: Fleet did it, he has not undone it, and its operation has an Undo. */
export const undoable = (act: FirstMateAct) =>
  act.outcome === "done" && act.undone_at === undefined && needsOf(act) !== "never";

const clock = (at: Date) =>
  at.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });

/** When something was, as the Record says it: the time today, else the day and the time. */
export function whenOf(rfc: string): string {
  const at = new Date(rfc);
  if (Number.isNaN(at.getTime())) return "";
  const today = new Date().toDateString() === at.toDateString();
  return today
    ? clock(at)
    : `${at.toLocaleDateString([], {
        weekday: "short",
      })} ${clock(at)}`;
}

/** When a wake comes, from the `at` or `daily_at` it was set with. */
const wakeAt = (detail: string) => {
  const at = new Date(detail);
  return Number.isNaN(at.getTime()) || !detail.includes("T")
    ? `every day at ${detail}`
    : `at ${clock(at)}`;
};

/** The act as one line, by its operation, native's `line`. */
export function lineOf(act: FirstMateAct, titled: string | undefined): string {
  const job = titled ?? "a Job";
  const words = act.words.trim();
  switch (act.operation) {
    case "tell_session":
      return `Told ${job}: ${words}`;
    case "command_started_sessions":
      return `Answered ${job} for you: ${words}`;
    case "answer":
      return `Answered ${job} for you`;
    case "approve":
      return `Approved for you in ${job}`;
    case "set_hold":
      return `Held: ${words}`;
    case "lift_hold":
      return `Lifted the hold: ${words}`;
    case "start_another_session":
      return act.outcome === "done" ? `Started ${words}` : "Started a Job";
    case "pause_session":
      return `Paused ${job}`;
    case "resume_session":
      return `Resumed ${job}`;
    case "wait_on_job":
      return `Made ${job} wait`;
    case "stop_session":
      return `Stopped ${job}'s turn`;
    case "settle_start":
      switch (act.detail) {
        case "queued":
          return words.startsWith("Queued") ? words : `Queued past the cap, ${words}`;
        case "started":
          return `Started ${words}, for ${job}`;
        case "allowed":
          return `Let ${job} start ${words}`;
        case "folded":
          return `Folded ${words} into a running Job, for ${job}`;
        case "filed":
          return `Filed ${words}, for ${job}`;
        case "dropped":
          return `Dropped ${words}, for ${job}`;
        default:
          return `Settled ${words}, for ${job}`;
      }
    case "set_reminder":
      return act.detail === undefined
        ? `Set itself a wake: ${words}`
        : `Set itself a wake ${wakeAt(act.detail)}: ${words}`;
    case "drop_reminder":
      return `Dropped a wake: ${words}`;
    default: {
      const said = act.operation.replaceAll("_", " ");
      return `${said.slice(0, 1).toUpperCase()}${said.slice(1)}, ${job}`;
    }
  }
}

/** A note's outcome as one line, native's `outcome_line`. */
export function outcomeLine(note: FirstMateNote, titleOf: (id: string) => string | undefined) {
  const outcome = note.settled?.outcome;
  if (outcome === undefined)
    return note.lapsed_at === undefined
      ? "With the first mate"
      : "The first mate did not take it up; it went on as usual";
  switch (outcome.kind) {
    case "job":
      return `The first mate sent it to ${titleOf(outcome.session_id) ?? "a Job"}`;
    case "issue":
      return `The first mate filed it as ${outcome.reference}`;
    case "held":
      return "The first mate kept it for later";
    case "dropped":
      return `The first mate dropped it: ${outcome.reason}`;
    case "merged_into":
      return "The first mate folded it into an earlier note";
  }
}

/** A start it holds, as the Record lists it: one still waiting on it, or one it queued past the cap. */
export const heldNow = (start: HeldStart) => start.state === "held" || start.state === "queued";

/** When he last looked at the Record, per project: the catch-up holds what came after. */
export const seenKey = (project: string) => `first-mate:seen:${project}`;
/** The talk box's draft, per first mate. */
export const talkKey = (session: string) => `first-mate:talk:${session}`;
