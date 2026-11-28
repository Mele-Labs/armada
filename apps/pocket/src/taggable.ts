// What `@` offers in a Job's message box: the Mac's other live Jobs, then the Job's project's features, each with its
// area beside it. A picked one goes out in the message's `mentions`, which Fleet turns into a line for the agent.

import { useEffect, useState } from "react";
import { getJson } from "./client";
import type { FeaturesBody, PhoneSession } from "./gateway";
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
