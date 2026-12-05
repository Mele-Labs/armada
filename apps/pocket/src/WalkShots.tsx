// A walk's step pictures on its card, as the Mac card's strip draws them: one small picture a step, read from the Mac once the
// strip comes into view, and a press that opens them over the whole screen to swipe through, each with its step's words.

import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Skeleton } from "./kit/components/primitives/Skeleton/Skeleton";
import type { ShownMedia } from "./kit/components/compositions/MediaRow/MediaRow";
import { Pictures, type Picture } from "./Pictures";
import type { WalkShot } from "./wire";

/** What the picture of each step came to: its address, or that the Mac would not send it. */
type Read = Record<number, string | null>;

/** A step's name, as the Mac card's caption says it. */
export const stepName = (at: number, of: number) => `Step ${String(at + 1)} of ${String(of)}`;

export function WalkShots({
  title,
  shots,
  read,
}: {
  title: string;
  shots: readonly WalkShot[];
  read: (path: string) => Promise<ShownMedia>;
}) {
  const strip = useRef<HTMLDivElement>(null);
  const [seen, setSeen] = useState(false);
  const [pictures, setPictures] = useState<Read>({});
  const [open, setOpen] = useState<number | undefined>(undefined);

  // Read only once the strip is on the screen: a thread of walks reads none it never scrolls to.
  useEffect(() => {
    const box = strip.current;
    if (box === null || seen) return;
    if (typeof IntersectionObserver === "undefined") {
      setSeen(true);
      return;
    }
    const watch = new IntersectionObserver((seenNow) => {
      if (seenNow.some((one) => one.isIntersecting)) setSeen(true);
    });
    watch.observe(box);
    return () => watch.disconnect();
  }, [
    seen,
  ]);

  // The thread redraws on every read of the Job, with new arrays and a new reader each time: the pictures are read again only
  // when the build's pictures are other ones.
  const reader = useRef(read);
  reader.current = read;
  const paths = shots.map((shot) => shot.picture).join("\n");
  useEffect(() => {
    if (!seen) return;
    let gone = false;
    setPictures({});
    void (async () => {
      for (const [at, path] of paths.split("\n").entries()) {
        const media = await reader.current(path);
        if (gone) return;
        setPictures((was) => ({
          ...was,
          [at]: media.kind === "picture" ? media.url : null,
        }));
      }
    })();
    return () => {
      gone = true;
    };
  }, [
    seen,
    paths,
  ]);

  const viewed: Picture[] = shots.map((shot, at) => ({
    id: `${String(at)}:${shot.picture}`,
    title: stepName(at, shots.length),
    src: pictures[at] ?? "",
    ...(shot.say.trim() === ""
      ? {}
      : {
          said: shot.say,
        }),
  }));

  return (
    <div ref={strip} className="pk-walk-shots" role="list" aria-label={`Steps of ${title}`}>
      {shots.map((shot, at) => {
        const src = pictures[at];
        const name =
          shot.say.trim() === ""
            ? stepName(at, shots.length)
            : `${stepName(at, shots.length)}: ${shot.say}`;
        return (
          <span
            key={`${String(at)}:${shot.picture}`}
            role="listitem"
            className="pk-walk-shots__item"
          >
            <button
              type="button"
              className="pk-walk-shots__step"
              aria-label={name}
              onClick={() => setOpen(at)}
            >
              {src === undefined ? (
                <Skeleton className="pk-walk-shots__wait" aria-hidden="true" />
              ) : src === null ? (
                <span className="pk-walk-shots__none" aria-hidden="true" />
              ) : (
                <img className="pk-walk-shots__shot" src={src} alt="" draggable={false} />
              )}
            </button>
          </span>
        );
      })}
      {/* Over the whole page: the thread's list holds its rows in a box a fixed layer would be drawn inside. */}
      {open === undefined
        ? null
        : createPortal(
            <Pictures
              pictures={viewed}
              at={open}
              onAt={setOpen}
              onClose={() => setOpen(undefined)}
            />,
            document.body,
          )}
    </div>
  );
}
