// A score vote's takes: one take is picked, with every named part of it kept, and a tap on a named part of any other take
// keeps it or lets it go again. A mock's frame is Pocket's own document, so the parts are found and boxed here, by `data-part`.
// Once sent, the takes stay with the pick and the kept parts, read back from the artifact's newest score cast.

import { useEffect, useRef, useState } from "react";
import { BadgeCheck, Check } from "lucide-react";
import { Button } from "./kit/components/primitives/Button/Button";
import { CardFooter } from "./kit/components/primitives/Card/Card";
import { Tooltip } from "./kit/components/primitives/Tooltip/Tooltip";
import { SketchScene } from "./kit/components/compositions/SketchScene/SketchScene";
import type { Scene } from "./kit/components/compositions/SketchScene/scene";
import type { ArtifactPart, JobArtifact } from "./wire";

import { aspectOf, opensAsk, type partActs, sceneOfPart } from "./artifacts";
import { SendBack, SentBack } from "./SendBack";
import { castOf, type Marks, marksOf, pickOf, toggled } from "./score";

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

/** A take's picture with its named parts over it, each pressed to keep or let go. `onTap` absent draws what is kept and takes no press. */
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
          const keep = marks[spot.name] === true;
          return (
            <button
              key={`${spot.name} ${String(n)}`}
              type="button"
              className="pk-score__spot"
              data-mark={keep ? "keep" : undefined}
              aria-label={`${spot.name}: ${keep ? "Kept" : "Not kept"}`}
              disabled={onTap === undefined}
              style={{
                left: spot.left,
                top: spot.top,
                width: spot.width,
                height: spot.height,
              }}
              onClick={() => onTap?.(spot.name)}
            >
              {keep ? (
                <span className="pk-score__glyph" aria-hidden="true">
                  <Check size={12} strokeWidth={3} />
                </span>
              ) : null}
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
  const [picked, setPicked] = useState<string>();
  const [kept, setKept] = useState<Marks>({});
  const open = opensAsk(part);
  const names = part.parts ?? [];
  const cast = castOf(artifact, part.id) ?? {};
  const mine = open ? picked : (picked ?? pickOf(cast, part.takes, names));
  const send = () =>
    void acts
      .answer(part, "picked", {
        marks: marksOf(picked, kept, part.takes, names),
      })
      .then((refused) => onSaid(refused ?? ""));
  return (
    <>
      {part.question === undefined ? null : <p className="pk-art__question">{part.question}</p>}
      {open ? <p className="pk-score__ask">Pick a take and keep parts</p> : null}
      <ol className="pk-art__takes pk-score">
        {part.takes.map((take) => {
          const scene = sceneOfPart(take.scene);
          const chosen = take.id === mine;
          const shown: Readonly<Record<string, boolean>> =
            open && chosen
              ? Object.fromEntries(
                  names.map((name) => [
                    name,
                    true,
                  ]),
                )
              : ((open ? kept : cast)[take.id] ?? {});
          return (
            <li key={take.id} className="pk-art__take" data-picked={chosen ? "true" : undefined}>
              <div className="pk-art__take-head">
                <span className="pk-art__take-title">{take.title}</span>
                {chosen ? (
                  <span className="pk-score__chip">
                    <Check size={12} strokeWidth={3} aria-hidden="true" />
                    {open ? "Your pick" : "The take you picked"}
                  </span>
                ) : null}
                {!open ? null : (
                  <span className="pk-score__pick">
                    <Tooltip label="This take is your answer; press parts on the others to keep them too">
                      <Button
                        size="sm"
                        variant={chosen ? "tonal" : "secondary"}
                        aria-pressed={chosen}
                        onClick={() => setPicked(take.id)}
                      >
                        Pick
                      </Button>
                    </Tooltip>
                  </span>
                )}
              </div>
              {scene === undefined ? null : (
                <ScorePicture
                  title={take.title}
                  scene={scene}
                  marks={shown}
                  onTap={
                    open && !chosen ? (name) => setKept(toggled(kept, take.id, name)) : undefined
                  }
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
        ) : (
          <SentBack part={part} />
        )
      ) : (
        <CardFooter className="pk-score__send" role="group" aria-label="Answers">
          <SendBack
            keep={`${artifact.id}:${part.id}`}
            pick={
              <Tooltip label="Send your pick to the Job">
                <Button size="sm" variant="primary" disabled={picked === undefined} onClick={send}>
                  Send
                </Button>
              </Tooltip>
            }
            onSend={(said) =>
              void acts
                .answer(part, "sent_back", {
                  words: said,
                })
                .then((refused) => onSaid(refused ?? ""))
            }
          />
        </CardFooter>
      )}
    </>
  );
}
