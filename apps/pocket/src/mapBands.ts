// The map of the Jobs below one Job: read from the Mac that holds it, read again when that Mac's stream
// reports a change, and sorted into the card's bands. The pure parts are here; `JobMap.tsx` draws them.

import { useEffect, useRef, useState } from "react";
import type { JobMap, JobMapEdge, JobMapNode, JobMapState } from "./wire";
import { getJson } from "./client";
import { onChange } from "./fleet";
import type { Machine } from "./machines";

/** A node standing in the Now band, and the Jobs its Job started that are drawn inside its box. */
export type Placed = {
  node: JobMapNode;
  inside: JobMapNode[];
};

export type Bands = {
  now: Placed[];
  next: JobMapNode[];
  later: JobMapNode[];
  done: JobMapNode[];
};

const byOrder = (a: JobMapNode, b: JobMapNode) =>
  (a.order ?? Number.MAX_SAFE_INTEGER) - (b.order ?? Number.MAX_SAFE_INTEGER);

/**
 * The nodes sorted into the card's four bands, each in the order Fleet sent them, Next by its queue order. A node
 * whose starter is a node of the Now band stands inside that starter's box; any other stands in its own band.
 */
export function bandsOf(map: JobMap): Bands {
  const nowIds = new Set(
    map.nodes
      .filter((node) => node.band === "now" && node.session_id !== undefined)
      .map((node) => node.session_id as string),
  );
  const nested = (node: JobMapNode) =>
    node.band === "now" && node.parent !== map.session_id && nowIds.has(node.parent);
  return {
    now: map.nodes
      .filter((node) => node.band === "now" && !nested(node))
      .map((node) => ({
        node,
        inside: map.nodes.filter((one) => nested(one) && one.parent === node.session_id),
      })),
    next: map.nodes.filter((node) => node.band === "next").sort(byOrder),
    later: map.nodes.filter((node) => node.band === "later"),
    done: map.nodes.filter((node) => node.band === "done"),
  };
}

/**
 * The parent's bands for the family card, with the Job the card is drawn in first in its own band, where its box
 * spans the grid. Undefined where the map holds no such Job. A Job drawn inside another's box is not it: its
 * own Jobs stand in its box, from its own map.
 */
export function familyBandsOf(map: JobMap, self: string): Bands | undefined {
  const bands = bandsOf(map);
  const first = <T>(list: T[], is: (one: T) => boolean): T[] => {
    const at = list.findIndex(is);
    return at < 1
      ? list
      : [
          list[at]!,
          ...list.slice(0, at),
          ...list.slice(at + 1),
        ];
  };
  const here = (node: JobMapNode) => isThis(node, self);
  if (!map.nodes.some(here)) return undefined;
  return {
    now: first(bands.now, (one) => here(one.node)),
    next: first(bands.next, here),
    later: bands.later,
    done: first(bands.done, here),
  };
}

/** The most done Jobs of its own the box keeps a row for; past them they are one `Done` row. */
export const MAX_OWN_DONE = 3;

export type OwnRow =
  | {
      kind: "job";
      node: JobMapNode;
      line?: Line;
    }
  | {
      kind: "done";
    };

/**
 * The compact rows under `JOBS IT STARTED` in this Job's box: the Jobs it started, Now then Next in order, then its
 * done Jobs, which fold into one `Done` row past `MAX_OWN_DONE`. A Job one of its Jobs started stands in that
 * Job's own map, and a plan group no Job has been handed is no Job it started.
 */
export function ownRowsOf(own: JobMap, now: number): OwnRow[] {
  const bands = bandsOf(own);
  const mine = (node: JobMapNode) =>
    node.session_id !== undefined && node.parent === own.session_id;
  const row = (node: JobMapNode): OwnRow => {
    const line = ownLineOf(node, now);
    return {
      kind: "job",
      node,
      ...(line === undefined
        ? {}
        : {
            line,
          }),
    };
  };
  const done = bands.done.filter(mine);
  return [
    ...bands.now
      .map((one) => one.node)
      .filter(mine)
      .map(row),
    ...bands.next.filter(mine).map(row),
    ...(done.length > MAX_OWN_DONE
      ? [
          {
            kind: "done" as const,
          },
        ]
      : done.map(row)),
  ];
}

/** The nodes in the order the folded line draws their dots: band by band, a Job's own Jobs after it. */
export function dotted(map: JobMap): JobMapNode[] {
  const bands = bandsOf(map);
  return [
    ...bands.now.flatMap((one) => [
      one.node,
      ...one.inside,
    ]),
    ...bands.next,
    ...bands.later,
    ...bands.done,
  ];
}

/** What a dot is drawn as: the five the line names, and the states that read as one of them or as their own. */
export type DotKind =
  | "working"
  | "stuck"
  | "asking"
  | "paused"
  | "queued"
  | "planned"
  | "done"
  | "ended";

export const dotOf = (state: JobMapState): DotKind =>
  state === "held" ? "queued" : state === "merged" ? "done" : state;

const STATE_SAID: Record<JobMapState, string> = {
  working: "working",
  stuck: "stuck",
  asking: "asking",
  paused: "paused",
  held: "on its start card",
  queued: "queued",
  planned: "planned",
  merged: "merged",
  ended: "ended",
};
export const stateSaid = (state: JobMapState) => STATE_SAID[state];

/** The step a node's workflow is on, where Fleet has read one. */
export const stepOf = (node: JobMapNode): string | undefined =>
  node.track?.current === undefined ? undefined : node.track.steps[node.track.current];

/** Whether a node is the Job the card is drawn in: the ring on its dot, the mark and tint on its box. */
export const isThis = (node: JobMapNode, self: string | undefined): boolean =>
  self !== undefined && node.session_id === self;

/** The most dots the folded line draws; the Jobs past them are the one ellipsis. */
export const MAX_DOTS = 12;

export type Folded = {
  /** The first node asking the person. */
  asking?: JobMapNode;
  /** The newest working node: `Test library: Build`. */
  working?: string;
  dots: {
    id: string;
    kind: DotKind;
    label: string;
    /** This is the Job the card is drawn in. */
    self?: true;
  }[];
  /** Done Jobs stand as one glyph after the dots; none where no Job is done. */
  done: boolean;
  /** Live Jobs past the dots' cap stand as one ellipsis. */
  more: boolean;
};

export function foldedOf(map: JobMap, self?: string): Folded {
  const asking = map.nodes.find((node) => node.state === "asking");
  const newest = [
    ...map.nodes,
  ]
    .reverse()
    .find((node) => node.state === "working" || node.state === "stuck");
  const step = newest === undefined ? undefined : stepOf(newest);
  return {
    ...(asking === undefined
      ? {}
      : {
          asking,
        }),
    ...(newest === undefined
      ? {}
      : {
          working: step === undefined ? newest.title : `${newest.title}: ${step}`,
        }),
    ...foldedDots(map, self),
  };
}

/**
 * The folded line's dots: one for each Job that is not done, in band order, at most `MAX_DOTS`, with this Job's
 * dot in the last place where the cut would drop it. The done Jobs are a flag, drawn as one glyph. This Job's
 * own dot stays where it is itself done, so the ring is always there.
 */
function foldedDots(map: JobMap, self?: string): Pick<Folded, "dots" | "done" | "more"> {
  const all = dotted(map);
  const finished = all.filter((node) => node.band === "done");
  const own = finished.find((node) => isThis(node, self));
  const live = [
    ...all.filter((node) => node.band !== "done"),
    ...(own === undefined
      ? []
      : [
          own,
        ]),
  ];
  const kept = live.slice(0, MAX_DOTS);
  const last = live.findIndex((node) => isThis(node, self));
  if (last >= MAX_DOTS) kept[MAX_DOTS - 1] = live[last]!;
  return {
    dots: kept.map((node) => ({
      id: node.id,
      kind: dotOf(node.state),
      label: `${node.title}, ${stateSaid(node.state)}${isThis(node, self) ? ", this Job" : ""}`,
      ...(isThis(node, self)
        ? {
            self: true as const,
          }
        : {}),
    })),
    done: finished.some((node) => node !== own),
    more: live.length > MAX_DOTS,
  };
}

/** The head's optional parts, in the order they give way: the question, then `Started by`. */
export const HEAD_PARTS = 2;

/**
 * How many of the head's optional parts to drop after a measure: one more where a name is cut short, and no
 * more than there are parts. A part drops whole, never cut through its glyph.
 */
export const droppedAfter = (
  dropped: number,
  clipped: boolean,
  parts: number = HEAD_PARTS,
): number => (clipped && dropped < parts ? dropped + 1 : dropped);

export type Line = {
  tone: "working" | "stuck" | "paused" | "held";
  text: string;
};

/**
 * The one line under a box's steps, for every state but asking, which draws its question and an Answer.
 * Where Fleet kept no time of the turn, the line has no elapsed.
 */
export function lineOf(node: JobMapNode, now: number): Line | undefined {
  const since = node.activity?.since === undefined ? "" : elapsedSaid(node.activity.since, now);
  const timed = (said: string) => (since === "" ? said : `${said} · ${since}`);
  switch (node.state) {
    case "held":
      return {
        tone: "held",
        text: "On its start card",
      };
    case "paused":
      return {
        tone: "paused",
        text: timed("Paused by you"),
      };
    case "stuck":
      return {
        tone: "stuck",
        text: timed(node.activity?.text ?? "Nothing happening"),
      };
    case "working":
      return node.activity === undefined
        ? undefined
        : {
            tone: "working",
            text: timed(node.activity.text),
          };
    default:
      return undefined;
  }
}

/**
 * The one line of a compact row: what `lineOf` says, the question of a Job that asks, and for a Job that ended
 * with nothing to land, that. A done Job with a pull request says nothing here: its number stands beside it.
 */
export function ownLineOf(node: JobMapNode, now: number): Line | undefined {
  if (node.state === "asking" && node.ask !== undefined)
    return {
      tone: "working",
      text: node.ask.text,
    };
  if (node.state === "ended" && node.pull === undefined)
    return {
      tone: "paused",
      text: "Ended, nothing to land",
    };
  return lineOf(node, now);
}

/** The Job an edge waits on: its title, and its state where it is a node of the map rather than the map's own Job. */
export function waitedOf(
  map: JobMap,
  edge: JobMapEdge,
  ownTitle: string,
): {
  title: string;
  state?: JobMapState;
} {
  const node = map.nodes.find((one) => one.session_id === edge.from);
  return node === undefined
    ? {
        title: ownTitle,
      }
    : {
        title: node.title,
        state: node.state,
      };
}

/** What an edge's condition is called on its arrow. */
export function conditionSaid(edge: Pick<JobMapEdge, "condition">): string {
  switch (edge.condition.kind) {
    case "ends":
      return "ends";
    case "pr_pushed":
      return "PR pushed";
    case "pr_lands":
      return "lands";
    case "group_done":
      return "group done";
    case "task_done":
      return "task done";
  }
}

/** The edges that end at a node, in the order Fleet sent them. */
export const waitsOf = (map: JobMap, node: JobMapNode): JobMapEdge[] =>
  map.edges.filter((edge) => edge.to === node.id);

/** How long ago a turn's account was written, to whole minutes: `<1m`, `4m`, `2h`. */
export function elapsedSaid(since: string, now: number): string {
  const at = Date.parse(since);
  if (Number.isNaN(at)) return "";
  const minutes = Math.floor(Math.max(0, now - at) / 60_000);
  if (minutes < 1) return "<1m";
  if (minutes < 60) return `${minutes}m`;
  return `${Math.floor(minutes / 60)}h`;
}

const path = (id: string) => `/api/sessions/job_map?session_id=${encodeURIComponent(id)}`;

export type MapRead = {
  map?: JobMap;
  /** The first read has not answered. */
  loading: boolean;
};

/** Gives the stream's burst of changes a moment, as the lists do, before the map is read again. */
const SETTLE_MS = 300;

/**
 * The Job's map, read when the Job opens and again on every change its Mac's stream reports, and on a resync.
 * A Mac whose Gateway has no such route, or a Job it holds no map of, leaves `map` absent.
 */
export function useJobMap(machine: Machine, id: string): MapRead {
  const [read, setRead] = useState<MapRead>({
    loading: true,
  });
  const [epoch, setEpoch] = useState(0);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => {
    const off = onChange((origin) => {
      if (origin !== machine.origin) return;
      clearTimeout(timer.current);
      timer.current = setTimeout(() => setEpoch((was) => was + 1), SETTLE_MS);
    });
    return () => {
      off();
      clearTimeout(timer.current);
    };
  }, [
    machine.origin,
    id,
  ]);
  useEffect(() => {
    let gone = false;
    getJson<JobMap>(machine, path(id)).then(
      (map) =>
        !gone &&
        setRead({
          map,
          loading: false,
        }),
      () =>
        !gone &&
        setRead((was) => ({
          ...(was.map === undefined
            ? {}
            : {
                map: was.map,
              }),
          loading: false,
        })),
    );
    return () => {
      gone = true;
    };
  }, [
    machine.origin,
    machine.deviceId,
    id,
    epoch,
  ]);
  return read;
}

const openKey = (machine: Machine, id: string) => `pocket:${machine.origin}:${id}:map`;

/** Whether the person left the card open on this Job; `undefined` where he never opened or closed it. */
export function rememberedOpen(machine: Machine, id: string): boolean | undefined {
  try {
    const said = localStorage.getItem(openKey(machine, id));
    return said === null ? undefined : said === "open";
  } catch {
    return undefined;
  }
}

export function rememberOpen(machine: Machine, id: string, open: boolean): void {
  try {
    localStorage.setItem(openKey(machine, id), open ? "open" : "closed");
  } catch {
    // Not kept: the card opens closed next time.
  }
}
