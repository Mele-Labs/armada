// A score vote's takes: a tap on a named part of a take's picture cycles keep, drop and no mark, and a take's head keeps or
// drops all of its parts. A mock's frame is Pocket's own document, so the parts are found and boxed here, by `data-part`.
// Once sent, the takes stay with his marks, read back from the artifact's newest score cast.

import { useEffect, useRef, useState } from "react";
import { BadgeCheck, Check, X } from "lucide-react";
import { Button } from "./kit/components/primitives/Button/Button";
import { CardFooter } from "./kit/components/primitives/Card/Card";
import { SketchScene } from "./kit/components/compositions/SketchScene/SketchScene";
import type { Scene } from "./kit/components/compositions/SketchScene/scene";
import type { ArtifactPart, JobArtifact } from "./wire";

import { aspectOf, opensAsk, type partActs, sceneOfPart } from "./artifacts";
import { allOf, castOf, cycled, type Marks, marksOf, untouched, untouchedLine } from "./score";

type ScoreHeld = Extract<
  ArtifactPart,
  {
    kind: "takes";
  }
>;

/** One element of a mock that carries a part's name, where it stands over the picture. */
type Spot = {
  name: string;
  left: number;
  top: number;
  width: number;
  height: number;
};

/** Every `data-part` element in the mocks drawn under `scene`, boxed in `layer`'s coordinates. A frame drawn smaller than itself is scaled back. */
function spotsIn(scene: HTMLElement, layer: HTMLElement): Spot[] {
  const base = layer.getBoundingClientRect();
  return [
    ...scene.querySelectorAll<HTMLIFrameElement>("iframe.armada-mock__frame"),
  ].flatMap((frame) => {
    const doc = frame.contentDocument;
    if (doc === null) return [];
    const box = frame.getBoundingClientRect();
    const scale = frame.offsetWidth === 0 ? 1 : box.width / frame.offsetWidth;
    return [
      ...doc.querySelectorAll("[data-part]"),
    ].flatMap((one) => {
      const name = one.getAttribute("data-part") ?? "";
      const at = one.getBoundingClientRect();
      return name === "" || at.width < 1 || at.height < 1
        ? []
        : [
            {
              name,
              left: box.left - base.left + at.left * scale,
              top: box.top - base.top + at.top * scale,
              width: at.width * scale,
              height: at.height * scale,
            },
          ];
    });
  });
}

const said = (keep: boolean | undefined) =>
  keep === undefined ? "No mark" : keep ? "Keep" : "Drop";

/** A take's picture with its named parts over it, each pressed to cycle its mark. `onTap` absent draws the marks and takes no press. */
function ScorePicture({
  title,
  scene,
  marks,
  onTap,
}: {
  title: string;
  scene: Scene;
  marks: Readonly<Record<string, boolean>>;
  onTap: ((part: string) => void) | undefined;
}) {
  const drawn = useRef<HTMLDivElement>(null);
  const layer = useRef<HTMLDivElement>(null);
  const [spots, setSpots] = useState<readonly Spot[]>([]);
  // The parts are boxed again whenever the drawing moves: React Flow fitting it, a frame loading or growing to its content.
  useEffect(() => {
    const under = drawn.current;
    const over = layer.current;
    if (under === null || over === null) return undefined;
    let wait: ReturnType<typeof setTimeout> | undefined;
    let last = "";
    // A timer, not a frame: a page out of view draws no frames, and its parts would never be boxed.
    const measure = () => {
      clearTimeout(wait);
      wait = setTimeout(() => {
        const next = spotsIn(under, over);
        const key = JSON.stringify(next);
        if (key === last) return;
        last = key;
        setSpots(next);
      }, 16);
    };
    const changes = new MutationObserver(measure);
    changes.observe(under, {
      subtree: true,
      childList: true,
      attributes: true,
    });
    const sizes = new ResizeObserver(measure);
    sizes.observe(under);
    under.addEventListener("load", measure, true);
    measure();
    return () => {
      clearTimeout(wait);
      changes.disconnect();
      sizes.disconnect();
      under.removeEventListener("load", measure, true);
    };
  }, []);
  return (
    <div
      className="pk-art__picture pk-score__picture"
      data-sent={onTap === undefined ? "true" : undefined}
      style={{
        aspectRatio: String(aspectOf(scene)),
      }}
    >
      <div ref={drawn} className="pk-score__drawn">
        <SketchScene scene={scene} title={title} preview />
      </div>
      <div ref={layer} className="pk-score__spots" role="group" aria-label={`Parts of ${title}`}>
        {spots.map((spot, n) => {
          const keep = marks[spot.name];
          return (
            <button
              key={`${spot.name} ${String(n)}`}
              type="button"
              className="pk-score__spot"
              data-mark={keep === undefined ? undefined : keep ? "keep" : "drop"}
              aria-label={`${spot.name}: ${said(keep)}`}
              disabled={onTap === undefined}
              style={{
                left: spot.left,
                top: spot.top,
                width: spot.width,
                height: spot.height,
              }}
              onClick={() => onTap?.(spot.name)}
            >
              {keep === undefined ? null : (
                <span className="pk-score__glyph" aria-hidden="true">
                  {keep ? <Check size={12} strokeWidth={3} /> : <X size={12} strokeWidth={3} />}
                </span>
              )}
            </button>
          );
        })}
      </div>
    </div>
  );
}

export function ScoreTakes({
  artifact,
  part,
  acts,
  onSaid,
}: {
  artifact: JobArtifact;
  part: ScoreHeld;
  acts: ReturnType<typeof partActs>;
  onSaid: (said: string) => void;
}) {
  const [marks, setMarks] = useState<Marks>({});
  const [warned, setWarned] = useState(false);
  const [dismissed, setDismissed] = useState(false);
  const open = opensAsk(part);
  const names = part.parts ?? [];
  const shown = open ? marks : (castOf(artifact, part.id) ?? {});
  const marked = marksOf(marks, part.takes, names);
  const left = untouched(marks, part.takes);
  const send = () => {
    if (left.length > 0 && !dismissed) {
      setWarned(true);
      return;
    }
    void acts
      .answer(part, "picked", {
        marks: marked,
      })
      .then((refused) => onSaid(refused ?? ""));
  };
  return (
    <>
      {part.question === undefined ? null : <p className="pk-art__question">{part.question}</p>}
      <ol className="pk-art__takes pk-score">
        {part.takes.map((take) => {
          const scene = sceneOfPart(take.scene);
          return (
            <li key={take.id} className="pk-art__take">
              <div className="pk-art__take-head">
                <span className="pk-art__take-title">{take.title}</span>
                {!open ? null : (
                  <span className="pk-score__all" role="group" aria-label={`All of ${take.title}`}>
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => setMarks(allOf(marks, take.id, names, true))}
                    >
                      <Check size={14} aria-hidden="true" />
                      Keep all
                    </Button>
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => setMarks(allOf(marks, take.id, names, false))}
                    >
                      <X size={14} aria-hidden="true" />
                      Drop all
                    </Button>
                  </span>
                )}
              </div>
              {scene === undefined ? null : (
                <ScorePicture
                  title={take.title}
                  scene={scene}
                  marks={shown[take.id] ?? {}}
                  onTap={open ? (name) => setMarks(cycled(marks, take.id, name)) : undefined}
                />
              )}
            </li>
          );
        })}
      </ol>
      {!open ? (
        part.state === "picked" ? (
          <p className="pk-art__settled" data-how="picked">
            <BadgeCheck size={16} strokeWidth={2} aria-hidden="true" />
            Marked
          </p>
        ) : null
      ) : (
        <>
          {warned && !dismissed && left.length > 0 ? (
            <p className="pk-score__untouched" role="status">
              <span>{untouchedLine(left.map((take) => take.title))}</span>
              <Button size="sm" variant="ghost" onClick={() => setDismissed(true)}>
                Dismiss
              </Button>
            </p>
          ) : null}
          <CardFooter className="pk-score__send" role="group" aria-label="Answers">
            <Button size="sm" variant="primary" disabled={marked.length === 0} onClick={send}>
              Send marks
            </Button>
          </CardFooter>
        </>
      )}
    </>
  );
}
