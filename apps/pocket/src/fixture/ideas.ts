// The fixture's projects and their ideas: Armada's across every stage, Store's with a few, Docs with none. Answered on the studio
// Mac, the one `seedMates` gave its first mates, so the lists the tests count are unchanged. An idea added here is kept for the
// run, as Fleet keeps one in the project's file.

import type {
  BlockDocument,
  IdeaMove,
  IdeaStage,
  Project,
  ProjectPage,
  ProjectPageRef,
  ProjectRow,
  Projects,
} from "../wire";

import type { Answered, Posted } from "./gateway";
import type { FixtureMac } from "./wire";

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

const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();

type Maker = "person" | "fleet" | "job";

const move = (
  id: string,
  from: IdeaStage,
  to: IdeaStage,
  by: Maker,
  minutes: number,
): IdeaMove => ({
  id,
  from,
  to,
  at: ago(minutes),
  by:
    by === "person"
      ? {
          kind: "person",
        }
      : by === "fleet"
        ? {
            kind: "fleet",
            fact: {
              kind: "plan_approved",
              session_id: "s-plan",
            },
          }
        : {
            kind: "job",
            holder: {
              session_id: "s-design",
              title: "Design the offline queue",
            },
          },
});

const idea = (
  id: string,
  manifest: string,
  title: string,
  stage: IdeaStage,
  extra: Partial<
    Extract<
      ProjectRow,
      {
        kind: "task";
      }
    >
  > = {},
): ProjectRow => ({
  kind: "task",
  id,
  manifest_id: manifest,
  title,
  notes: "",
  state: stage === "done" ? "done" : "open",
  stage,
  ...extra,
});

const armada = (): ProjectRow[] => [
  idea("i-offline", "armada", "Keep the Jobs list readable with no signal", "idea", {
    last_move: move("m1", "idea", "idea", "person", 12),
  }),
  idea("i-voice", "armada", "Say an idea instead of typing it", "idea"),
  idea("i-sounds", "armada", "A sound when a Job needs you", "shaping", {
    page: true,
    last_move: move("m2", "idea", "shaping", "job", 95),
  }),
  idea("i-search", "armada", "Search every Job's thread", "planned", {
    page: true,
    last_move: move("m3", "shaping", "planned", "fleet", 60 * 26),
  }),
  idea("i-queue", "armada", "Merge queue shown on the Pull requests tab", "building", {
    pulls: [
      {
        number: 4364,
        manifest_id: "armada",
        state: "open",
      },
    ],
    last_move: move("m4", "planned", "building", "fleet", 40),
  }),
  idea("i-fold", "armada", "Fold finished Jobs under their starter", "landed", {
    pulls: [
      {
        number: 4311,
        manifest_id: "armada",
        state: "merged",
      },
    ],
    last_move: move("m5", "building", "landed", "fleet", 60 * 5),
  }),
  idea("i-mate", "armada", "Pin the first mate over the Jobs list", "in_your_build", {
    last_move: move("m6", "landed", "in_your_build", "fleet", 60 * 30),
  }),
  idea("i-theme", "armada", "Follow the Mac's light and dark setting", "done", {
    last_move: move("m7", "in_your_build", "done", "person", 60 * 24 * 6),
  }),
  idea("i-pair", "armada", "Pair from a link", "done", {
    last_move: move("m8", "in_your_build", "done", "person", 60 * 24 * 20),
  }),
];

const store = (): ProjectRow[] => [
  idea("s-limit", "store", "Rate limit joins per account", "shaping", {
    last_move: move("n1", "idea", "shaping", "person", 60 * 3),
  }),
  idea("s-claims", "store", "Show a claim's age", "idea"),
  idea("s-export", "store", "Export claims as a table", "planned", {
    last_move: move("n2", "shaping", "planned", "person", 60 * 24 * 2),
  }),
];

const refOf = (row: ProjectRow): ProjectPageRef => ({
  id: row.id,
  kind: "idea",
  title: row.kind === "task" ? row.title : row.id,
  row: row.id,
  revision: 3,
  edited_at: ago(60 * 2),
});

const project = (id: string, name: string, manifest: string, rows: ProjectRow[]): Project => ({
  id,
  name,
  rows,
  pages: rows.filter((one) => one.kind === "task" && one.page === true).map(refOf),
  members: [
    {
      manifest_id: manifest,
    },
  ],
  place: {
    place: "this_mac",
  },
});

/** What an idea's page says, in blocks. */
const documentOf = (title: string): BlockDocument => ({
  title,
  kind: "idea",
  blocks: [
    {
      type: "prose",
      text: "The phone shows the list it last read, with its age, when the Mac does not answer.",
    },
    {
      type: "heading",
      text: "Why",
      level: 2,
    },
    {
      type: "prose",
      text: "An empty screen reads as a **broken app**. A list with its age reads as **old data**.",
    },
    {
      type: "callout",
      title: "Open",
      text: "Whether the list keeps a day or only the last read.",
      tone: "caution",
    },
    {
      type: "heading",
      text: "Plan",
      level: 2,
    },
    {
      type: "prose",
      text: "Keep the last answer of each list, mark it with its age, and read it again when the Mac answers.",
    },
  ],
});

type World = Projects;
const worlds = new WeakMap<FixtureMac, World>();

const worldOf = (mac: FixtureMac): World => {
  const held = worlds.get(mac);
  if (held !== undefined) return held;
  const made: World = {
    projects: [
      project("armada", "Armada", "armada", armada()),
      project("store", "Store", "store", store()),
      project("docs", "Docs", "docs", []),
    ],
    loose: [],
    left_out: [],
  };
  worlds.set(mac, made);
  return made;
};

/** A projects route answered; undefined for any other call, and on a Mac with no first mates, which holds no projects. */
export function ideasAnswered(
  mac: FixtureMac,
  posted: Posted[],
  method: string,
  path: string,
  body: string,
): Answered | undefined {
  if (mac.mates === undefined) return undefined;
  if (method === "GET" && path === "/api/projects") return json(worldOf(mac));
  const page = /^\/api\/projects\/([^/]+)\/pages\/([^/]+)$/.exec(path);
  if (method === "GET" && page !== null) {
    const held = worldOf(mac).projects.find((one) => one.id === decodeURIComponent(page[1] ?? ""));
    const ref = held?.pages?.find((one) => one.id === decodeURIComponent(page[2] ?? ""));
    if (ref === undefined) return said(404, "That project has no such page.");
    const answer: ProjectPage = {
      page: ref,
      document: documentOf(ref.title),
    };
    return json(answer);
  }
  if (method === "POST" && path === "/api/projects/tasks") {
    const sent = JSON.parse(body) as {
      manifest_id: string;
      project?: string;
      title: string;
    };
    posted.push({
      path,
      body: sent,
    });
    const held = worldOf(mac).projects.find((one) => one.id === sent.project);
    if (held === undefined) return said(404, "No project has that id on this Mac.");
    if (sent.title.trim() === "") return said(400, "A task needs a title.");
    held.rows.push(
      idea(
        `i-${String(held.rows.length + 1)}-${String(Date.now())}`,
        sent.manifest_id,
        sent.title,
        "idea",
        {
          last_move: move(`m-${String(Date.now())}`, "idea", "idea", "person", 0),
        },
      ),
    );
    return json(worldOf(mac));
  }
  return undefined;
}
