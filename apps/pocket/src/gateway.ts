// What the Phone Gateway sends the phone (crates/pocket/src/phone_sessions.rs, live.rs).
// Hand-mirrored: the Gateway trims Fleet's Session to an allowlist, so this is not
// `SessionRecord` in `./wire`, and nothing here is generated.

import type { SessionState } from "./kit/components/compositions/SessionFrame/SessionFrame";
import type { SessionMode, SessionUpload } from "./wire";

/**
 * One `data:` line of GET /api/live. `resync` means read the lists again. `operator` is what the Operator did with
 * a dispatch it held, and `queued` that what waits for a sleeping Mac changed: read `/api/queued` again.
 */
export type LiveChange = {
  change: "session" | "resync" | "operator" | "queued";
  session_id?: string;
  dispatched?: OperatorDispatched;
};

/** The fields of Fleet's event `operator.dispatched`: what became of a dispatch. */
export type OperatorDispatched = {
  dispatch_id: string;
  manifest_id: string;
  way: "started" | "handed" | "asked" | "parked";
  session_id?: string;
  title?: string;
};

export type PhoneChoice = {
  label: string;
  description?: string;
};

export type PhoneQuestion = {
  question: string;
  header?: string;
  multi_select: boolean;
  options: PhoneChoice[];
};

/** What a Session is held on. A Terminal Session has one only while Fleet holds its question. */
export type PhoneAsk = {
  ask_id: string;
  tool: string;
  detail?: string;
  /** Empty for a permission ask, which is answered with one of `offers`. */
  questions?: PhoneQuestion[];
  offers: ("allow_once" | "refuse")[];
};

export type PhoneSession = {
  id: string;
  title?: string;
  repository?: string;
  kind: "hosted" | "terminal";
  waiting: boolean;
  /** A turn is running. */
  working: boolean;
  /** RFC 3339 instants; the phone counts ages itself. */
  started_at: string;
  ended_at?: string;
  waiting_since?: string;
  ask?: PhoneAsk;
  /** Held on its start card: a draft Job, which runs nothing until Send. */
  held: boolean;
  /** The Job that started it. */
  from?: {
    id: string;
    title: string;
  };
  context_tokens?: number;
  context_window?: number;
  /** The Job said, through all_done, that nothing is left. Present while the claim stands. */
  done_since?: string;
  done_summary?: string;
  /** What Fleet read of the turn. */
  standing?: "working" | "stuck" | "stopped" | "replied" | "done" | "idle";
  /** Parked by the owner: nothing is asked of him until he resumes it. */
  paused?: boolean;
  /** The plan's limit holds it until this instant. */
  limited_until?: string;
  /** What keeps it open besides the owner, in Fleet's order. */
  held_open_by?: PhoneHold[];
  /** It starts when another Job's condition is met. */
  starts_when?: {
    on: {
      id: string;
      title: string;
    };
    when: "ends" | "plan" | "pushed" | "lands";
    part_title?: string;
    pull_number?: number;
  };
  /** Why its agent would not start. */
  start_failed?: string;
  /** Not running and not parked: why, and what Fleet is doing about it. */
  stopped?: {
    reason: "turn_ended" | "tasks_open" | "process_gone" | "fleet_down";
    restart: "none" | "queued" | "running" | "failed";
    repair?: "running" | "failed" | "held";
    gave_up?: boolean;
    down?: {
      from: string;
      to: string;
    };
  };
  /** Its first open pull request whose Checks failed. */
  failing_pull?: number;
  /** Never spoken in: no title, no turn and nothing attached. */
  blank?: boolean;
  /** The proposer is reading the request, and it starts on the answer. */
  reading?: boolean;
  /**
   * What native's row reads off the Job record, asked of the Gateway and absent until it sends them: Fleet's mark, the
   * project the list groups under, the last turn's instant, the pull request and issue attached, the workflow step and what
   * the Job is doing now. A row draws nothing for one that is absent.
   */
  mark?: {
    state: SessionState | "ready";
    lamp: "needs" | "ready" | "failed" | "running" | "done" | "idle";
    group: "needs" | "ready" | "working" | "held" | "done";
  };
  project?: string;
  last_turn_at?: string;
  pull?: number;
  issue?: {
    number: string;
    title: string;
  };
  step?: string;
  now?: string;
  /**
   * What the owner does for what a row owes (`PhoneOwes` in `crates/pocket/src/phone_sessions.rs`): the kinds of its Needs
   * you items, else of its Ready for you items, once each. Absent where none is one of the six, and the row then reads an
   * `ask` for Answer or Approve.
   */
  owes?: ("answer" | "run" | "approve" | "try" | "walk" | "read")[];
};

export type PhoneHold =
  | {
      kind: "watch";
      name: string;
    }
  | {
      kind: "job";
      name: string;
    }
  | {
      kind: "pull_request";
      number: number;
      on: "queue" | "auto_merge" | "checks";
      auto_merge?: boolean;
    };

/** GET /api/sessions: the live Sessions only. The phone takes Needs you from the ones waiting. */
export type SessionsBody = {
  sessions: PhoneSession[];
};

/** One question's choice: the option labels, or the person's own words. */
export type ChosenAnswer = {
  question: string;
  chosen: string[];
};

/**
 * POST /api/sessions/answer. 204 on success; 409 for a Session not
 * holding a question, or a stale `ask_id`; the body is a sentence to show.
 * `answer` is a decision for a permission ask, the choices for a question.
 */
export type AnswerBody = {
  session_id: string;
  ask_id?: string;
  answer: "allow_once" | "refuse" | ChosenAnswer[];
};

/** GET /api/plan_usage: Fleet's `PlanUsage` as it is. */
export type { PlanUsage as PlanUsageBody } from "./wire";

/**
 * GET /api/features?project=<id>: Fleet's `FeatureLibrary`, the fields the `@` offer reads. A feature's `area` is its
 * area's slug, and the area's own `title` is the one beside it. `pending` is named by a Job and not yet in the catalog.
 */
export type FeaturesBody = {
  project: string;
  areas: {
    slug: string;
    title: string;
    features: {
      slug: string;
      area: string;
      title: string;
      state: "seeded" | "confirmed" | "pending";
    }[];
  }[];
};

/** GET /api/models: Fleet's `ModelChoices` as it is. */
export type { ModelChoices as ModelsBody } from "./wire";

/**
 * The Job acts, each forwarded to Fleet unchanged and answered with the `SessionRecord`:
 * `/api/sessions/begin` (`BeginSession`), `/api/sessions/stop`, `/pause`, `/resume` and `/close` (`{ session_id }`),
 * `/api/sessions/tune` (`TuneSession`), `/api/sessions/waiting/dismiss` (`DismissWaiting`),
 * `/api/sessions/sketch/answer` (`AnswerSketch`), `/api/sessions/document/answer` (`AnswerDocument`).
 * `/api/sessions/run/start` (`StartSessionRun`) answers 202 with `SessionRunUnderway`.
 */
export type JobOnly = {
  session_id: string;
};

/** POST /api/sessions/fork `{ session_id }`. 201 with the new Job. */
export type ForkedBody = {
  session: PhoneSession;
};

/** GET /api/repositories: the labels `DispatchBody.repository` may be. */
export type RepositoriesBody = string[];

/**
 * POST /api/sessions. 201 with the Session the text started; 400 for an unknown repository. `attachments` go with the
 * words as the Job's first message, and `model`, `effort` and `mode` start the Job on what the phone picked.
 */
export type DispatchBody = {
  text: string;
  repository: string;
  attachments?: SessionUpload[];
  /** What the Job's first turn runs on; absent, the Mac's own default. */
  model?: string;
  effort?: string;
  mode?: SessionMode;
};
export type DispatchedBody = {
  session: PhoneSession;
};

/**
 * POST /api/sessions/dispatch: the words go to the Operator. `mac` names another Mac, by the name the phone knows it by, and
 * is left out for the Mac the phone sends through. `kind` is a hint and nothing more. 400 for an unknown repository, 404 for
 * a Mac the Gateway does not know, 409 where the repository is in no project shared with that Mac.
 */
export type OperatorBody = {
  text: string;
  repository: string;
  kind?: "idea" | "feature" | "bug";
  mac?: string;
};

/** The 200 answer (`JobDispatched`, its Job trimmed): exactly one is present. `operator` is the id `operator.dispatched` names. */
export type OperatorAnswer = {
  session?: PhoneSession;
  operator?: string;
  parked?: string;
};

/** One act kept for a Mac that did not answer (`Queued`): the 202 answer of a send to it, and a row of GET /api/queued. */
export type QueuedAct = {
  id: string;
  /** The id of the Mac it waits for. */
  mac: string;
  /** `{ kind, body }`; a dispatch's body is the `DispatchJob` the phone sent, and any other kind is not the phone's. */
  act: {
    kind: string;
    body?: {
      request?: string;
      kind?: "idea" | "feature" | "bug";
      then?: {
        message?: {
          text: string;
        };
      }[];
    };
  };
  /** Milliseconds since the epoch, on the Mac that kept it. */
  since: number;
  /** What the Mac said when it refused the act: it stays, and is no longer sent, until taken back. */
  refused?: string;
};

/** GET /api/queued and POST /api/queued/take_back `{ id }`: 404 `fleet.queued_not_found`, 409 `fleet.queued_in_flight`. */
export type QueuedBody = {
  queued: QueuedAct[];
};
