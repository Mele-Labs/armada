// Every paired Mac's lists, kept live from one `/api/live` stream per Mac. The screens read the
// combined view through `useFleet` and `homeOf`; a Mac that answers 401 is marked not paired and
// the others carry on.

import { useEffect, useSyncExternalStore } from "react";

import type { SessionState } from "./kit/components/compositions/SessionFrame/SessionFrame";

import { Refused, call, getJson, refusal, whenUnpaired } from "./client";
import type { LiveChange, OperatorDispatched, PhoneSession, SessionsBody } from "./gateway";
import { keepMachine, machines, type Machine } from "./machines";
import { homeWhenBack } from "./router";
import { lampOf, rowStateOf, standingOf } from "./rowState";
import { events } from "./sse";

export type Mac = {
  machine: Machine;
  /** False once the Mac answered 401; `why` is its sentence. */
  paired: boolean;
  why?: string;
  /** The Mac did not answer, or refused a read: its sentence. */
  error?: string;
  needs: PhoneSession[];
  live: PhoneSession[];
  /** Its lists were read once, or the read was refused: the Jobs list stops loading for it. */
  listed?: true;
};

type Fleet = {
  macs: Mac[];
  loaded: boolean;
  at: number;
};

let fleet: Fleet = {
  macs: [],
  loaded: false,
  at: Date.now(),
};
const watchers = new Set<() => void>();
const emit = () => watchers.forEach((watch) => watch());
const watching = (watch: () => void) => {
  watchers.add(watch);
  return () => watchers.delete(watch);
};

function setMac(origin: string, change: (mac: Mac) => Partial<Mac>) {
  fleet = {
    ...fleet,
    macs: fleet.macs.map((mac) =>
      mac.machine.origin === origin
        ? {
            ...mac,
            ...change(mac),
          }
        : mac,
    ),
  };
  emit();
}

export const macOf = (origin: string): Mac | undefined =>
  fleet.macs.find((mac) => mac.machine.origin === origin);

/** A change a Mac's stream reported, for an open Job to read itself again. `session_id` absent is a resync. */
const heard = new Set<(origin: string, sessionId?: string) => void>();
export function onChange(listen: (origin: string, sessionId?: string) => void): () => void {
  heard.add(listen);
  return () => heard.delete(listen);
}
const tell = (origin: string, sessionId?: string) =>
  heard.forEach((listen) => listen(origin, sessionId));

/** What a Mac's stream says of the Operator: what became of a dispatch, and that what waits for a sleeping Mac changed. */
const operatorHeard = new Set<(origin: string, dispatched?: OperatorDispatched) => void>();
export function onOperator(
  listen: (origin: string, dispatched?: OperatorDispatched) => void,
): () => void {
  operatorHeard.add(listen);
  return () => operatorHeard.delete(listen);
}

/**
 * One read per key at a time. A call while one runs is folded into a single read after it, which every
 * such caller awaits: a burst of changes on a busy Mac makes two reads, not one per change piled on the Mac.
 */
export function oneAtATime(read: (key: string) => Promise<void>): (key: string) => Promise<void> {
  const running = new Map<string, Promise<void>>();
  const again = new Set<string>();
  return (key) => {
    const was = running.get(key);
    if (was !== undefined) {
      again.add(key);
      return was;
    }
    const run = (async () => {
      do {
        again.delete(key);
        await read(key);
      } while (again.has(key));
    })().finally(() => running.delete(key));
    running.set(key, run);
    return run;
  };
}

export const loadLists = oneAtATime(readLists);

async function readLists(origin: string): Promise<void> {
  const mac = macOf(origin);
  if (mac === undefined) return;
  const machine = mac.machine;
  try {
    const { sessions: live } = await getJson<SessionsBody>(machine, "/api/sessions");
    setMac(origin, () => ({
      paired: true,
      why: undefined,
      error: undefined,
      needs: live.filter((session) => session.waiting),
      live,
      listed: true,
    }));
  } catch (why) {
    if (!(why instanceof Refused && why.status === 401))
      setMac(origin, () => ({
        error: refusal(why, machine),
        listed: true,
      }));
  }
}

/** Learns the Mac's own name where it was paired before it had one to say. */
async function name(machine: Machine): Promise<void> {
  if (machine.name !== "") return;
  try {
    const { name: said } = await getJson<{
      name: string;
    }>(machine, "/api/machine");
    const named = {
      ...machine,
      name: said,
    };
    await keepMachine(named);
    setMac(machine.origin, () => ({
      machine: named,
    }));
  } catch {
    // Unnamed, the Mac's rows go without its name until it answers.
  }
}

const streaming = new Set<string>();
/** The open connection of each streamed Mac, to abort when the app comes back on screen. */
const open = new Map<string, AbortController>();

/** A stream that yields no byte, not even a `: beat` comment, for this long is dead. */
const SILENT_MS = 40_000;
/** A stream that lasted less than this before it closed waits a second before the next. */
const BRIEF_MS = 5_000;

/**
 * Holds a Mac's /api/live open for as long as it is paired, reading its lists again on every change and
 * on every connect. A stream that opened and then ended, broke or was aborted reconnects at once, or a
 * second later if it lasted under 5 s; only a connect that failed is the Mac not answering, and waits 3 s.
 */
async function stream(origin: string): Promise<void> {
  if (streaming.has(origin)) return;
  streaming.add(origin);
  for (;;) {
    const mac = macOf(origin);
    if (mac === undefined || !mac.paired) break;
    const connection = new AbortController();
    open.set(origin, connection);
    let reload: ReturnType<typeof setTimeout> | undefined;
    let silence: ReturnType<typeof setTimeout> | undefined;
    const hear = () => {
      clearTimeout(silence);
      silence = setTimeout(() => connection.abort(), SILENT_MS);
    };
    let connected = false;
    let since = 0;
    try {
      const response = await call(mac.machine, "/api/live", {
        signal: connection.signal,
      });
      if (response.body === null) throw new Refused(0, "");
      connected = true;
      since = Date.now();
      hear();
      void loadLists(origin);
      for await (const text of events(response.body, hear)) {
        const change = JSON.parse(text) as LiveChange;
        if (change.change === "operator" || change.change === "queued") {
          operatorHeard.forEach((listen) =>
            listen(origin, change.change === "operator" ? change.dispatched : undefined),
          );
          continue;
        }
        clearTimeout(reload);
        reload = setTimeout(() => void loadLists(origin), change.change === "resync" ? 0 : 250);
        tell(origin, change.change === "resync" ? undefined : change.session_id);
      }
    } catch (why) {
      if (why instanceof Refused && why.status === 401) break;
      if (!connected && !connection.signal.aborted) {
        setMac(origin, (one) => ({
          error: refusal(why, one.machine),
        }));
        await new Promise((resolve) => setTimeout(resolve, 3000));
      }
    } finally {
      clearTimeout(silence);
      clearTimeout(reload);
      if (open.get(origin) === connection) open.delete(origin);
    }
    // A stream that closed on its own moments after opening would otherwise be opened again in a tight loop.
    if (connected && !connection.signal.aborted && Date.now() - since < BRIEF_MS)
      await new Promise((resolve) => setTimeout(resolve, 1000));
  }
  streaming.delete(origin);
}

/** Every open stream is dropped and opened again, which reads its Mac's lists again. */
const reconnectAll = () => open.forEach((connection) => connection.abort());

function watch(machine: Machine) {
  void name(machine);
  void stream(machine.origin);
}

let started: Promise<void> | undefined;

/** Reads the paired Macs and starts each one's lists. Once per app. */
export function start(): Promise<void> {
  started ??= (async () => {
    whenUnpaired((origin, why) =>
      setMac(origin, () => ({
        paired: false,
        why,
      })),
    );
    document.addEventListener(
      "visibilitychange",
      () => document.visibilityState === "visible" && reconnectAll(),
    );
    window.addEventListener("online", reconnectAll);
    homeWhenBack();
    const held = await machines();
    fleet = {
      ...fleet,
      loaded: true,
      macs: held.map((machine) => ({
        machine,
        paired: true,
        needs: [],
        live: [],
      })),
    };
    emit();
    held.forEach(watch);
  })();
  return started;
}

/** A Mac just paired, or paired again: kept, and its lists started. */
export async function addMac(machine: Machine): Promise<void> {
  await keepMachine(machine);
  const was = macOf(machine.origin);
  if (was === undefined)
    fleet = {
      ...fleet,
      macs: [
        ...fleet.macs,
        {
          machine,
          paired: true,
          needs: [],
          live: [],
        },
      ],
    };
  else
    fleet = {
      ...fleet,
      macs: fleet.macs.map((mac) =>
        mac === was
          ? {
              ...mac,
              machine,
              paired: true,
              why: undefined,
              error: undefined,
            }
          : mac,
      ),
    };
  emit();
  watch(machine);
}

export function useFleet(): Fleet {
  // The ages tick once a minute.
  useEffect(() => {
    const tick = setInterval(() => {
      fleet = {
        ...fleet,
        at: Date.now(),
      };
      emit();
    }, 60_000);
    return () => clearInterval(tick);
  }, []);
  return useSyncExternalStore(watching, () => fleet);
}

export type Item = {
  mac: Mac;
  session: PhoneSession;
  /** Its mark and the words for it, as `rowStateOf` reads them. */
  state: SessionState;
  said: string;
};

/** A Job's row in the list, and how many starters stand over it. */
export type Line = {
  item: Item;
  depth: number;
  /** For each starter above its own, whether that starter's line runs on past this row to a later Job it started. */
  through: readonly boolean[];
  /** The last Job its starter started: the starter's line ends at this row. */
  last: boolean;
};

export type Home = {
  /** More than one Mac is paired, so each row names its Mac. */
  several: boolean;
  /** Jobs blocked on him, over every project, listed above the projects. */
  needs: Item[];
  /** Jobs with built work to look at, over every project, listed under Needs you. */
  ready: Item[];
  /** Each project's other Jobs, in Fleet's order, a Job another started right under its starter. */
  repositories: {
    name: string;
    /** The heading is a project's; else the repository's, for Jobs in no project. */
    project: boolean;
    lines: Line[];
  }[];
  /** Every project any Job is in, Needs you and Ready for you included, in the order they first appear. */
  projects: string[];
  /** Every repository with a Job in no project, in the order they first appear. */
  lone: string[];
  /** Macs that need the owner: not paired any more, or not answering. */
  troubled: Mac[];
};

export function homeOf({ macs }: Pick<Fleet, "macs">): Home {
  const all: Item[] = macs
    .filter((mac) => mac.paired)
    .flatMap((mac) =>
      mac.live.map((session) => {
        const read = rowStateOf(session);
        return {
          mac,
          session,
          ...read,
          ...(session.mark === undefined || session.mark.state === read.state
            ? {}
            : {
                // Ready for him keeps the waiting state's bucket, so Needs you's scope still finds it; `readyOf` tells it apart.
                state: session.mark.state === "ready" ? "waiting" : session.mark.state,
              }),
        };
      }),
    );
  /** Fleet's mark files a Job under Needs you or Ready for you, and the list lifts it out of its project. */
  // A Gateway that sends no mark: a row with the Needs you lamp (waiting, stuck, stopped and asking) is Needs you.
  const needs = all.filter((one) =>
    one.session.mark === undefined ? lampOf(one) === "needs" : one.session.mark.group === "needs",
  );
  const ready = all.filter((one) => one.session.mark?.group === "ready");
  const rest = all.filter((one) => !needs.includes(one) && !ready.includes(one));
  const repositories: Home["repositories"] = [];
  /** Native groups by project, else the repository's folder. */
  const groupOf = (item: Item) => item.session.project ?? item.session.repository ?? "";
  const kin = (a: Item, b: Item) => a.mac === b.mac && groupOf(a) === groupOf(b);
  const seen = new Set<string>();
  for (const item of rest) {
    const name = groupOf(item);
    const key = `${item.mac.machine.origin} ${name}`;
    if (seen.has(key)) continue;
    seen.add(key);
    const held = rest
      .filter((one) => kin(one, item))
      .map((one, at) => ({
        one,
        at,
        standing: standingOf(one),
      }))
      .sort((a, b) => a.standing[0] - b.standing[0] || a.standing[1] - b.standing[1] || a.at - b.at)
      .map(({ one }) => one);
    const lines: Line[] = [];
    const placed = new Set<string>();
    const under = (starter: Item, depth: number, through: readonly boolean[]) => {
      const children = held.filter(
        (one) => one.session.from?.id === starter.session.id && !placed.has(one.session.id),
      );
      children.forEach((child) => placed.add(child.session.id));
      children.forEach((child, at) => {
        const last = at === children.length - 1;
        lines.push({
          item: child,
          depth,
          through,
          last,
        });
        under(child, depth + 1, [
          ...through,
          !last,
        ]);
      });
    };
    const listed = (id: string | undefined) => held.some((one) => one.session.id === id);
    for (const root of held.filter((one) => !listed(one.session.from?.id))) {
      placed.add(root.session.id);
      lines.push({
        item: root,
        depth: 0,
        through: [],
        last: true,
      });
      under(root, 1, []);
    }
    const kept = repositories.find((one) => one.name === name);
    if (kept === undefined)
      repositories.push({
        name,
        project: item.session.project !== undefined,
        lines,
      });
    else kept.lines.push(...lines);
  }
  const projects = [
    ...new Set(
      all.flatMap((one) =>
        one.session.project === undefined
          ? []
          : [
              one.session.project,
            ],
      ),
    ),
  ];
  const lone = [
    ...new Set(
      all.flatMap((one) =>
        one.session.project === undefined && one.session.repository
          ? [
              one.session.repository,
            ]
          : [],
      ),
    ),
  ];
  return {
    several: macs.length > 1,
    needs,
    ready,
    repositories,
    projects,
    lone,
    troubled: macs.filter((mac) => !mac.paired || mac.error !== undefined),
  };
}

/** The Mac that holds a Job a push named without saying where: the one listing it, else the first that can read it. */
export async function holderOf(sessionId: string): Promise<Mac | undefined> {
  await start();
  const listing = fleet.macs.find((mac) =>
    [
      ...mac.needs,
      ...mac.live,
    ].some((one) => one.id === sessionId),
  );
  if (listing !== undefined) return listing;
  for (const mac of fleet.macs.filter((one) => one.paired)) {
    try {
      await call(mac.machine, `/api/sessions/one?session_id=${encodeURIComponent(sessionId)}`);
      return mac;
    } catch {
      // Not this Mac.
    }
  }
  return undefined;
}
