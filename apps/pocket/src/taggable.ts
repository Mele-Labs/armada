// What `@` offers in a Job's message box: the Mac's other live Jobs, then the Job's project's features, each with its
// area beside it, then the design catalogue's entries and the live artifacts of the project's Jobs. A picked one goes out in the message's `mentions`, which Fleet turns into a line for the agent.

import { useEffect, useState } from "react";
import { getJson } from "./client";
import type {
  DesignCatalogueBody,
  FeaturesBody,
  PhoneSession,
  ProjectArtifactsBody,
} from "./gateway";
import type { Machine } from "./machines";
import type { ComposerTag } from "./kit/components/compositions/SessionComposer/InlineTag";
import type { SessionTag } from "./wire";

/** The other Jobs that are running or waiting, each as a tag once: a draft or an ended Job is none, and neither is one with no title to name it by. */
export function jobTags(live: readonly PhoneSession[], self: string): ComposerTag[] {
  const seen = new Set<string>([
    self,
  ]);
  return live.flatMap((one) => {
    if (seen.has(one.id) || one.held || one.ended_at !== undefined || one.title === undefined)
      return [];
    seen.add(one.id);
    return [
      {
        kind: "session" as const,
        id: one.id,
        title: one.title,
      },
    ];
  });
}

/** A project's features in the library's order, each tagged `<project id>/<slug>` with its area's title. One a Job named and the catalog does not hold yet (`pending`) is left out. */
export function featureTags(library: FeaturesBody): ComposerTag[] {
  return library.areas.flatMap((area) =>
    area.features
      .filter((one) => one.state !== "pending")
      .map((one) => ({
        kind: "feature" as const,
        id: `${library.project}/${one.slug}`,
        title: one.title,
        area: area.title,
      })),
  );
}

/** The features of `project` on this Mac, read once per Job opened. Nothing where the Job is in none, or the Mac does not answer. */
export function useFeatureTags(machine: Machine, project: string | undefined): ComposerTag[] {
  const [tags, setTags] = useState<ComposerTag[]>([]);
  useEffect(() => {
    setTags([]);
    if (project === undefined) return;
    let gone = false;
    getJson<FeaturesBody>(machine, `/api/features?project=${encodeURIComponent(project)}`).then(
      (read) => !gone && setTags(featureTags(read)),
      () => undefined,
    );
    return () => {
      gone = true;
    };
  }, [
    machine.origin,
    project,
  ]);
  return tags;
}

/** The catalogue's components, then its patterns, each tagged `<kind>/<name>` with its kind beside it. A component's file goes as its `url`. */
export function designTags(
  components: DesignCatalogueBody["components"],
  patterns: DesignCatalogueBody["patterns"],
): ComposerTag[] {
  const named = new Set<string>();
  return [
    ...(components ?? []).flatMap((one) => {
      if (named.has(one.name)) return [];
      named.add(one.name);
      return [
        {
          kind: "design" as const,
          id: `component/${one.name}`,
          title: one.name,
          area: "component",
          ...(one.file === ""
            ? {}
            : {
                url: one.file,
              }),
        },
      ];
    }),
    ...(patterns ?? []).map((one) => ({
      kind: "design" as const,
      id: `pattern/${one.name}`,
      title: one.name,
      area: "pattern",
    })),
  ];
}

/** The design catalogue `session` reads, its components then its patterns, read once per Job opened. Nothing where the Mac does not answer. */
export function useDesignTags(machine: Machine, session: string): ComposerTag[] {
  const [tags, setTags] = useState<ComposerTag[]>([]);
  useEffect(() => {
    setTags([]);
    let gone = false;
    const read = (area: string) =>
      getJson<DesignCatalogueBody>(
        machine,
        `/api/sessions/design_catalogue?area=${area}&session_id=${encodeURIComponent(session)}`,
      );
    Promise.all([
      read("components"),
      read("patterns"),
    ]).then(
      ([components, patterns]) =>
        !gone && setTags(designTags(components.components, patterns.patterns)),
      () => undefined,
    );
    return () => {
      gone = true;
    };
  }, [
    machine.origin,
    session,
  ]);
  return tags;
}

/** A project's live artifacts in Fleet's order, newest first, each tagged `<job id>/<artifact id>` with its form beside it and its Job's title at the end. */
export const artifactTags = (artifacts: ProjectArtifactsBody): ComposerTag[] =>
  artifacts.map((one) => ({
    kind: "artifact" as const,
    id: `${one.job}/${one.id}`,
    title: one.title,
    area: one.form,
    job: one.job_title,
  }));

/** The live artifacts of `project`'s Jobs on this Mac, read once per Job opened. Nothing where the Job is in none, or the Mac does not answer. */
export function useArtifactTags(machine: Machine, project: string | undefined): ComposerTag[] {
  const [tags, setTags] = useState<ComposerTag[]>([]);
  useEffect(() => {
    setTags([]);
    if (project === undefined) return;
    let gone = false;
    getJson<ProjectArtifactsBody>(
      machine,
      `/api/sessions/project_artifacts?project=${encodeURIComponent(project)}`,
    ).then(
      (read) => !gone && setTags(artifactTags(read)),
      () => undefined,
    );
    return () => {
      gone = true;
    };
  }, [
    machine.origin,
    project,
  ]);
  return tags;
}

/** What a sent message tags, as the wire carries it: the kind, the id and the title, and not the area a row said beside it. */
export const mentionsOf = (tags: readonly ComposerTag[]): SessionTag[] =>
  tags.map((one) => ({
    kind: one.kind,
    id: one.id,
    title: one.title,
    ...(one.url === undefined
      ? {}
      : {
          url: one.url,
        }),
  }));
