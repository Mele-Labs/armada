// A score vote's marks while he makes them: one take picked, and any named parts he keeps from the others, by the part's
// name. Whatever he did not pick or keep is a drop. What goes to Fleet is `AnswerPart.marks`; what comes back is the
// artifact's newest score cast.

import type { JobArtifact, PartTake, VoteMark } from "./wire";

/** His marks by take, then by part name: `true` keeps it, `false` drops it. */
export type Marks = Readonly<Record<string, Readonly<Record<string, boolean>>>>;

/** A part of a take he did not pick, kept if it was not and left if it was. */
export function toggled(kept: Marks, take: string, part: string): Marks {
  const { [part]: was, ...rest } = kept[take] ?? {};
  return {
    ...kept,
    [take]:
      was === true
        ? rest
        : {
            ...rest,
            [part]: true,
          },
  };
}

/** Every named part of every take as Fleet takes it, in the takes' order and the parts' order: keep on the picked take and on each part he kept, drop on the rest. */
export const marksOf = (
  picked: string | undefined,
  kept: Marks,
  takes: readonly PartTake[],
  parts: readonly string[],
): VoteMark[] =>
  takes.flatMap((take) =>
    parts.map((part) => ({
      take: take.id,
      part,
      keep: take.id === picked || kept[take.id]?.[part] === true,
    })),
  );

/** The take a sent cast picked. The wire carries no pick, so it is the one take whose every named part was kept; with none or several it is not known. */
export function pickOf(
  cast: Marks,
  takes: readonly PartTake[],
  parts: readonly string[],
): string | undefined {
  const whole = takes.filter(
    (take) => parts.length > 0 && parts.every((part) => cast[take.id]?.[part] === true),
  );
  return whole.length === 1 ? whole[0]!.id : undefined;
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
