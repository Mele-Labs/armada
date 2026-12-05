// A project's ideas on the phone, as native's Ideas tab reads them (`crates/bridge-native/src/ideas`): its task rows grouped by
// stage in the order an idea moves, each with who moved it last and when, and a new one added with `add_project_task`.

import { useEffect, useMemo, useState } from "react";

import type { IdeaMove, IdeaStage, NewProjectTask, Project, Projects, ProjectRow } from "./wire";

import { call, refusal } from "./client";
import { onChange, type Mac } from "./fleet";
import { ageOf } from "./kit/components/time-format";
import type { Machine } from "./machines";

/** The stages in the order an idea moves through them. */
export const STAGES: readonly IdeaStage[] = [
  "idea",
  "shaping",
  "planned",
  "building",
  "landed",
  "in_your_build",
  "done",
];

/** A stage's name, as native's `model::title` says it. */
export const STAGE_NAMES: Record<IdeaStage, string> = {
  idea: "Idea",
  shaping: "Shaping",
  planned: "Planned",
  building: "Building",
  landed: "Landed",
  in_your_build: "In your build",
  done: "Done",
};

/** The stage whose hue and tint `--stage-<this>` carries. */
export const stageSlug = (stage: IdeaStage): string => stage.replaceAll("_", "-");

export type Idea = {
  id: string;
  manifest: string;
  title: string;
  stage: IdeaStage;
  /** Pull request numbers, in the order linked. */
  pulls: number[];
  moved?: IdeaMove;
  /** The row has a page to read. */
  page: boolean;
};

/** A stage Fleet sent that this app does not know reads as the first, as `IdeaStage` says. */
const known = (stage: IdeaStage | undefined): IdeaStage =>
  stage !== undefined && STAGES.includes(stage) ? stage : "idea";

/** The ideas of a project's rows, in the order Fleet keeps them. */
export function ideasOf(rows: readonly ProjectRow[]): Idea[] {
  return rows.flatMap((row) =>
    row.kind !== "task"
      ? []
      : [
          {
            id: row.id,
            manifest: row.manifest_id,
            title: row.title,
            stage: known(row.stage),
            pulls: (row.pulls ?? []).map((one) => one.number),
            ...(row.last_move === undefined
              ? {}
              : {
                  moved: row.last_move,
                }),
            page: row.page === true,
          },
        ],
  );
}

/** Each stage that holds an idea, in stage order, with its ideas in the order given. A stage with none is not listed. */
export function byStage(ideas: readonly Idea[]): {
  stage: IdeaStage;
  ideas: Idea[];
}[] {
  return STAGES.map((stage) => ({
    stage,
    ideas: ideas.filter((one) => one.stage === stage),
  })).filter((group) => group.ideas.length > 0);
}

/** Who moved an idea last, as native's table says it: You, Fleet, or the Job's title. */
export const moverOf = (move: IdeaMove): string =>
  move.by.kind === "person"
    ? "You"
    : move.by.kind === "fleet"
      ? "Fleet"
      : move.by.holder.title?.trim() || "A Job";

/** The last move as a row says it: who, then how long ago. Nothing for an idea never moved. */
export function movedOf(move: IdeaMove | undefined, now = Date.now()): string {
  if (move === undefined) return "";
  const at = Date.parse(move.at);
  return Number.isNaN(at) ? moverOf(move) : `${moverOf(move)}, ${ageOf(at, now)}`;
}

/**
 * The project a Job's name and Mac stand for, by the id the Jobs list carries: where the Ideas row of the picked project
 * leads. A project no Job is in has none the phone can name.
 */
export function projectOf(
  macs: readonly Mac[],
  name: string,
):
  | {
      origin: string;
      project: string;
    }
  | undefined {
  for (const mac of macs) {
    if (!mac.paired) continue;
    const found = mac.live.find((one) => one.project === name && one.project_id !== undefined);
    if (found?.project_id !== undefined)
      return {
        origin: mac.machine.origin,
        project: found.project_id,
      };
  }
  return undefined;
}

export type ProjectRead = {
  /** The project, once the Mac listed it. */
  project?: Project;
  /** The Mac's sentence where it refused or did not answer. */
  error?: string;
  /** The Mac listed its projects and this one is not among them. */
  missing?: true;
};

/** `GET /api/projects`, read again when the Mac's stream says something changed. */
export function useProject(
  machine: Machine | undefined,
  id: string,
): [
  ProjectRead,
  (projects: Projects) => void,
] {
  const [read, setRead] = useState<ProjectRead>({});
  const [epoch, setEpoch] = useState(0);
  const origin = machine?.origin;
  useEffect(() => {
    if (machine === undefined) return;
    return onChange((changed) => {
      if (changed === machine.origin) setEpoch((was) => was + 1);
    });
  }, [
    origin,
  ]);
  useEffect(() => {
    if (machine === undefined) return;
    let gone = false;
    void call(machine, "/api/projects").then(
      async (response) => {
        const all = (await response.json()) as Projects;
        if (!gone) setRead(readOf(all, id));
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
    origin,
    id,
    epoch,
  ]);
  return [
    read,
    (projects) => setRead(readOf(projects, id)),
  ];
}

const readOf = (all: Projects, id: string): ProjectRead => {
  const project = all.projects.find((one) => one.id === id);
  return project === undefined
    ? {
        missing: true,
      }
    : {
        project,
      };
};

/** The repository a new idea goes in: the first the project holds, else the one its first row is in. */
export const homeManifest = (project: Project): string | undefined =>
  project.members[0]?.manifest_id ?? project.rows.find((one) => one.kind === "task")?.manifest_id;

/**
 * `add_project_task`: an idea at the end of the project's rows, from the person's words. Answers the project list as it stands
 * after, else the Mac's sentence.
 */
export async function addIdea(
  machine: Machine,
  project: Project,
  title: string,
): Promise<
  | {
      projects: Projects;
    }
  | {
      says: string;
    }
> {
  const manifest = homeManifest(project);
  if (manifest === undefined)
    return {
      says: "This project holds no repository to put an idea in.",
    };
  const task: NewProjectTask = {
    manifest_id: manifest,
    project: project.id,
    title: title.trim(),
    notes: "",
  };
  try {
    const response = await call(machine, "/api/projects/tasks", {
      method: "POST",
      body: task,
    });
    return {
      projects: (await response.json()) as Projects,
    };
  } catch (why) {
    return {
      says: refusal(why, machine),
    };
  }
}

/** The ideas of a project, memoised on its rows. */
export const useIdeas = (project: Project | undefined): Idea[] =>
  useMemo(
    () => (project === undefined ? [] : ideasOf(project.rows)),
    [
      project,
    ],
  );
