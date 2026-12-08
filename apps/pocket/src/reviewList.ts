// To review: what every Job on every paired Mac waits on, read from each Mac's `/api/sessions/to_review` and merged into
// one list grouped as Fleet groups it. A Mac's list is read again on every change its stream tells of, so an answered
// item leaves when Fleet stops listing it. `docs/practices/protocol/to-review-across-jobs.md` is the wire.

import { useEffect, useSyncExternalStore } from "react";

import { Refused, call, getJson, refusal } from "./client";
import { loadLists, onChange, useFleet, type Mac } from "./fleet";
import type { Machine } from "./machines";
import type {
  AnswerFleetAsk,
  AnswerItems,
  AnswerQuizRound,
  AnswerWaiting,
  DiscussQuizQuestion,
  DismissWaiting,
  DoneWaiting,
  FleetAsk,
  FleetAskAnswered,
  ItemsSettled,
  SessionId,
  ToReview,
  ToReviewHead,
  ToReviewItem,
} from "./wire";

/** One item, with the Mac whose Fleet listed it. */
export type Entry = {
  mac: Mac;
  item: ToReviewItem;
};

/** One of Fleet's own asks, with the Mac whose Fleet listed it. */
export type FleetEntry = {
  mac: Mac;
  ask: FleetAsk;
  /** The Job a pick of it started, which the row offers to open. */
  started?: SessionId;
};

/** A heading and its items, from every Mac that listed one under it. */
export type Group = {
  key: string;
  head: ToReviewHead;
  entries: Entry[];
};

/** Where a head stands among the others: sub projects, then features, then the Jobs in neither. */
const RANK: Record<ToReviewHead["kind"], number> = {
  sub_project: 0,
  feature: 1,
  neither: 2,
};

/** Whether two Macs' heads name one group: a sub project by its id, else its goal; a feature by its project and slug. */
function same(a: ToReviewHead, b: ToReviewHead): boolean {
  if (a.kind === "sub_project" && b.kind === "sub_project")
    return a.id === b.id || a.goal === b.goal;
  if (a.kind === "feature" && b.kind === "feature")
    return a.project === b.project && a.slug === b.slug;
  return a.kind === "neither" && b.kind === "neither";
}

const keyOf = (head: ToReviewHead): string =>
  head.kind === "sub_project"
    ? `sub_project ${head.id}`
    : head.kind === "feature"
      ? `feature ${head.project} ${head.slug}`
      : "neither";

/**
 * Every Mac's groups as one list. Each Mac's own order holds within its kind of head, the first Mac's before the next's,
 * and a head two Macs share is one group holding both Macs' items, the first Mac's first.
 */
export function mergedOf(
  reads: readonly {
    mac: Mac;
    list: ToReview;
  }[],
): Group[] {
  const groups: Group[] = [];
  for (const { mac, list } of reads)
    for (const group of list.groups) {
      const entries = group.items.map((item) => ({
        mac,
        item,
      }));
      const kept = groups.find((one) => same(one.head, group.head));
      if (kept === undefined)
        groups.push({
          key: keyOf(group.head),
          head: group.head,
          entries,
        });
      else kept.entries.push(...entries);
    }
  return groups
    .map((group, at) => ({
      group,
      at,
    }))
    .sort((a, b) => RANK[a.group.head.kind] - RANK[b.group.head.kind] || a.at - b.at)
    .map(({ group }) => group);
}

/** Every Mac's asks of Fleet's own as one list, oldest first, the first Mac's before the next's where two began together. */
export function fleetOf(
  reads: readonly {
    mac: Mac;
    list: ToReview;
  }[],
): FleetEntry[] {
  return reads
    .flatMap(({ mac, list }) =>
      (list.fleet ?? []).map((ask) => ({
        mac,
        ask,
      })),
    )
    .map((entry, at) => ({
      entry,
      at,
    }))
    .sort(
      (a, b) =>
        Date.parse(a.entry.ask.row.since) - Date.parse(b.entry.ask.row.since) || a.at - b.at,
    )
    .map(({ entry }) => entry);
}

/** Each Mac's list as last read, or why it could not be. */
type Read = {
  list?: ToReview;
  error?: string;
};

let reads: Record<string, Read> = {};
const watchers = new Set<() => void>();
const watching = (watch: () => void) => {
  watchers.add(watch);
  return () => watchers.delete(watch);
};
/**
 * Items Fleet took an answer for, kept off the list until a read no longer lists them, so a press takes its item off at
 * once and a read that was already on its way does not put it back. `<origin> <job> <item>`, or `<origin> <job> *` for
 * every item of a Job that ended.
 */
let gone: ReadonlySet<string> = new Set();
const goneKey = (origin: string, job: string, item: string) => `${origin} ${job} ${item}`;
const isGone = (origin: string, item: ToReviewItem) =>
  gone.has(goneKey(origin, item.job.id, item.row.id)) ||
  gone.has(goneKey(origin, item.job.id, "*"));
/** The `job` of a key that holds one of Fleet's own asks, which belongs to no Job. */
const FLEET = "fleet_ask";
/**
 * Asks answered with a Job started, kept drawn after Fleet stops listing them so the row can offer to open that Job.
 * `<origin> fleet_ask <id>`.
 */
let started: ReadonlyMap<string, FleetEntry> = new Map();
/** Takes item `item` of Job `job` off Mac `origin`'s list, or `*` for every item of the Job, until a read drops it. */
export const settle = (origin: string, job: string, item: string) => {
  gone = new Set(gone).add(goneKey(origin, job, item));
  watchers.forEach((watch) => watch());
};

const set = (origin: string, read: Read) => {
  reads = {
    ...reads,
    [origin]: read,
  };
  const list = read.list;
  if (list !== undefined) {
    const listed = list.groups.flatMap((group) => group.items);
    const asked = (list.fleet ?? []).map((ask) => goneKey(origin, FLEET, ask.row.id));
    gone = new Set(
      [
        ...gone,
      ].filter((key) => {
        if (!key.startsWith(`${origin} `)) return true;
        if (asked.includes(key)) return true;
        return listed.some(
          (item) =>
            key === goneKey(origin, item.job.id, item.row.id) ||
            key === goneKey(origin, item.job.id, "*"),
        );
      }),
    );
  }
  watchers.forEach((watch) => watch());
};

/** Reads one Mac's list again. */
export async function readList(machine: Machine): Promise<void> {
  try {
    const list = await getJson<ToReview>(machine, "/api/sessions/to_review");
    set(machine.origin, {
      list,
    });
  } catch (why) {
    set(machine.origin, {
      ...reads[machine.origin],
      error: refusal(why, machine),
    });
  }
}

export type ToReviewRead = {
  groups: Group[];
  /** What Fleet asks itself, in no group: oldest first, with each pick that started a Job still drawn. */
  fleet: FleetEntry[];
  /** More than one Mac is paired, so each item names its Mac. */
  several: boolean;
  /** Every paired Mac's list has been read once, or refused. */
  loaded: boolean;
  /** The Macs whose list could not be read, each with its sentence. */
  troubled: {
    mac: Mac;
    says: string;
  }[];
};

/** The merged list, read on mount and again on every change a paired Mac tells of. */
export function useToReview(): ToReviewRead {
  const fleet = useFleet();
  const seen = useSyncExternalStore(watching, () => reads);
  const hidden = useSyncExternalStore(watching, () => gone);
  const opened = useSyncExternalStore(watching, () => started);
  const paired = fleet.macs.filter((mac) => mac.paired);
  const origins = paired.map((mac) => mac.machine.origin).join(" ");
  useEffect(() => {
    paired.forEach((mac) => void readList(mac.machine));
    const waits = new Map<string, ReturnType<typeof setTimeout>>();
    const stop = onChange((origin) => {
      const mac = paired.find((one) => one.machine.origin === origin);
      if (mac === undefined) return;
      clearTimeout(waits.get(origin));
      waits.set(
        origin,
        setTimeout(() => void readList(mac.machine), 250),
      );
    });
    return () => {
      stop();
      waits.forEach((wait) => clearTimeout(wait));
    };
  }, [
    origins,
  ]);
  const listed = paired.flatMap((mac) => {
    const list = seen[mac.machine.origin]?.list;
    const origin = mac.machine.origin;
    return list === undefined
      ? []
      : [
          {
            mac,
            list:
              hidden.size === 0
                ? list
                : {
                    ...list,
                    groups: list.groups
                      .map((group) => ({
                        ...group,
                        items: group.items.filter((item) => !isGone(origin, item)),
                      }))
                      .filter((group) => group.items.length > 0),
                  },
          },
        ];
  });
  const asked = fleetOf(
    listed.map(({ mac, list }) => ({
      mac,
      list: {
        ...list,
        fleet: (list.fleet ?? []).filter(
          (ask) => !gone.has(goneKey(mac.machine.origin, FLEET, ask.row.id)),
        ),
      },
    })),
  );
  return {
    groups: mergedOf(listed),
    fleet: [
      ...asked,
      ...[
        ...opened.values(),
      ].filter((one) => paired.some((mac) => mac.machine.origin === one.mac.machine.origin)),
    ].sort((a, b) => Date.parse(a.ask.row.since) - Date.parse(b.ask.row.since)),
    several: fleet.macs.length > 1,
    loaded: fleet.loaded && paired.every((mac) => seen[mac.machine.origin] !== undefined),
    troubled: paired.flatMap((mac) => {
      const says = seen[mac.machine.origin]?.error;
      return says === undefined
        ? []
        : [
            {
              mac,
              says,
            },
          ];
    }),
  };
}

/** The answers an item takes here, each posted to its Mac and followed by a read of that Mac's list. */
export function answersOn(machine: Machine) {
  const after = () => {
    void readList(machine);
    void loadLists(machine.origin);
  };
  // Each answer takes its item off at once, and the Job's every item where the Job ended.
  const send = (path: string) => async (body: { session_id: string; item_id?: string }) => {
    await call(machine, path, {
      method: "POST",
      body,
    });
    settle(machine.origin, body.session_id, body.item_id ?? "*");
    after();
  };
  return {
    /** Approve, or send back with a note. Fleet answers 200 whatever became of the item, so a refusal is thrown here. */
    answerItems: async (body: AnswerItems) => {
      const settled = (await (
        await call(machine, "/api/sessions/items/answer", {
          method: "POST",
          body,
        })
      ).json()) as ItemsSettled;
      const refused = settled.outcomes.find((one) => one.outcome.kind === "refused")?.outcome;
      if (refused?.kind !== "refused")
        body.items.forEach((one) => settle(machine.origin, one.session_id, one.item));
      after();
      if (refused?.kind === "refused") throw new Refused(409, refused.message);
    },
    answerWaiting: send("/api/sessions/waiting/answer") as (body: AnswerWaiting) => Promise<void>,
    /** A quiz round answered: its item, `quiz:<round>`, leaves the list at once. */
    answerQuizRound: async (body: AnswerQuizRound) => {
      await call(machine, "/api/sessions/quiz/answer", {
        method: "POST",
        body,
      });
      settle(machine.origin, body.session_id, `quiz:${body.round}`);
      after();
    },
    /** His words on one question: the item stays, and its talk is read again by whoever draws it. */
    discussQuizQuestion: async (body: DiscussQuizQuestion) => {
      await call(machine, "/api/sessions/quiz/discuss", {
        method: "POST",
        body,
      });
    },
    doneWaiting: send("/api/sessions/waiting/done") as (body: DoneWaiting) => Promise<void>,
    dismissWaiting: send("/api/sessions/waiting/dismiss") as (
      body: DismissWaiting,
    ) => Promise<void>,
    /**
     * Pick one of Fleet's own asks. The row leaves the list at once; where the pick started a Job it stays, with that
     * Job to open, until `leave` is called. A refusal is thrown with Fleet's own sentence.
     */
    answerFleetAsk: async (entry: FleetEntry, choice: number): Promise<FleetAskAnswered> => {
      const body: AnswerFleetAsk = {
        id: entry.ask.row.id,
        choice,
      };
      const answered = (await (
        await call(machine, "/api/sessions/fleet_asks/answer", {
          method: "POST",
          body,
        })
      ).json()) as FleetAskAnswered;
      const key = goneKey(machine.origin, FLEET, body.id);
      gone = new Set(gone).add(key);
      if (answered.started !== undefined)
        started = new Map(started).set(key, {
          ...entry,
          started: answered.started,
        });
      watchers.forEach((watch) => watch());
      after();
      return answered;
    },
    /** End a Job that is done, as the Jobs list's End job does. */
    close: send("/api/sessions/close") as (body: { session_id: string }) => Promise<void>,
  };
}

/** Stops drawing an ask whose pick started a Job, once the Job has been opened. */
export const leave = (origin: string, id: string) => {
  const next = new Map(started);
  next.delete(goneKey(origin, FLEET, id));
  started = next;
  watchers.forEach((watch) => watch());
};
