// A Job's thread as the phone draws it: Fleet's `SessionThread` (from `/api/sessions/one`) read with
// Bridge's own wire mapping (`kit/screens/sessions-wire`), then laid on `SessionThread`'s rows the way Bridge's
// `session-thread-rows.ts` does, with one difference: a walk is drawn as native Bridge draws it, and says it opens on the Mac.

import { MessageCircleQuestion } from "lucide-react";
import type {
  AskOffer,
  AskedQuestion,
  PlanApproval,
  SessionThreadRow,
} from "./kit/components/compositions/SessionThread/SessionThread";
import type { Scene } from "./kit/components/compositions/SketchScene/scene";
import type { SketchSettled } from "./kit/components/compositions/SessionThread/sketch-answer";
import type {
  JobArtifact,
  QuizView,
  SessionThread as WireThread,
  WaitingItem,
  WaitingOption,
  WaitingSource,
} from "./wire";
import { offeredOf, reachOfferedOf } from "./kit/screens/copy";
import {
  opensPullRequests,
  planAsked,
  type Session,
  type SessionAttachment,
  type SessionSketch,
} from "./kit/screens/draft/sessions";
import { fileCallOf, keptFrom, sessionOfRecord, sketchCallOf } from "./kit/screens/sessions-wire";
import { withDocuments } from "./kit/screens/thread-cards";

import { asks, foldedSaid, keptAt, ofParts } from "./artifacts";
import { walkRowOf } from "./walks";
import { revisionSaid, type RowFacts } from "./kit/components/compositions/BandCard/BandCard";

const NOTHING_BESIDE = {
  picture: () => undefined,
  sketches: [],
  pending: [],
};

export const sessionOfThread = (wire: WireThread): Session =>
  sessionOfRecord(wire.session, wire.rows, NOTHING_BESIDE);

/** The Job a hand off linked to this one: `replaces` the Job it took the place of, `replaced_by` the one that took its place. */
export const handedOf = (
  record: WireThread["session"] | undefined,
  kind: "replaces" | "replaced_by",
): string | undefined =>
  record?.attachments.find((one) => one.kind === kind && one.state === "spent")?.target;

/**
 * A first mate's replies, each under a quiet line naming the item Fleet stamped its talk with (`join_talk`): that item's
 * question. A reply in the plain conversation, or about an item no longer waiting, has none.
 */
export function withTalk(
  rows: readonly SessionThreadRow[],
  wire: WireThread["rows"],
  items: readonly WaitingItem[],
): SessionThreadRow[] {
  const talks = new Map<string, string>();
  for (const row of wire)
    if (row.kind === "message" && row.talk !== undefined && row.talk !== "")
      talks.set(row.id, row.talk);
  return rows.flatMap((row): SessionThreadRow[] => {
    const talk = row.kind === "message" && row.from === "agent" ? talks.get(row.id) : undefined;
    const question = items.find((one) => one.id === talk)?.text;
    return question === undefined
      ? [
          row,
        ]
      : [
          {
            id: `talk-${row.id}`,
            at: row.at,
            kind: "act",
            icon: MessageCircleQuestion,
            said: "The ask this reply is about",
            text: question,
          },
          row,
        ];
  });
}

/** **A Job that took another's place carries that Job's turns above its own**, over a plain rule, as Bridge draws it: one Job, one scroll. */
export function withEarlier(
  rows: readonly SessionThreadRow[],
  earlier: WireThread | undefined,
): SessionThreadRow[] {
  if (earlier === undefined)
    return [
      ...rows,
    ];
  const id = earlier.session.id;
  return [
    ...rowsOf(sessionOfThread(earlier)).map((row) => ({
      ...row,
      id: `${id}:${row.id}`,
    })),
    {
      id: `divider-${id}`,
      at: "",
      kind: "divider",
    } as SessionThreadRow,
    ...rows,
  ];
}

export function sceneOfSketch(drawing: SessionSketch | Scene): Scene {
  if ("nodes" in drawing) return drawing;
  return {
    nodes: drawing.boxes.map((one) => ({
      id: one.id,
      kind: "box",
      x: one.x,
      y: one.y,
      body: one.body,
    })),
    edges: drawing.lines.map((one) => ({
      id: one.id,
      from: one.from,
      to: one.to,
    })),
    ...(drawing.strokes === undefined
      ? {}
      : {
          strokes: drawing.strokes,
        }),
  };
}

type Ledger = readonly SessionAttachment[];
type Row = {
  id: string;
  at: string;
  text: string;
};

/** A `show_sketch` call the ledger holds a sketch for, as its card. */
function sketchCardOf(row: Row, ledger: Ledger): SessionThreadRow | undefined {
  const call = sketchCallOf(row.text);
  if (call === undefined) return undefined;
  const sketch = `sketch:${call.title}`;
  const held = ledger.find((one) => one.kind === "sketch" && one.id === sketch);
  if (held === undefined || held.kind !== "sketch") return undefined;
  // The call is the agent's words, without the `kept` Fleet wrote on the sketch it kept.
  return {
    id: row.id,
    at: row.at,
    kind: "sketch",
    sketch,
    title: call.title,
    drawing: keptFrom(call.scene, sceneOfSketch(held.drawing)),
    ...(call.against === undefined
      ? {}
      : {
          against: call.against,
        }),
  };
}

/** The name `show_prototype` is called by, however the harness prefixes a tool of a server. */
const PROTOTYPE_CALL = /^(?:\S*__)?show_prototype\s+(\{[\s\S]*\})\s*$/;

/** A `show_prototype` call the ledger holds a sketch for, as its card: the ledger's scene is empty, so the host fills its well. */
function prototypeCardOf(row: Row, ledger: Ledger): SessionThreadRow | undefined {
  const found = PROTOTYPE_CALL.exec(row.text);
  if (found === null) return undefined;
  let title: unknown;
  try {
    title = (
      JSON.parse(found[1]!) as {
        title?: unknown;
      }
    ).title;
  } catch {
    return undefined;
  }
  if (typeof title !== "string" || title.trim() === "") return undefined;
  const sketch = `sketch:${title.trim()}`;
  const held = ledger.find((one) => one.kind === "sketch" && one.id === sketch);
  if (held === undefined || held.kind !== "sketch") return undefined;
  return {
    id: row.id,
    at: row.at,
    kind: "sketch",
    sketch,
    title: title.trim(),
    drawing: sceneOfSketch(held.drawing),
  };
}

/** A `show_file` call whose file the ledger holds, opened by the ledger's own path. */
function fileRowOf(row: Row, ledger: Ledger): SessionThreadRow | undefined {
  const call = fileCallOf(row.text);
  if (call === undefined) return undefined;
  // Fleet keeps the path resolved, so a `/tmp/…` call is held as `/private/tmp/…`: an absolute path is matched as a suffix too.
  const given = call.path.replace(/^\.?\//, "");
  const held = ledger.find(
    (one) =>
      one.kind === "artifact" &&
      one.form === "file" &&
      (one.id === call.path || one.id.endsWith(`/${given}`)),
  );
  return held?.kind === "artifact"
    ? {
        id: row.id,
        at: row.at,
        kind: "file",
        path: held.id,
        name: held.title,
      }
    : undefined;
}

/** A card is replaced where a later card holds the same sketch, and is drawn against the card it names. */
function withSketchState(rows: SessionThreadRow[], ledger: Ledger): SessionThreadRow[] {
  const last = new Map(
    rows.flatMap((row) =>
      row.kind === "sketch"
        ? [
            [
              row.sketch,
              row.id,
            ] as const,
          ]
        : [],
    ),
  );
  return rows.map((row, at): SessionThreadRow => {
    if (row.kind !== "sketch") return row;
    const before =
      row.against === undefined
        ? undefined
        : rows
            .slice(0, at)
            .reverse()
            .find((one) => one.kind === "sketch" && one.title === row.against);
    const held = ledger.find((one) => one.kind === "sketch" && one.id === row.sketch);
    const kept =
      held?.kind === "sketch" && held.against !== undefined && held.against.title === row.against
        ? sceneOfSketch(held.against.drawing)
        : undefined;
    const earlier = before?.kind === "sketch" ? before.drawing : kept;
    const latest = last.get(row.sketch) === row.id;
    // What he was asked, and how he answered, belong to the sketch as it stands: the latest card holds them.
    const answer =
      !latest || held?.kind !== "sketch"
        ? {}
        : {
            ...(held.asked === true
              ? {
                  asked: true as const,
                }
              : {}),
            ...(held.withdrawn === true
              ? {
                  withdrawn: true as const,
                }
              : {}),
            ...(held.settled === undefined
              ? {}
              : {
                  settled: held.settled,
                }),
          };
    return {
      ...row,
      ...(earlier === undefined
        ? {}
        : {
            againstScene: earlier,
          }),
      ...(latest
        ? {}
        : {
            replaced: true as const,
          }),
      ...answer,
    };
  });
}

export const OPEN_ON_MAC = "Open on your Mac";

export function rowsOf(session: Session): SessionThreadRow[] {
  const ledger = session.attachments;
  // A browser reminder offers the Mac's Job browser, which the phone has none of. A draft still open is its card at the
  // thread's end (`draftsOf`), so it is drawn there alone; once settled, the row says how it ended.
  const open = new Set(draftsOf(session).map((one) => one.id));
  const drawn = session.rows
    .flatMap((row) =>
      row.kind === "browser_reminder" || (row.kind === "draft" && open.has(row.id))
        ? []
        : [
            row,
          ],
    )
    .map((row): SessionThreadRow => {
      if (row.kind === "tool")
        return (
          sketchCardOf(row, ledger) ?? prototypeCardOf(row, ledger) ?? fileRowOf(row, ledger) ?? row
        );
      // A walk plays on the Mac alone: where it was shown, and his answers on it, are its lines (`walks.ts`).
      const walk = walkRowOf(row, session.rows);
      if (walk !== undefined) return walk;
      if (row.kind === "sent") {
        const { files, sketches, tags, ...rest } = row;
        return {
          ...rest,
          ...(files === undefined
            ? {}
            : {
                files: files.map(({ id, name, src }) => ({
                  id,
                  name,
                  ...(src === undefined
                    ? {}
                    : {
                        src,
                      }),
                })),
              }),
          ...(sketches === undefined
            ? {}
            : {
                sketches,
              }),
          ...(tags === undefined
            ? {}
            : {
                tags,
              }),
        };
      }
      if (row.kind !== "message") return row;
      if (row.from.kind === "session") {
        return {
          id: row.id,
          at: row.at,
          kind: "message",
          from: "session",
          sender: {
            id: row.from.id,
            title: row.from.title,
          },
          text: row.text,
          ...(row.notice === undefined
            ? {}
            : {
                notice: row.notice,
              }),
        };
      }
      return {
        id: row.id,
        at: row.at,
        kind: "message",
        from: row.from.kind,
        text: row.text,
        ...(row.files === undefined
          ? {}
          : {
              files: row.files,
            }),
        ...(row.sketches === undefined
          ? {}
          : {
              sketches: row.sketches,
            }),
        ...(row.tags === undefined
          ? {}
          : {
              tags: row.tags,
            }),
      };
    });
  return withDocuments(withSketchState(drawn, ledger), ledger);
}

export type Asked = {
  command: string;
  offers?: readonly AskOffer[];
  questions?: readonly AskedQuestion[];
  reaches?: string;
  reachesTo?: "read" | "write" | "run";
};

/** What the agent is held on, worded as Bridge words it. */
export function askedOf(session: Session): Asked | undefined {
  const asked = session.asked;
  if (asked === undefined) return undefined;
  return {
    command: asked.command,
    ...(asked.questions === undefined
      ? {}
      : {
          questions: asked.questions,
        }),
    ...(asked.offers === undefined
      ? {}
      : {
          offers: (asked.reaches === undefined ? offeredOf : reachOfferedOf)(asked.offers).map(
            (one) => ({
              id: one.offer,
              label: one.label,
              means: one.means,
            }),
          ),
        }),
    ...(asked.reaches === undefined
      ? {}
      : {
          reaches: asked.reaches,
        }),
    ...(asked.reachesTo === undefined
      ? {}
      : {
          reachesTo: asked.reachesTo,
        }),
  };
}

/** The plan, while Fleet puts it to the owner or once approved. */
export function approvalOf(session: Session, onApprove: () => void): PlanApproval | undefined {
  const plan = session.work?.plan;
  if (plan === undefined || !(plan.approved || planAsked(session))) return undefined;
  return {
    ...(plan.version === undefined
      ? {}
      : {
          version: plan.version,
        }),
    ...(plan.summary === undefined
      ? {}
      : {
          summary: plan.summary,
        }),
    groups: plan.groups.map((one) => ({
      id: one.id,
      agent: one.agent,
      title: one.title,
      ...(one.gives === undefined
        ? {}
        : {
            gives: one.gives,
          }),
      paths: one.paths,
      ...(one.landsIn === undefined
        ? {}
        : {
            landsIn: one.landsIn,
          }),
      ...(one.ownJob === true
        ? {
            ownJob: true as const,
          }
        : {}),
      tasks: one.tasks.map((task) => ({
        id: task.id,
        text: task.text,
      })),
    })),
    ...(opensPullRequests(session)
      ? {
          opensPullRequests: true as const,
        }
      : {}),
    taskText: true,
    approved: plan.approved,
    ...(plan.sketch === undefined
      ? {}
      : {
          sketch: {
            id: plan.sketch.id,
            title: plan.sketch.title,
            scene: plan.sketch.scene,
          },
        }),
    ...(plan.after === undefined
      ? {}
      : {
          after: plan.after,
        }),
    onApprove,
  };
}

/** Fleet's items that a choice settles from here, which take no words. */
const CHOICE_ONLY: readonly WaitingSource[] = [
  "delivery",
  "slot_choice",
  "task_done",
  "rule_act",
  "browser_ask",
];
/** The sources answered beside the thread. The rest are answered from their own cards, or on the Mac. */
const ASKS: readonly WaitingSource[] = [
  "agent",
  // A question nobody answered in time, which Fleet reads from every row: the rows Pocket holds may not reach its ask.
  "lapsed_ask",
  "watch_not_ours",
  "words_address",
  ...CHOICE_ONLY,
];

/**
 * What the owner is asked beside the thread: an item with its choices, answered on the Mac's `waiting/answer`.
 * An item whose act is a command is a Run card (`runsOf`) instead.
 */
export const asksOf = (session: Session): readonly WaitingItem[] =>
  session.dead === undefined
    ? (session.waitingFor ?? []).filter(
        (one) => ASKS.includes(one.source) && one.act?.kind !== "run",
      )
    : [];

/** The rounds of a quiz the Job waits on, each with the round it carries, answered from its own card. */
export const quizzesOf = (
  session: Session,
): readonly {
  item: WaitingItem;
  view: QuizView;
}[] =>
  session.dead === undefined
    ? (session.waitingFor ?? []).flatMap((one) =>
        one.source === "quiz" && one.quiz !== undefined
          ? [
              {
                item: one,
                view: one.quiz,
              },
            ]
          : [],
      )
    : [];

export const takesWords = (item: WaitingItem): boolean => !CHOICE_ONLY.includes(item.source);

/**
 * The options to press, each with its index on the wire. An address's `Other` is the words box, since Fleet refuses it
 * without words, and a slot being made asks for nothing.
 */
export const choicesOf = (
  item: WaitingItem,
): readonly (WaitingOption & {
  choice: number;
})[] =>
  item.creating_since === undefined
    ? (item.options ?? []).flatMap((option, choice) =>
        item.source === "words_address" && option.label === "Other"
          ? []
          : [
              {
                ...option,
                choice,
              },
            ],
      )
    : [];

export type RunItem = {
  item: WaitingItem;
  command: string /** A run of the command ended after the item was put: its exit code, absent where it was stopped. */;
  ran?: {
    code?: number;
  };
};

/**
 * The items whose act is a command to run on the Mac, each a Run card beside the thread. Fleet writes a `ran` row when a run
 * ends and the agent clears the item itself, so an item a newer `ran` row answers is drawn as ran until it goes.
 */
export function runsOf(session: Session, wire: WireThread): readonly RunItem[] {
  if (session.dead !== undefined) return [];
  return (session.waitingFor ?? []).flatMap((one) => {
    if (one.act?.kind !== "run") return [];
    const command = one.act.target;
    const since = Date.parse(one.since);
    const ran = [
      ...(wire.rows ?? []),
    ]
      .reverse()
      .find(
        (row) =>
          row.kind === "ran" && row.command.trim() === command.trim() && Date.parse(row.at) > since,
      );
    return [
      {
        item: one,
        command,
        ...(ran?.kind === "ran"
          ? {
              ran:
                ran.code === undefined
                  ? {}
                  : {
                      code: ran.code,
                    },
            }
          : {}),
      },
    ];
  });
}

/**
 * What Fleet puts on a Job's list that is pressed and not answered. Press Start on a Job this one started opens that Job, which opens
 * as its start card; Fleet refuses to answer or dismiss it. A call a Fleet rule raised is dismissed, and opens the Job it names.
 */
export type PressItem = {
  item: WaitingItem;
  /** The Job a press opens. */
  opens?: string;
  dismissible: boolean;
};

export function pressesOf(session: Session): readonly PressItem[] {
  if (session.dead !== undefined) return [];
  return (session.waitingFor ?? []).flatMap((one): PressItem[] => {
    if (one.source !== "held_child" && one.source !== "fleet_call") return [];
    return [
      {
        item: one,
        ...(one.act?.kind === "message"
          ? {
              opens: one.act.target,
            }
          : {}),
        dismissible: one.source === "fleet_call",
      },
    ];
  });
}

/** The walks and the questions in a walk the Job waits on: pages the phone cannot show, each said to open on the Mac. */
export const onMacOf = (session: Session): readonly WaitingItem[] =>
  session.dead === undefined
    ? (session.waitingFor ?? []).filter(
        (one) => one.source === "walk" || one.source === "window_ask",
      )
    : [];

/** What an ask at the thread's foot wants of him, which names its step on the first card. */
export type AskKind =
  | "takes"
  | "question"
  | "build"
  | "page"
  | "plan"
  | "drawing"
  | "draft"
  | "quiz"
  | "run";

/** A step's words, Bridge's own for each kind. A question with options is a pick, as takes are. */
export function stepWords(kind: AskKind, item: WaitingItem): string {
  if (kind === "question" && (item.options ?? []).length > 0) return "Pick one";
  return {
    takes: "Pick one",
    question: "Answer",
    build: "Try the build",
    page: "Approve a page",
    plan: "Approve the plan",
    drawing: "Approve a drawing",
    draft: "Approve a draft",
    quiz: "Answer a quiz",
    run: "Run",
  }[kind];
}

/**
 * The asks in the order the Job set, `order` 1 first. One with no place (0, or a Mac that sends none) follows them in
 * the order it came, so a list with no places keeps its own order.
 */
export function inAskOrder<
  T extends {
    item: WaitingItem;
  },
>(asks: readonly T[]): T[] {
  const place = (one: T) => one.item.order ?? 0;
  return [
    ...asks.filter((one) => place(one) > 0).sort((a, b) => place(a) - place(b)),
    ...asks.filter((one) => place(one) <= 0),
  ];
}

export type Step = {
  kind: AskKind;
  words: string;
};

/** The first card's strip: the ask now, the next, and how many follow those two. */
export function stepsOf(
  asks: readonly {
    item: WaitingItem;
    kind: AskKind;
  }[],
): {
  now?: Step;
  next?: Step;
  more: number;
} {
  const step = (at: number): Step | undefined => {
    const one = asks[at];
    return one === undefined
      ? undefined
      : {
          kind: one.kind,
          words: stepWords(one.kind, one.item),
        };
  };
  const now = step(0);
  const next = step(1);
  return {
    ...(now === undefined
      ? {}
      : {
          now,
        }),
    ...(next === undefined
      ? {}
      : {
          next,
        }),
    more: Math.max(0, asks.length - 2),
  };
}

export type OpenDraft = {
  id: string;
  title: string;
  text: string;
  before?: string;
  /** A proposed workflow, which Fleet also lets him drop: its item's second option. */
  proposed?: true;
};

/**
 * The drafts the agent proposed that wait on the owner, each settled on the Mac as the item `draft:<row id>`. **A workflow change is
 * one**: Fleet lists its proposal only while its change is ready, so a card is drawn only where the item is held, never off the row.
 */
export function draftsOf(session: Session): readonly OpenDraft[] {
  if (session.dead !== undefined) return [];
  const waiting = new Map(
    (session.waitingFor ?? []).map((one) => [
      one.id,
      one,
    ]),
  );
  return session.rows.flatMap((row) =>
    row.kind === "draft" && row.settled === undefined && waiting.has(`draft:${row.id}`)
      ? [
          {
            id: row.id,
            title: row.title,
            text: row.text,
            ...(row.before === undefined
              ? {}
              : {
                  before: row.before,
                }),
            ...((waiting.get(`draft:${row.id}`)?.options?.length ?? 0) > 1
              ? {
                  proposed: true as const,
                }
              : {}),
          },
        ]
      : [],
  );
}

export type JobLink = {
  id: string;
  title: string;
};

/** The Job this one was started from, and the Jobs it started or follows, from its record and its thread's rows. */
export function linksOf(wire: WireThread): {
  from?: JobLink;
  started: readonly JobLink[];
} {
  const by = wire.session.started?.by;
  const seen = new Set<string>(
    by === undefined
      ? []
      : [
          by.id,
          wire.session.id,
        ],
  );
  // A child handed on for context is the Job that took its place: Fleet gives the parent's link to the old one back.
  for (const one of wire.session.attachments)
    if (one.kind === "started_to" && one.state === "given_back") seen.add(one.target);
  const started: JobLink[] = [];
  for (const row of wire.rows ?? []) {
    if (
      row.kind !== "started" &&
      row.kind !== "linked" &&
      !(row.kind === "waiter" && row.side === undefined)
    )
      continue;
    if (seen.has(row.session.id)) continue;
    seen.add(row.session.id);
    started.push({
      id: row.session.id,
      title: row.session.title,
    });
  }
  return {
    ...(by === undefined
      ? {}
      : {
          from: {
            id: by.id,
            title: by.title,
          },
        }),
    started,
  };
}

/** The sketch the Job showed, by its ledger id, as the viewer draws it. */
export function sketchOf(
  session: Session,
  id: string,
):
  | {
      title: string;
      scene: Scene;
      against?: Scene;
    }
  | undefined {
  const held = session.attachments.find((one) => one.kind === "sketch" && one.id === id);
  if (held?.kind !== "sketch") return undefined;
  return {
    title: held.title,
    scene: sceneOfSketch(held.drawing),
    ...(held.against === undefined
      ? {}
      : {
          against: sceneOfSketch(held.against.drawing),
        }),
  };
}

/** The id of the Job's own document that a relative link in the document `from` names, read against `from`'s folder. `undefined` for anything else. */
export function documentNamedBy(session: Session, from: string, href: string): string | undefined {
  const value = href.trim().split("#")[0]?.split("?")[0] ?? "";
  if (value === "" || value.startsWith("//") || /^[a-z][a-z0-9+.-]*:/i.test(value))
    return undefined;
  const parts = value.startsWith("/")
    ? [
        "",
      ]
    : from.split("/").slice(0, -1);
  for (const part of value.split("/")) {
    if (part === "..") parts.pop();
    else if (part !== "." && part !== "") parts.push(part);
  }
  const named = parts.join("/");
  return session.attachments.some(
    (one) => one.kind === "artifact" && one.form === "document" && one.id === named,
  )
    ? named
    : undefined;
}

/** A page the Job wrote as its document, by the ledger id the thread's card names. `waits` is its newest revision put to him and not answered. */
export function documentOf(
  session: Session,
  page: string,
):
  | {
      title: string;
      revisions: readonly string[];
      revision: number;
      waits: boolean;
      settled?: SketchSettled;
      keptStyles?: Readonly<Record<string, string>>;
    }
  | undefined {
  const held = session.attachments.find(
    (one) => one.kind === "artifact" && one.form === "document" && one.id === page,
  );
  if (held?.kind !== "artifact" || held.revisions === undefined || held.revisions.length === 0)
    return undefined;
  return {
    title: held.title,
    revisions: held.revisions,
    revision: held.revision === undefined ? held.revisions.length : Number(held.revision),
    waits: held.asked === true && held.settled === undefined,
    ...(held.settled === undefined
      ? {}
      : {
          settled: held.settled,
        }),
    ...(held.keptStyles === undefined
      ? {}
      : {
          keptStyles: held.keptStyles,
        }),
  };
}

/**
 * The thread with the Job's artifacts of parts in it: each one he answered folded to one line at the time its newest
 * revision was kept, and the older cards of the drawings and pages that joined one left out, since the artifact draws
 * them. One that still asks is a card at the thread's foot (`ArtifactCard`), so it is not a row here.
 */
/** What the artifact list says of a sketch, page or draft row, which its card's band draws: its newest revision, who made it, what it is for. */
function factsOf(artifact: JobArtifact): RowFacts {
  const last = artifact.revisions[artifact.revisions.length - 1];
  return {
    ...(last === undefined
      ? {}
      : {
          revision: {
            number: last.number,
            said: revisionSaid(last.number, last.by, last.at),
          },
        }),
    ...(last?.by === "owner"
      ? {
          yours: `r${String(last.number)} is your edit`,
        }
      : {}),
    ...(artifact.for_line === undefined
      ? {}
      : {
          forLine: artifact.for_line,
        }),
    ...(artifact.words === undefined
      ? {}
      : {
          words: artifact.words,
        }),
  };
}

/** The thread's sketch, page and draft rows, each with what the list holds of its artifact. */
export function withFacts(
  rows: readonly SessionThreadRow[],
  artifacts: readonly JobArtifact[] | undefined,
): SessionThreadRow[] {
  if (artifacts === undefined || artifacts.length === 0)
    return [
      ...rows,
    ];
  const by = new Map(
    artifacts.map((one) => [
      one.id,
      one,
    ]),
  );
  return rows.map((row) => {
    const one =
      row.kind === "sketch"
        ? by.get(row.sketch)
        : row.kind === "document"
          ? by.get(row.page)
          : row.kind === "draft"
            ? by.get(`draft:${row.title}`)
            : undefined;
    return one === undefined ||
      (row.kind !== "sketch" && row.kind !== "document" && row.kind !== "draft")
      ? row
      : {
          ...row,
          facts: factsOf(one),
        };
  });
}

export function withArtifacts(
  rows: readonly SessionThreadRow[],
  artifacts: readonly JobArtifact[] | undefined,
  onOpen: (artifact: string) => void,
): SessionThreadRow[] {
  return withParts(withFacts(rows, artifacts), artifacts, onOpen);
}

function withParts(
  rows: readonly SessionThreadRow[],
  artifacts: readonly JobArtifact[] | undefined,
  onOpen: (artifact: string) => void,
): SessionThreadRow[] {
  const grown = (artifacts ?? []).filter(ofParts);
  if (grown.length === 0)
    return [
      ...rows,
    ];
  const drawn = new Set(
    grown.flatMap((one) => [
      one.id,
      ...(one.parts ?? []).map((part) => part.id),
      ...(one.parts ?? []).flatMap((part) =>
        part.kind === "page"
          ? [
              part.path,
            ]
          : [],
      ),
    ]),
  );
  const kept = rows.filter(
    (row) =>
      !(row.kind === "sketch" && drawn.has(row.sketch)) &&
      !(row.kind === "document" && drawn.has(row.page)),
  );
  const folds = grown
    .filter((one) => !asks(one) && one.archived === undefined)
    .map(
      (one): SessionThreadRow => ({
        id: `artifact:${one.id}:${String(one.revisions.length)}`,
        at: keptAt(one),
        kind: "artifact",
        title: one.title,
        said: foldedSaid(one),
        how:
          one.state === "sent_back"
            ? "sent_back"
            : one.state === "withdrawn" || one.state === "dismissed"
              ? "withdrawn"
              : "approved",
        onOpen: () => onOpen(one.id),
      }),
    );
  // Each fold stands after the last row kept by then.
  const out = [
    ...kept,
  ];
  for (const fold of folds.sort((a, b) => Date.parse(a.at) - Date.parse(b.at))) {
    const when = Date.parse(fold.at);
    let at = out.length;
    while (at > 0 && Date.parse(out[at - 1]!.at) > when) at -= 1;
    out.splice(at, 0, fold);
  }
  return out;
}
