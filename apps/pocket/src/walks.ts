// A Job's native walks as its thread holds them, read as native Bridge reads them (`job_view/walk_card.rs`, `walks_tab.rs`):
// each `window` row where the Job showed one, his `Changes asked on the walk` and `Approved:` messages, and the walk's build.
// The thread draws a card at its end for each walk that still waits on him, and a line where each was shown.

import type { SessionThreadRow } from "./kit/components/compositions/SessionThread/SessionThread";
import type { WalkRead } from "./kit/components/compositions/SessionThread/WalkRow";
import type { Session } from "./kit/screens/draft/sessions";
import type { TakeShots, WaitingItem, WalkBuild } from "./wire";

type Row = Session["rows"][number];

/** Where a native walk's address starts: Fleet plays it in a window of its own, and a web page is not one. */
const NATIVE_WALK = "armada://walk/";

const isNative = (url: string) => url.startsWith(NATIVE_WALK);

function queryOf(address: string, key: string): string | undefined {
  const at = address.indexOf("?");
  if (at < 0) return undefined;
  for (const pair of address.slice(at + 1).split(/[&#]/))
    if (pair.startsWith(`${key}=`) && pair.length > key.length + 1)
      return pair.slice(key.length + 1);
  return undefined;
}

/** The walk an address opens: `?walk=` in a page's address, or the name after `armada://walk/`. */
function walkOf(address: string): string | undefined {
  return (
    queryOf(address, "walk") ??
    (isNative(address) ? address.slice(NATIVE_WALK.length).split(/[?#]/)[0] : undefined)
  );
}

/** Whether two addresses are the one walk: the same address, or the same walk name on either. */
export function sameWalk(one: string, other: string): boolean {
  if (one === other) return true;
  const name = walkOf(one);
  return name !== undefined && walkOf(other) === name;
}

/**
 * Where a walk stands, from its build alone, in this order: the Job still changing it, a build under way, a failed one, then
 * a built walk against the commit his notes were written on. A walk with no build stands as Ready.
 */
export function readOf(build: WalkBuild | undefined): WalkRead {
  if (build === undefined) return "ready";
  const noted = build.noted;
  if (noted?.changing === true) return "changing";
  if (build.state === "building") return noted === undefined ? "building" : "building_changes";
  if (build.state === "failed") return "failed";
  if (noted === undefined) return "ready";
  return noted.on === build.commit ? "no_change" : "ready_again";
}

/** What his Ask for changes from a walk's card sends the Job: the walk's address, then his note. */
const ASKED = "Changes asked on the walk ";

/** What Ask for changes sends the Job: the walk's address, a colon and a blank line, then his note, as native's `asked_text`. */
export const askedText = (url: string, note: string) => `${ASKED}${url}:\n\n${note}`;

/** What Approve sends the Job, which Fleet's `walk_approval` reads: native's `approved`, for a walk with no takes. */
export const approvedText = (url: string) => `Approved: ${url}`;

/** A take's letter, as native's `letter` gives it: A, B, C by the take's place. */
const letterOf = (at: number) => String.fromCharCode(65 + (at % 26));

/** What a take's Approve sends the Job, as native's `approved` for a walk with takes: `Approved A, Pennant: <address>`, which Fleet's `take_pressed` reads. */
export const takeApprovedText = (url: string, at: number, name: string) =>
  `Approved ${letterOf(at)}, ${name}: ${url}`;

/** The walk and his note, where his words are an Ask for changes on a walk. */
export function askedOf(text: string):
  | {
      url: string;
      note: string;
    }
  | undefined {
  if (!text.startsWith(ASKED)) return undefined;
  const rest = text.slice(ASKED.length);
  const cut = rest.indexOf(":\n");
  if (cut < 0) return undefined;
  const url = rest.slice(0, cut);
  if (url === "" || /\s/.test(url)) return undefined;
  return {
    url,
    note: rest.slice(cut + 2).trim(),
  };
}

/** His Approve or Ship it on a walk, and the take where it named one: the line Fleet's `walk_approval` reads. */
function verdictOf(text: string):
  | {
      word: "Approved" | "Shipped";
      url: string;
      take?: string;
    }
  | undefined {
  const found = /^(Approved|Shipped)(?: [A-Z], (.*))?: (\S+)$/.exec(text);
  return found === null
    ? undefined
    : {
        word: found[1] as "Approved" | "Shipped",
        url: found[3]!,
        ...(found[2] === undefined
          ? {}
          : {
              take: found[2],
            }),
      };
}

const yours = (row: Row): string | undefined =>
  row.kind === "message" && row.from.kind === "you" ? row.text : undefined;

type Walked = {
  url: string;
  title: string;
  /** Open: shown, and not approved or closed. */
  waits: boolean;
  build?: WalkBuild;
  brief?: string;
  /** The names of the walk's takes: its card has an Approve for each. */
  takes: readonly string[];
  /** When the Job last showed it. */
  at: string;
};

/** The walks the thread shows, in the order first shown. A walk shown again keeps its place and takes the newest row's facts. */
function walksIn(rows: readonly Row[]): Walked[] {
  const out: Walked[] = [];
  for (const row of rows) {
    if (row.kind !== "window") continue;
    const walked: Walked = {
      url: row.url,
      title: row.title,
      waits: row.ended === undefined,
      ...(row.build === undefined
        ? {}
        : {
            build: row.build,
          }),
      ...(row.brief === undefined
        ? {}
        : {
            brief: row.brief,
          }),
      takes: row.takes ?? [],
      at: row.at,
    };
    const at = out.findIndex((one) => sameWalk(one.url, row.url));
    if (at < 0) out.push(walked);
    else out[at] = walked;
  }
  return out;
}

/** Whether the walk stands as a card: a native one that waits on him and did not fail to build. */
const stands = (walk: Walked) =>
  walk.waits && isNative(walk.url) && readOf(walk.build) !== "failed";

/** Whether he asked for changes on the walk at `url` since it was last shown: his line stands for its card then. */
function askedSinceShown(rows: readonly Row[], url: string): boolean {
  let asked = false;
  for (const row of rows) {
    if (row.kind === "window" && sameWalk(row.url, url)) asked = false;
    const text = yours(row);
    const on = text === undefined ? undefined : askedOf(text);
    if (on !== undefined && sameWalk(on.url, url)) asked = true;
  }
  return asked;
}

/** Whether he approved or shipped the walk at `url` since it was last shown, and which: its card stands answered until Fleet closes it. */
function answeredSinceShown(rows: readonly Row[], url: string): "Approved" | "Shipped" | undefined {
  let answered: "Approved" | "Shipped" | undefined;
  for (const row of rows) {
    if (row.kind === "window" && sameWalk(row.url, url)) answered = undefined;
    const text = yours(row);
    const verdict = text === undefined ? undefined : verdictOf(text);
    if (verdict !== undefined && sameWalk(verdict.url, url)) answered = verdict.word;
  }
  return answered;
}

/** What an answer on a walk names it by: the title the Job gave it, the take where he picked one, never the address. */
function titleOf(url: string, rows: readonly Row[], named?: string): string | undefined {
  const take = named === undefined ? queryOf(url, "take") : undefined;
  for (const row of [
    ...rows,
  ].reverse()) {
    if (row.kind !== "window" || !sameWalk(row.url, url)) continue;
    const title = row.title === "" ? (walkOf(url) ?? row.title) : row.title;
    if (named !== undefined) return `${title} · ${named}`;
    return take === undefined ? title : `${title} · take ${take}`;
  }
  return undefined;
}

/**
 * A row of the thread that is a walk's: the line where the Job showed it, his Ask for changes, and his Approve or Ship it on
 * a walk the thread showed. Anything else is not.
 */
export function walkRowOf(row: Row, rows: readonly Row[]): SessionThreadRow | undefined {
  if (row.kind === "window")
    return {
      id: row.id,
      at: row.at,
      kind: "walk",
      form: "shown",
      title: row.title,
    };
  const text = yours(row);
  if (text === undefined) return undefined;
  const asked = askedOf(text);
  if (asked !== undefined)
    return {
      id: row.id,
      at: row.at,
      kind: "walk",
      form: "asked",
      title: titleOf(asked.url, rows) ?? "a walk",
      note: asked.note,
    };
  const verdict = verdictOf(text);
  const title = verdict === undefined ? undefined : titleOf(verdict.url, rows, verdict.take);
  return verdict === undefined || title === undefined
    ? undefined
    : {
        id: row.id,
        at: row.at,
        kind: "walk",
        form: "did",
        title,
        word: verdict.word,
      };
}

/**
 * The cards the thread ends in, one for each walk that waits on him, in the order they were shown. A walk he asked changes on
 * since it was shown has none: his line in the thread stands for it.
 */
export function walkCardsOf(session: Session): SessionThreadRow[] {
  const rows = session.rows;
  return walksIn(rows)
    .filter((walk) => stands(walk) && !askedSinceShown(rows, walk.url))
    .map((walk): SessionThreadRow => {
      const read = readOf(walk.build);
      const noted = walk.build?.noted;
      const answered = answeredSinceShown(rows, walk.url);
      return {
        id: `walk-card:${walk.url}`,
        at: walk.at,
        kind: "walk",
        form: "card",
        url: walk.url,
        title: walk.title === "" ? (walkOf(walk.url) ?? walk.url) : walk.title,
        read,
        // While the Job changes it for his notes, or once he answered it, the card folds itself to its line.
        folded: read === "changing" || read === "building_changes" || answered !== undefined,
        ...(answered === undefined
          ? {}
          : {
              answered,
            }),
        // Approve, one for each take, and Ask for changes take a press on a built walk he has not answered.
        answerable: answered === undefined && BUILT.includes(read),
        ...(walk.takes.length === 0
          ? {}
          : {
              takes: walk.takes,
            }),
        ...(walk.brief === undefined || walk.brief.trim() === ""
          ? {}
          : {
              brief: walk.brief,
            }),
        ...(noted === undefined
          ? {}
          : {
              noted: noted.at,
            }),
        // A built walk's step pictures, which Fleet serves the phone from the build's own folder. A walk with takes shows each
        // take's own, under its name, in place of the first walk's, so he can tell the takes apart.
        ...(BUILT.includes(read) && takeShotsOf(walk) !== undefined
          ? {
              takeShots: takeShotsOf(walk)!,
            }
          : BUILT.includes(read) && (walk.build?.shots ?? []).length > 0
            ? {
                shots: walk.build!.shots!,
              }
            : {}),
      };
    });
}

/** Each of the walk's takes with the pictures its own play took, in the takes' order, or none where no take has any. */
function takeShotsOf(walk: Walked): TakeShots[] | undefined {
  const kept = walk.build?.take_shots ?? [];
  const named = walk.takes.map((take) => ({
    take,
    shots: kept.find((one) => one.take === take)?.shots ?? [],
  }));
  return named.some((one) => one.shots.length > 0) ? named : undefined;
}

/** The states a card draws its step pictures in: a built walk, not one being built or changed. */
const BUILT: readonly WalkRead[] = [
  "ready",
  "ready_again",
  "no_change",
];

/** Whether a walk the Job waits on is one the thread draws a card for, which stands in for the item. */
export function walkCarded(session: Session, item: WaitingItem): boolean {
  if (item.source !== "walk") return false;
  const url = item.act?.target ?? item.id.replace(/^walk:/, "");
  return walksIn(session.rows).some((walk) => stands(walk) && sameWalk(walk.url, url));
}
