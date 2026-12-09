// One Job, read from the Mac that holds it and read again when that Mac's stream says it changed;
// and every reply the phone makes to it, each sent to that Mac.

import { useEffect, useRef, useState } from "react";
import type {
  AnswerQuizRound,
  AnswerSessionAsk,
  AnswerWaiting,
  AnswerDocument,
  AnswerSketch,
  ApprovePlan,
  BeginSession,
  ChangeWaiting,
  DiscussQuizQuestion,
  DismissWaiting,
  KeptStyles,
  LaterWaiting,
  SendPlanChanges,
  SendSessionMessageBody,
  SessionThread as WireThread,
  StartSessionRun,
  StartWaitingNow,
  StopRunning,
  TuneSession,
} from "./wire";

import { mediaKindOf, type ShownMedia } from "./kit/components/compositions/MediaRow/MediaRow";

import { call, getJson, refusal, Refused } from "./client";
import { loadLists, onChange } from "./fleet";
import type { ForkedBody, JobOnly, PhoneSession } from "./gateway";
import type { Machine } from "./machines";

export type JobRead = {
  thread?: WireThread;
  error?: string;
  /** Rows stand before the first held: `onOlder` reads the next of them. */
  older?: boolean;
  onOlder?: () => void;
};

/** How many of a Job's newest rows a read brings: a long Job's whole thread was megabytes, read again on every change. */
export const WINDOW = 200;

type Windowed = WireThread & {
  older?: boolean;
};

const one = (id: string, before?: string) =>
  `/api/sessions/one?session_id=${encodeURIComponent(id)}&last=${WINDOW}${
    before === undefined ? "" : `&before=${encodeURIComponent(before)}`
  }`;

/**
 * The newest rows read again laid over those held: a row Fleet replaced (a draft settled) takes its place by id, and
 * the older rows held stay. Where the newest no longer reach the rows held, they are the thread.
 */
export function withNewest(
  held: Windowed | undefined,
  newest: Windowed,
): {
  thread: WireThread;
  older: boolean;
} {
  const first = newest.rows[0];
  const at =
    first === undefined || held === undefined
      ? -1
      : held.rows.findIndex((row) => row.id === first.id);
  if (held === undefined || at < 0)
    return {
      thread: {
        session: newest.session,
        rows: newest.rows,
      },
      older: newest.older === true,
    };
  return {
    thread: {
      session: newest.session,
      rows: [
        ...held.rows.slice(0, at),
        ...newest.rows,
      ],
    },
    older: held.older === true,
  };
}

export function useJob(
  machine: Machine | undefined,
  id: string,
): [
  JobRead,
  () => void,
] {
  const [read, setRead] = useState<JobRead>({});
  const [epoch, setEpoch] = useState(0);
  const held = useRef<Windowed | undefined>(undefined);
  const reading = useRef(false);
  useEffect(() => {
    held.current = undefined;
  }, [
    machine?.origin,
    id,
  ]);
  useEffect(() => {
    if (machine === undefined) return;
    return onChange((origin, sessionId) => {
      if (origin === machine.origin && (sessionId === undefined || sessionId === id))
        setEpoch((was) => was + 1);
    });
  }, [
    machine?.origin,
    id,
  ]);
  useEffect(() => {
    if (machine === undefined) return;
    let gone = false;
    getJson<Windowed>(machine, one(id)).then(
      (newest) => {
        if (gone) return;
        const { thread, older } = withNewest(held.current, newest);
        held.current = {
          ...thread,
          older,
        };
        setRead({
          thread,
          older,
        });
      },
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
    machine?.deviceId,
    id,
    epoch,
  ]);
  const onOlder = () => {
    const was = held.current;
    const first = was?.rows[0];
    if (machine === undefined || was === undefined || first === undefined || reading.current)
      return;
    reading.current = true;
    void getJson<Windowed>(machine, one(id, first.id))
      .then((page) => {
        if (held.current !== was) return;
        const thread = {
          session: was.session,
          rows: [
            ...page.rows,
            ...was.rows,
          ],
        };
        const older = page.older === true;
        held.current = {
          ...thread,
          older,
        };
        setRead({
          thread,
          older,
        });
      })
      .catch(() => undefined)
      .finally(() => {
        reading.current = false;
      });
  };
  return [
    read.older === true
      ? {
          ...read,
          onOlder,
        }
      : read,
    () => setEpoch((was) => was + 1),
  ];
}

export type Acts = {
  answerAsk: (body: AnswerSessionAsk) => Promise<void>;
  answerWaiting: (body: AnswerWaiting) => Promise<void>;
  /** A round of a quiz, sent once with every answer and how he ends it. */
  answerQuizRound: (body: AnswerQuizRound) => Promise<void>;
  /** His words on one question of a round, which the agent answers in the question's talk. */
  discussQuizQuestion: (body: DiscussQuizQuestion) => Promise<void>;
  answerSketch: (body: AnswerSketch) => Promise<void>;
  answerDocument: (body: AnswerDocument) => Promise<void>;
  approvePlan: (body: ApprovePlan) => Promise<void>;
  planChanges: (body: SendPlanChanges) => Promise<void>;
  message: (body: SendSessionMessageBody) => Promise<void>;
  dismissWaiting: (body: DismissWaiting) => Promise<void>;
  /** Puts one ask off: it moves to the end of the Job's order. */
  later: (body: LaterWaiting) => Promise<void>;
  begin: (body: BeginSession) => Promise<void>;
  stop: (body: JobOnly) => Promise<void>;
  /** Stops one subagent or background command of the Job, by its id; the turn goes on. */
  stopRunning: (body: StopRunning) => Promise<void>;
  pause: (body: JobOnly) => Promise<void>;
  resume: (body: JobOnly) => Promise<void>;
  close: (body: JobOnly) => Promise<void>;
  tune: (body: TuneSession) => Promise<void>;
  run: (body: StartSessionRun) => Promise<void>;
  changeWaiting: (body: ChangeWaiting) => Promise<void>;
  startWaiting: (body: StartWaitingNow) => Promise<void>;
  /** Answers the new Job. */
  fork: (body: JobOnly) => Promise<PhoneSession>;
};

/** The replies, each posted to `machine` and followed by a read of its lists and of the Job. */
export function actsOn(machine: Machine, reread: () => void): Acts {
  const send = (path: string) => async (body: unknown) => {
    await call(machine, path, {
      method: "POST",
      body,
    });
    reread();
    void loadLists(machine.origin);
  };
  return {
    answerAsk: send("/api/sessions/ask/answer"),
    answerWaiting: send("/api/sessions/waiting/answer"),
    answerQuizRound: send("/api/sessions/quiz/answer"),
    discussQuizQuestion: send("/api/sessions/quiz/discuss"),
    answerSketch: send("/api/sessions/sketch/answer"),
    answerDocument: send("/api/sessions/document/answer"),
    approvePlan: send("/api/sessions/plan/approve"),
    planChanges: send("/api/sessions/plan/changes"),
    message: send("/api/sessions/message"),
    dismissWaiting: send("/api/sessions/waiting/dismiss"),
    later: send("/api/sessions/waiting/later"),
    begin: send("/api/sessions/begin"),
    stop: send("/api/sessions/stop"),
    stopRunning: send("/api/sessions/stop_running"),
    pause: send("/api/sessions/pause"),
    resume: send("/api/sessions/resume"),
    close: send("/api/sessions/close"),
    tune: send("/api/sessions/tune"),
    run: send("/api/sessions/run/start"),
    changeWaiting: send("/api/sessions/change_waiting"),
    startWaiting: send("/api/sessions/start_waiting"),
    fork: async (body) => {
      const { session } = (await (
        await call(machine, "/api/sessions/fork", {
          method: "POST",
          body,
        })
      ).json()) as ForkedBody;
      void loadLists(machine.origin);
      return session;
    },
  };
}

/** Runs a reply. Answers null when it went, else the sentence to show. */
export async function attempt(act: () => Promise<void>, machine?: Machine): Promise<string | null> {
  try {
    await act();
    return null;
  } catch (why) {
    return refusal(why, machine);
  }
}

/** Fleet's refusals to say a page changed after he read it: the drawing was redrawn, or the document revised. Read by code, never by status. */
const CHANGED = {
  "fleet.sketch_redrawn": "The Job drew this again. The new drawing is shown.",
  "fleet.document_revised": "The Job revised this page. The new revision is shown.",
} as const;

/** A refusal's body is Fleet's `{ code, message }`; any other body has neither. */
export function bodyOf(why: unknown): {
  code?: string;
  message?: string;
} {
  if (!(why instanceof Refused)) return {};
  try {
    const body = JSON.parse(why.message) as {
      code?: unknown;
      message?: unknown;
    };
    return {
      ...(typeof body.code === "string"
        ? {
            code: body.code,
          }
        : {}),
      ...(typeof body.message === "string"
        ? {
            message: body.message,
          }
        : {}),
    };
  } catch {
    return {};
  }
}

/**
 * `attempt` for an answer to a sketch or a document. One Fleet refuses as changed since he read it is read again, so the new
 * one is drawn, and its sentence says so; any other refusal gives Fleet's own message.
 */
export async function attemptPage(
  act: () => Promise<void>,
  machine: Machine,
  reread: () => void,
): Promise<string | null> {
  try {
    await act();
    return null;
  } catch (why) {
    const { code, message } = bodyOf(why);
    if (code !== undefined && code in CHANGED) {
      reread();
      return CHANGED[code as keyof typeof CHANGED];
    }
    return message ?? refusal(why, machine);
  }
}

/** The style set a sketch's `mock` was drawn with, by the hash its node carries: `/api/sessions/kept_styles`. `undefined` where the Mac did not give it. */
export async function readKept(machine: Machine, hash: string): Promise<KeptStyles | undefined> {
  try {
    return await getJson<KeptStyles>(
      machine,
      `/api/sessions/kept_styles?hash=${encodeURIComponent(hash)}`,
    );
  } catch {
    return undefined;
  }
}

export type Shown =
  | {
      kind: "text";
      path: string;
      text: string;
    }
  | {
      kind: "image";
      url: string;
    }
  | {
      kind: "refused";
      says: string;
    };

/** A file the Job showed, from `/api/sessions/shown`: text, or a picture's bytes. */
export async function readShown(machine: Machine, id: string, path: string): Promise<Shown> {
  try {
    const response = await call(
      machine,
      `/api/sessions/shown?session_id=${encodeURIComponent(id)}&path=${encodeURIComponent(path)}`,
    );
    if ((response.headers.get("Content-Type") ?? "").startsWith("image/"))
      return {
        kind: "image",
        url: URL.createObjectURL(await response.blob()),
      };
    const body = (await response.json()) as {
      path: string;
      text: string;
    };
    return {
      kind: "text",
      path: body.path,
      text: body.text,
    };
  } catch (why) {
    return {
      kind: "refused",
      says: refusal(why, machine),
    };
  }
}

type RepositoryFile =
  | {
      kind: "text";
      text: string;
      type: string;
    }
  | {
      kind: "picture";
      bytes: string;
      type: string;
    };

function repositoryFile(machine: Machine, id: string, path: string) {
  return getJson<RepositoryFile>(
    machine,
    `/api/sessions/repository_file?session_id=${encodeURIComponent(id)}&path=${encodeURIComponent(path)}`,
  );
}

export async function readLinkedFile(machine: Machine, id: string, path: string): Promise<Shown> {
  try {
    const file = await repositoryFile(machine, id, path);
    if (file.kind === "text")
      return {
        kind: "text",
        path,
        text: file.text,
      };
    return {
      kind: "image",
      url: `data:${file.type};base64,${file.bytes}`,
    };
  } catch (why) {
    return {
      kind: "refused",
      says: refusal(why, machine),
    };
  }
}

/** A picture the agent looked at with `Read`, from `/api/sessions/repository_file`, which serves what the Job viewed. */
export async function readViewedPicture(
  machine: Machine,
  id: string,
  path: string,
): Promise<ShownMedia> {
  try {
    const file = await repositoryFile(machine, id, path);
    return file.kind === "picture" && file.bytes !== undefined
      ? {
          kind: "picture",
          url: `data:${file.type ?? "image/png"};base64,${file.bytes}`,
        }
      : {
          kind: "refused",
          says: "This picture cannot be drawn here.",
        };
  } catch (why) {
    return {
      kind: "refused",
      says: refusal(why, machine),
    };
  }
}

/** A picture or a video the Job showed, for its row in the thread. A video plays from an address, since a video element cannot sign. */
export async function readShownMedia(
  machine: Machine,
  id: string,
  path: string,
): Promise<ShownMedia> {
  if (mediaKindOf(path) === "video") {
    let latest: string | undefined;
    const address = async () => {
      const said = await getJson<{
        address: string;
        media_type: string;
      }>(
        machine,
        `/api/sessions/shown/address?session_id=${encodeURIComponent(id)}&path=${encodeURIComponent(path)}`,
      );
      latest = machine.origin + said.address;
      return latest;
    };
    try {
      return {
        kind: "video",
        url: await address(),
        again: address,
        // The browser, which may play what the thread's player does not, at the address asked for last: an older one may have lapsed.
        open: () => void window.open(latest, "_blank", "noopener"),
      };
    } catch (why) {
      return {
        kind: "refused",
        says: refusal(why, machine),
      };
    }
  }
  const read = await readShown(machine, id, path);
  return read.kind === "image"
    ? {
        kind: "picture",
        url: read.url,
      }
    : read.kind === "refused"
      ? read
      : {
          kind: "refused",
          says: "This picture cannot be drawn here.",
        };
}
