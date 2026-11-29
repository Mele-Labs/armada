// The fixture's To review: every live Job's `waiting_for`, read as Fleet's `list_to_review` reads it
// (`crates/fleet/src/session_host/to_review.rs`), so an answer the fixture takes off a Job's list leaves this one too.
// The rows are a short reading of `needs_you_of`: enough act and dismiss for the phone to pick each item's form.

import type {
  ArtifactPart,
  ItemForm,
  JobArtifact,
  NeedsYouAct,
  NeedsYouDismiss,
  NeedsYouGlyphKind,
  PreviewOfferRow,
  PreviewOffers,
  SessionThread,
  ToReview,
  ToReviewAnswer,
  ToReviewGroup,
  ToReviewHead,
  ToReviewItem,
  ToReviewKind,
  WaitingItem,
} from "../wire";

import type { FixtureMac } from "./wire";

/** The sub project and the feature each fixture Job is filed under, so the list shows every kind of head. */
const SUB_PROJECT = {
  id: "sp-phone",
  name: "Phone review",
  goal: "Answer everything that needs me from the phone",
};
const POCKET = {
  project: "armada",
  slug: "pocket",
  title: "Pocket",
  area: "bridge",
  area_title: "Bridge",
  area_place: 1,
  place: 3,
};
const FILED: Record<string, "sub_project" | "feature"> = {
  f1: "sub_project",
  rv: "sub_project",
  g7: "feature",
};

/** Words besides the options, where Fleet takes them. */
const CHOICE_ONLY: readonly string[] = [
  "permission",
  "slot_choice",
  "delivery",
  "first_message",
  "held_child",
  "browser_ask",
];

/** `pressed` in `needs_you.rs`, short: what the row's press does before it is known to be a thing to do. */
function pressedOf(item: WaitingItem, job: string): NeedsYouAct {
  switch (item.source) {
    case "plan":
      return {
        kind: "open_plan",
      };
    case "sketch":
      return {
        kind: "open_sketch",
        title: item.id.replace(/^sketch:/, ""),
      };
    case "document":
      return {
        kind: "open_document",
        path: item.id.replace(/^document:/, ""),
      };
    case "draft":
      return {
        kind: "open_draft",
        row: item.id.replace(/^draft:/, ""),
      };
  }
  if ((item.options ?? []).length > 0)
    return {
      kind: "answer",
      options: item.options ?? [],
      other: !CHOICE_ONLY.includes(item.source),
    };
  const command = item.act?.kind === "run" ? item.act.target : undefined;
  if (command?.startsWith("scripts/preview --restart") === true)
    return {
      kind: "restart",
      label: "Refresh preview",
      build: "preview",
      adopt: false,
      command,
    };
  if ((item.steps ?? []).length > 0)
    return {
      kind: "steps",
      steps: item.steps ?? [],
      ...(command === undefined
        ? {}
        : {
            command,
          }),
    };
  const words = item.source === "agent" || item.source === "replied";
  if (item.act === undefined)
    return words
      ? {
          kind: "reply",
        }
      : {
          kind: "none",
        };
  switch (item.act.kind) {
    case "walk":
      return {
        kind: "walk",
        url: item.act.target,
      };
    case "answer":
      return words
        ? {
            kind: "reply",
          }
        : {
            kind: "answer",
            options: [],
            other: false,
          };
    case "approve_pr":
      return {
        kind: "approve_pr",
        target: item.act.target,
      };
    case "run":
      return {
        kind: "run",
        command: item.act.target,
      };
    case "message":
      return item.act.target === job
        ? {
            kind: "message",
          }
        : {
            kind: "open_job",
            id: item.act.target,
          };
    case "queue_stuck":
      return {
        kind: "queue_stuck",
        root: item.act.target,
      };
  }
}

/** An agent's item that asks nothing and runs nothing is something he does, then marks done. */
function actOf(item: WaitingItem, job: string): NeedsYouAct {
  const act = pressedOf(item, job);
  const answers = item.act?.kind === "answer";
  const toDo =
    item.source === "agent" &&
    (item.options ?? []).length === 0 &&
    !answers &&
    ![
      "walk",
      "run",
      "restart",
      "approve_pr",
    ].includes(act.kind) &&
    !(act.kind === "steps" && act.command !== undefined);
  return toDo
    ? {
        kind: "done",
        ...(item.steps === undefined
          ? {}
          : {
              steps: item.steps,
            }),
      }
    : act;
}

const GLYPH: Partial<Record<string, NeedsYouGlyphKind>> = {
  plan: "plan",
  sketch: "sketch",
  document: "document",
  draft: "draft",
  walk: "walk",
  window_ask: "walk",
  held_child: "linked_job",
};

function kindOf(item: WaitingItem, act: NeedsYouAct): ToReviewKind {
  switch (item.source) {
    case "plan":
    case "sketch":
    case "document":
    case "draft":
    case "ready_to_try":
    case "goal_met":
      return item.source;
    case "job_conflict":
    case "clash_order":
      return "clash";
    case "walk":
    case "window_ask":
      return "walk";
  }
  if (item.source === "done") return "done";
  if (act.kind === "run" || act.kind === "steps") return "command";
  if (act.kind === "done") return "to_do";
  if (act.kind === "restart") return "restart";
  if (act.kind === "approve_pr") return "pull_request";
  return "question";
}

function answerOf(
  item: WaitingItem,
  act: NeedsYouAct,
  thread: SessionThread,
  mac: FixtureMac,
): ToReviewAnswer {
  switch (item.source) {
    case "plan":
    case "sketch":
    case "document":
    case "draft":
    case "walk":
      return {
        op: "answer_items",
      };
    case "ready_to_try":
      return {
        op: "answer_ready_to_try",
        cards: (mac.tries?.[thread.session.id] ?? [])
          .filter((card) => card.state === "open")
          .map((card) => ({
            branch: card.branch,
            tip: card.tip,
            about: card.about,
          })),
      };
    case "first_message":
      return {
        op: "begin_session",
        session_id: thread.session.id,
      };
    case "held_child":
      return item.act === undefined
        ? {
            op: "press",
          }
        : {
            op: "begin_session",
            session_id: item.act.target,
          };
    case "done":
      return {
        op: "dismiss_waiting",
      };
    case "agent":
      if (item.approves === true)
        return {
          op: "answer_items",
        };
      return act.kind === "done"
        ? {
            op: "done_waiting",
          }
        : act.kind === "answer" || act.kind === "reply"
          ? {
              op: "answer_waiting",
            }
          : {
              op: "press",
            };
  }
  return {
    op: "answer_waiting",
  };
}

const dismissOf = (item: WaitingItem): NeedsYouDismiss =>
  item.source === "plan" || item.source === "first_message" ? "none" : "plain";

const scene = (titles: string[], color: string) =>
  JSON.stringify({
    nodes: titles.map((title, n) => ({
      id: `n${String(n)}`,
      kind: "box",
      x: n * 180,
      y: 0,
      w: 140,
      h: 48,
      title,
      color,
    })),
    edges: [],
  });

/** A part as an Operator's card or a Job's item holds it: open, and asking. */
const part = (id: string, content: object, asks = true) =>
  ({
    id,
    asks,
    state: "open",
    revision: 1,
    drawn: `${id}-1`,
    added: "2026-11-28T09:00:00Z",
    ...content,
  }) as ArtifactPart;

/** The three places the Operator's card asks about, in the order of its options. */
const PLACES = [
  "Header",
  "Tab bar",
  "Both",
];

const PLACEMENT = "Where does To review go in Pocket?";

/** The artifact the `rv` Job's own sketch item is about: one drawing, which asks. */
export const RV_SKETCH = "sketch:Review list layout";
export const RV_SKETCH_TEXT = "Does the review list read right?";

/** `rv`'s artifact, as `/api/sessions/artifacts` serves it: the drawing the item above draws as its form. */
export function rvArtifacts(): JobArtifact[] {
  return [
    {
      id: RV_SKETCH,
      title: "Review list layout",
      form: "sketch",
      revisions: [
        {
          number: 1,
          at: "2026-11-28T09:00:00Z",
          by: "agent",
          form: "sketch",
        },
      ],
      state: "asking",
      item: RV_SKETCH,
      parts: [
        part(RV_SKETCH, {
          kind: "drawing",
          scene: scene(
            [
              "Sub project",
              "Item",
              "Answer",
            ],
            "blue",
          ),
        }),
      ],
    },
  ];
}

const formOf = (artifact: JobArtifact): ItemForm => ({
  artifact: artifact.id,
  part: artifact.parts![0]!,
});

/** An Operator's card in To review: its own row, answered by `operator_answer`, with the Operator's pick first. */
function card(
  n: number,
  text: string,
  options: string[],
  extra: {
    form?: ItemForm;
    read?: string;
  },
): ToReviewItem {
  return {
    kind: "question",
    row: {
      id: `card:${String(n)}`,
      source: "agent",
      text,
      since: "2026-11-28T09:00:00Z",
      glyph: {
        kind: "question",
        said: text,
      },
      act: {
        kind: "answer",
        options: options.map((label) => ({
          label,
        })),
        other: false,
      },
      dismiss: "none",
    },
    order: 0,
    job: {
      id: "operator",
      title: "Operator",
    },
    project: "armada",
    answer: {
      op: "operator_answer",
      id: `turn:${String(n)}`,
    },
    ...(extra.form === undefined
      ? {}
      : {
          form: extra.form,
        }),
    ...(extra.read === undefined
      ? {}
      : {
          read: extra.read,
        }),
  };
}

/** The Operator's cards the fixture's To review lists, one in each form a card takes. */
export function operatorCards(): ToReviewItem[] {
  const READ =
    "Pocket opens on To review, so a header is seen first. A tab bar costs a tap on a small screen.";
  return [
    card(41, PLACEMENT, PLACES, {
      read: READ,
      form: {
        artifact: "card:41",
        part: part("place", {
          kind: "drawing",
          scene: scene(PLACES, "teal"),
        }),
      },
    }),
    card(42, "Which place suits To review in Pocket?", PLACES, {
      read: READ,
      form: {
        artifact: "card:42",
        part: part("place-takes", {
          kind: "takes",
          question: "Which place suits To review?",
          form: "pick",
          takes: PLACES.map((title, n) => ({
            id: `take-${String(n)}`,
            title,
            scene: scene(
              [
                title,
              ],
              "teal",
            ),
          })),
        }),
      },
    }),
    card(43, "Which place costs the least in Pocket?", PLACES, {
      read: READ,
      form: {
        artifact: "card:43",
        part: part(
          "place-table",
          {
            kind: "table",
            columns: [
              "Place",
              "Taps to reach",
              "Room on a small screen",
            ],
            rows: [
              [
                "Header",
                "1",
                "Full",
              ],
              [
                "Tab bar",
                "1",
                "Less",
              ],
              [
                "Both",
                "1",
                "Least",
              ],
            ],
          },
          false,
        ),
      },
    }),
    card(
      44,
      "Should To review stay the first screen?",
      [
        "Yes",
        "No",
      ],
      {
        read: "Pocket opens on it now.",
      },
    ),
  ];
}

/** What each Job item's form is, by the item's id. */
const FORMS: Record<string, ItemForm> = {
  [RV_SKETCH]: formOf(rvArtifacts()[0]!),
};

/** The list `GET /api/sessions/to_review` answers for this fixture Mac. */
export function toReviewOf(mac: FixtureMac): ToReview {
  const groups: ToReviewGroup[] = [];
  const into = (head: ToReviewHead, item: ToReviewItem) => {
    const key = JSON.stringify(head);
    const kept = groups.find((one) => JSON.stringify(one.head) === key);
    if (kept === undefined)
      groups.push({
        head,
        items: [
          item,
        ],
      });
    else kept.items.push(item);
  };
  for (const session of mac.live) {
    const thread = mac.threads[session.id];
    if (thread === undefined || thread.session.state === "ended") continue;
    const filed = FILED[session.id];
    (thread.session.waiting_for ?? []).forEach((one, at) => {
      const act = actOf(one, session.id);
      const item: ToReviewItem = {
        kind: kindOf(one, act),
        row: {
          id: one.id,
          source: one.source,
          text: one.text,
          since: one.since,
          glyph: {
            kind:
              GLYPH[one.source] ??
              (act.kind === "answer" ? "question" : act.kind === "run" ? "run" : "reply"),
            said: one.text,
          },
          act,
          dismiss: dismissOf(one),
        },
        order: at + 1,
        ...(one.why === undefined
          ? {}
          : {
              why: one.why,
            }),
        job: {
          id: session.id,
          title: session.title ?? session.id,
        },
        project: "armada",
        ...(filed === "sub_project"
          ? {
              sub_project: SUB_PROJECT,
            }
          : {}),
        ...(filed === "feature"
          ? {
              features: [
                POCKET,
              ],
            }
          : {}),
        answer: answerOf(one, act, thread, mac),
        ...(FORMS[one.id] === undefined
          ? {}
          : {
              form: FORMS[one.id]!,
            }),
        ...(one.operator_read === undefined
          ? {}
          : {
              operator_read: one.operator_read,
            }),
      };
      into(
        filed === "sub_project"
          ? {
              kind: "sub_project",
              ...SUB_PROJECT,
            }
          : filed === "feature"
            ? {
                kind: "feature",
                ...POCKET,
              }
            : {
                kind: "neither",
              },
        item,
      );
    });
  }
  for (const one of mac.cards ?? [])
    into(
      {
        kind: "neither",
      },
      one,
    );
  const rank = (head: ToReviewHead) =>
    head.kind === "sub_project" ? 0 : head.kind === "feature" ? 1 : 2;
  return {
    groups: groups.sort((a, b) => rank(a.head) - rank(b.head)),
  };
}

/** What `GET /api/fleet/build/offers` answers for this fixture Mac: each open Ready to try card's branch, checked as `checks` says. */
export function offersOf(mac: FixtureMac): PreviewOffers {
  const offers: PreviewOfferRow[] = Object.entries(mac.tries ?? {}).flatMap(([job, cards]) =>
    cards
      .filter((card) => card.state === "open")
      .map((card) => {
        const state = mac.checks?.[card.branch] ?? "ready";
        return {
          branch: card.branch,
          tip: card.tip,
          session_id: job,
          title: mac.live.find((one) => one.id === job)?.title ?? job,
          about: card.about,
          offered_at: card.offered_at,
          state,
          ...(state === "failed"
            ? {
                why: "error[E0425]: cannot find value `slot` in this scope",
              }
            : {}),
          in_build: mac.restarting === true ? false : card.in_build,
        };
      }),
  );
  const fresh = offers.filter((one) => one.state === "ready" && !one.in_build);
  return {
    offers,
    ...(mac.restarting === true
      ? {
          restarting: true,
        }
      : {}),
    ...(fresh.length === 0
      ? {}
      : {
          refresh: {
            id: "fixture",
            branches: fresh.map((one) => one.branch),
            keeps: [],
          },
        }),
  };
}
