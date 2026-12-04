// A score vote's marks while he makes them: a keep or a drop on each named part of each take, by the part's name. A part
// with no mark is no vote. What goes to Fleet is `AnswerPart.marks`; what comes back is the artifact's newest score cast.

import type { JobArtifact, PartTake, VoteMark } from "./wire";

/** His marks by take, then by part name: `true` keeps it, `false` drops it. */
export type Marks = Readonly<Record<string, Readonly<Record<string, boolean>>>>;

/** The next mark a tap gives a part: blank, keep, drop, then blank again. */
export function cycled(marks: Marks, take: string, part: string): Marks {
  const now = marks[take]?.[part];
  const { [part]: _, ...rest } = marks[take] ?? {};
  return {
    ...marks,
    [take]:
      now === undefined
        ? {
            ...rest,
            [part]: true,
          }
        : now
          ? {
              ...rest,
              [part]: false,
            }
          : rest,
  };
}

/** Every part of one take kept, or every part dropped, over whatever it held. */
export const allOf = (
  marks: Marks,
  take: string,
  parts: readonly string[],
  keep: boolean,
): Marks => ({
  ...marks,
  [take]: Object.fromEntries(
    parts.map((part) => [
      part,
      keep,
    ]),
  ),
});

/** The marks as Fleet takes them, take by take in the takes' order and part by part in the parts' order. */
export const marksOf = (
  marks: Marks,
  takes: readonly PartTake[],
  parts: readonly string[],
): VoteMark[] =>
  takes.flatMap((take) =>
    parts.flatMap((part) => {
      const keep = marks[take.id]?.[part];
      return keep === undefined
        ? []
        : [
            {
              take: take.id,
              part,
              keep,
            },
          ];
    }),
  );

/** The takes he has not marked at all. */
export const untouched = (marks: Marks, takes: readonly PartTake[]): PartTake[] =>
  takes.filter((take) => Object.keys(marks[take.id] ?? {}).length === 0);

/** The line Send says first while a take has no marks: "Weekly status and Decision have no marks yet". */
export function untouchedLine(titles: readonly string[]): string {
  const named =
    titles.length < 2
      ? (titles[0] ?? "")
      : `${titles.slice(0, -1).join(", ")} and ${titles.at(-1)!}`;
  return `${named} ${titles.length === 1 ? "has" : "have"} no marks yet`;
}

/** The marks he sent on a part, read back from the artifact's newest score cast of it. */
export function castOf(artifact: JobArtifact, part: string): Marks | undefined {
  const cast = (artifact.votes ?? []).find(
    (one) => one.vote === part && one.result.form === "score",
  );
  if (cast?.result.form !== "score") return undefined;
  const marks: Record<string, Record<string, boolean>> = {};
  for (const one of cast.result.marks)
    marks[one.take] = {
      ...marks[one.take],
      [one.part]: one.keep,
    };
  return marks;
}
