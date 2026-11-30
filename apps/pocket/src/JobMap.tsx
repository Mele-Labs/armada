// The Jobs below one Job, pinned under its header: a folded line that names who asks and what runs, and the
// card it opens, with every Job in its band, the steps it is on, what it is doing, and the waits between them.

import { useEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import {
  Check,
  ChevronDown,
  ChevronRight,
  CircleCheck,
  CircleDashed,
  CircleDot,
  CirclePause,
  CirclePlay,
  CircleQuestionMark,
  CircleSlash,
  GitBranch,
  GitMerge,
  GitPullRequest,
  Hourglass,
  TriangleAlert,
  X,
} from "lucide-react";
import type { JobMap, JobMapNode, JobMapPull, JobMapState } from "./wire";
import { Button } from "./kit/components/primitives/Button/Button";
import { Skeleton } from "./kit/components/primitives/Skeleton/Skeleton";
import { useNow } from "./kit/components/clock";
import {
  bandsOf,
  conditionSaid,
  elapsedSaid,
  foldedOf,
  rememberOpen,
  rememberedOpen,
  stateSaid,
  stepOf,
  useJobMap,
  waitsOf,
} from "./mapBands";
import type { Machine } from "./machines";

const GLYPH: Record<JobMapState, typeof CircleDot> = {
  working: CirclePlay,
  stuck: TriangleAlert,
  asking: CircleQuestionMark,
  paused: CirclePause,
  held: Hourglass,
  queued: Hourglass,
  planned: CircleDashed,
  merged: CircleCheck,
  ended: CircleSlash,
};

function Glyph({ state }: { state: JobMapState }) {
  const Mark = GLYPH[state];
  return <Mark className="pk-map__glyph" size={14} strokeWidth={2} aria-hidden="true" />;
}

/** A pull request: its glyph, its number, and the Checks' mark or the merge. */
function Pull({ pull }: { pull: JobMapPull }) {
  const said = `Pull request ${pull.number}, ${pull.state}`;
  return (
    <span className="pk-map__pull" data-pull={pull.state} role="img" aria-label={said} title={said}>
      {pull.state === "merged" ? (
        <GitMerge size={12} strokeWidth={2} aria-hidden="true" />
      ) : (
        <GitPullRequest size={12} strokeWidth={2} aria-hidden="true" />
      )}
      <span className="pk-map__pull-number">{pull.number}</span>
      {pull.state === "passed" ? <Check size={12} strokeWidth={2.5} aria-hidden="true" /> : null}
      {pull.state === "failed" ? <X size={12} strokeWidth={2.5} aria-hidden="true" /> : null}
    </span>
  );
}

/** The workflow's steps as segments: those behind it tinted, the one it is on filled. */
function Track({ node }: { node: JobMapNode }) {
  const { track } = node;
  if (track === undefined || track.steps.length === 0) return null;
  const step = stepOf(node);
  return (
    <div className="pk-map__track">
      <span
        className="pk-map__segments"
        role="img"
        aria-label={step === undefined ? "Steps" : `Step ${step}`}
      >
        {track.steps.map((name, at) => (
          <span
            key={`${at}:${name}`}
            className="pk-map__segment"
            title={name}
            data-at={
              track.current === undefined
                ? "ahead"
                : at < track.current
                  ? "past"
                  : at === track.current
                    ? "current"
                    : "ahead"
            }
          />
        ))}
      </span>
      {step === undefined ? null : <span className="pk-map__step">{step}</span>}
    </div>
  );
}

function Doing({ node, now }: { node: JobMapNode; now: number }) {
  const { activity } = node;
  if (activity === undefined) return null;
  const since = activity.since === undefined ? "" : elapsedSaid(activity.since, now);
  return (
    <p className="pk-map__doing">
      <span className="pk-map__live" aria-hidden="true" />
      <span className="pk-map__doing-text">{activity.text}</span>
      {since === "" ? null : <span className="pk-map__since">{`· ${since}`}</span>}
    </p>
  );
}

type Open = (id: string) => void;

/** A grandchild: a small row inside its starter's box. */
function Inside({ node, open }: { node: JobMapNode; open: Open }) {
  const step = stepOf(node);
  return (
    <button
      type="button"
      className="pk-map__inside"
      data-node={node.id}
      data-state={node.state}
      aria-label={`${node.title}, ${stateSaid(node.state)}`}
      onClick={() => node.session_id !== undefined && open(node.session_id)}
    >
      <Glyph state={node.state} />
      <span className="pk-map__inside-title">{node.title}</span>
      {step === undefined ? null : <span className="pk-map__step">{step}</span>}
    </button>
  );
}

function Box({
  node,
  inside,
  now,
  open,
}: {
  node: JobMapNode;
  inside: JobMapNode[];
  now: number;
  open: Open;
}) {
  const go = () => node.session_id !== undefined && open(node.session_id);
  return (
    <div
      className="pk-map__box"
      data-node={node.id}
      data-state={node.state}
      role="group"
      aria-label={`${node.title}, ${stateSaid(node.state)}`}
    >
      <div className="pk-map__title-row">
        <Glyph state={node.state} />
        <button type="button" className="pk-map__title" onClick={go}>
          {node.title}
        </button>
        {node.pull === undefined ? null : <Pull pull={node.pull} />}
      </div>
      <Track node={node} />
      {node.ask === undefined ? (
        <Doing node={node} now={now} />
      ) : (
        <div className="pk-map__ask">
          <p className="pk-map__ask-text">{node.ask.text}</p>
          <Button variant="primary" size="sm" onClick={go}>
            Answer
          </Button>
        </div>
      )}
      {inside.length === 0 ? null : (
        <div className="pk-map__inside-list">
          {inside.map((one) => (
            <Inside key={one.id} node={one} open={open} />
          ))}
        </div>
      )}
    </div>
  );
}

function Band({ name, children }: { name: string; children: ReactNode }) {
  return (
    <section className="pk-map__band" aria-label={name}>
      <h3 className="pk-map__band-name">{name}</h3>
      {children}
    </section>
  );
}

type Arrow = {
  id: string;
  d: string;
  x: number;
  y: number;
  label: string;
  held: boolean;
  met: boolean;
};

/** Each wait as a curve from the box waited on to the box that waits, measured where the card laid them out. */
function arrowsOf(map: JobMap, body: HTMLElement): Arrow[] {
  const origin = body.getBoundingClientRect();
  const boxes = new Map<string, DOMRect>();
  body.querySelectorAll<HTMLElement>("[data-node]").forEach((one) => {
    boxes.set(one.dataset["node"] ?? "", one.getBoundingClientRect());
  });
  const standing = new Map(
    map.nodes.map((node) => [
      node.session_id,
      node,
    ]),
  );
  const arrows: Arrow[] = [];
  map.edges.forEach((edge, at) => {
    const waited = standing.get(edge.from);
    // The Job the map is of is above the card; a Job that is done is a title in the strip, with nothing to draw from.
    if (waited === undefined || waited.band === "done") return;
    const from = boxes.get(waited.id);
    const to = boxes.get(edge.to);
    if (from === undefined || to === undefined) return;
    const x = (box: DOMRect) => box.left + box.width / 2 - origin.left;
    const y = (value: number) => value - origin.top;
    let sx: number;
    let sy: number;
    let ex: number;
    let ey: number;
    let d: string;
    if (to.top >= from.bottom - 2) {
      [sx, sy, ex, ey] = [
        x(from),
        y(from.bottom),
        x(to),
        y(to.top),
      ] as [
        number,
        number,
        number,
        number,
      ];
      const mid = (sy + ey) / 2;
      d = `M ${sx} ${sy} C ${sx} ${mid}, ${ex} ${mid}, ${ex} ${ey}`;
    } else if (to.bottom <= from.top + 2) {
      [sx, sy, ex, ey] = [
        x(from),
        y(from.top),
        x(to),
        y(to.bottom),
      ] as [
        number,
        number,
        number,
        number,
      ];
      const mid = (sy + ey) / 2;
      d = `M ${sx} ${sy} C ${sx} ${mid}, ${ex} ${mid}, ${ex} ${ey}`;
    } else {
      const right = to.left >= from.right;
      sx = (right ? from.right : from.left) - origin.left;
      ex = (right ? to.left : to.right) - origin.left;
      sy = y(from.top + from.height / 2);
      ey = y(to.top + to.height / 2);
      const mid = (sx + ex) / 2;
      d = `M ${sx} ${sy} C ${mid} ${sy}, ${mid} ${ey}, ${ex} ${ey}`;
    }
    arrows.push({
      id: `${edge.from}>${edge.to}:${at}`,
      d,
      x: (sx + ex) / 2,
      y: (sy + ey) / 2,
      label: conditionSaid(edge),
      held: edge.held_on_you,
      met: edge.met,
    });
  });
  return arrows;
}

function Arrows({ map, body }: { map: JobMap; body: RefObject<HTMLDivElement | null> }) {
  const [arrows, setArrows] = useState<Arrow[]>([]);
  useEffect(() => {
    const node = body.current;
    if (node === null) return;
    const measure = () => setArrows(arrowsOf(map, node));
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const watching = new ResizeObserver(measure);
    watching.observe(node);
    return () => watching.disconnect();
  }, [
    map,
    body,
  ]);
  if (arrows.length === 0) return null;
  return (
    <>
      <svg className="pk-map__arrows" aria-hidden="true" focusable="false">
        <defs>
          <marker
            id="pk-map-head"
            viewBox="0 0 8 8"
            refX="7"
            refY="4"
            markerWidth="7"
            markerHeight="7"
            orient="auto"
          >
            <path d="M 0 0 L 8 4 L 0 8 z" className="pk-map__head" />
          </marker>
          <marker
            id="pk-map-head-held"
            viewBox="0 0 8 8"
            refX="7"
            refY="4"
            markerWidth="7"
            markerHeight="7"
            orient="auto"
          >
            <path d="M 0 0 L 8 4 L 0 8 z" className="pk-map__head pk-map__head--held" />
          </marker>
        </defs>
        {arrows.map((one) => (
          <path
            key={one.id}
            d={one.d}
            className="pk-map__edge"
            data-held={one.held}
            data-met={one.met}
            markerEnd={one.held ? "url(#pk-map-head-held)" : "url(#pk-map-head)"}
          />
        ))}
      </svg>
      {arrows.map((one) => (
        <span
          key={one.id}
          className="pk-map__edge-label"
          data-held={one.held}
          style={{
            left: one.x,
            top: one.y,
          }}
        >
          {one.label}
        </span>
      ))}
    </>
  );
}

function Card({
  map,
  ownTitle,
  open,
  loading,
}: {
  map?: JobMap;
  ownTitle: string;
  open: Open;
  loading: boolean;
}) {
  const body = useRef<HTMLDivElement>(null);
  const now = useNow(60_000);
  const header = (
    <header className="pk-map__head-band">
      <GitBranch size={14} strokeWidth={2} aria-hidden="true" />
      <h2 className="pk-map__heading">Jobs below this one</h2>
    </header>
  );
  if (map === undefined)
    return (
      <div className="pk-map__card" aria-busy={loading}>
        {header}
        <div className="pk-map__body">
          <div className="pk-map__bays">
            <Skeleton
              style={{
                height: "var(--space-12)",
              }}
            />
            <Skeleton
              style={{
                height: "var(--space-12)",
              }}
            />
          </div>
          <Skeleton width="70%" />
          <Skeleton width="45%" />
        </div>
      </div>
    );
  const bands = bandsOf(map);
  // An empty place is drawn only where a queued Job will take it.
  const bays = Math.min(Math.max(0, map.places - bands.now.length), bands.next.length);
  return (
    <div className="pk-map__card">
      {header}
      <div className="pk-map__scroll">
        <div className="pk-map__body" ref={body}>
          {bands.now.length === 0 ? null : (
            <Band name={`Now · ${map.places} at a time`}>
              <div className="pk-map__bays">
                {bands.now.map(({ node, inside }) => (
                  <div key={node.id} className="pk-map__bay">
                    <Box node={node} inside={inside} now={now} open={open} />
                  </div>
                ))}
                {Array.from(
                  {
                    length: bays,
                  },
                  (_, at) => (
                    <div key={`free:${at}`} className="pk-map__bay pk-map__bay--free" />
                  ),
                )}
              </div>
            </Band>
          )}
          {bands.next.length === 0 ? null : (
            <Band name="Next · in order">
              <ol className="pk-map__queue">
                {bands.next.map((node) => (
                  <li
                    key={node.id}
                    className="pk-map__queued"
                    data-node={node.id}
                    data-state={node.state}
                  >
                    <span className="pk-map__order" aria-hidden="true">
                      {node.order}
                    </span>
                    <button
                      type="button"
                      className="pk-map__title"
                      onClick={() => node.session_id !== undefined && open(node.session_id)}
                    >
                      {node.title}
                    </button>
                    <span className="pk-map__waits">
                      {waitsOf(map, node).map((edge, at) => {
                        const waited =
                          map.nodes.find((one) => one.session_id === edge.from)?.title ?? ownTitle;
                        const Mark = edge.met ? CircleCheck : CircleDot;
                        return (
                          <span
                            key={`${edge.from}:${at}`}
                            className="pk-map__wait"
                            data-met={edge.met}
                            data-held={edge.held_on_you}
                            title={`Waits on ${waited}: ${conditionSaid(edge)}`}
                          >
                            <Mark size={12} strokeWidth={2} aria-hidden="true" />
                            <span className="pk-map__wait-title">{waited}</span>
                            <span className="pk-map__sr">{`, ${conditionSaid(edge)}${
                              edge.met ? ", met" : ""
                            }`}</span>
                          </span>
                        );
                      })}
                    </span>
                  </li>
                ))}
              </ol>
            </Band>
          )}
          {bands.later.length === 0 ? null : (
            <Band name="Later · planned">
              <div className="pk-map__planned">
                {bands.later.map((node) => (
                  <div
                    key={node.id}
                    className="pk-map__plan"
                    data-node={node.id}
                    data-state="planned"
                  >
                    {node.title}
                  </div>
                ))}
              </div>
            </Band>
          )}
          {bands.done.length === 0 ? null : (
            <section className="pk-map__done" aria-label="Done">
              {bands.done.map((node) => (
                <button
                  key={node.id}
                  type="button"
                  className="pk-map__finished"
                  data-node={node.id}
                  data-state={node.state}
                  aria-label={`${node.title}, ${stateSaid(node.state)}`}
                  onClick={() => node.session_id !== undefined && open(node.session_id)}
                >
                  <CircleCheck
                    className="pk-map__glyph"
                    size={14}
                    strokeWidth={2}
                    aria-hidden="true"
                  />
                  <span className="pk-map__finished-title">{node.title}</span>
                  {node.pull === undefined ? null : <Pull pull={node.pull} />}
                </button>
              ))}
            </section>
          )}
          <Arrows map={map} body={body} />
        </div>
      </div>
    </div>
  );
}

/** Nothing for a Job that started none. The line is drawn above the thread and stays while it scrolls. */
export function JobMapLine({
  machine,
  id,
  title,
  openJob,
}: {
  machine: Machine;
  id: string;
  title: string;
  openJob: Open;
}) {
  const { map, loading } = useJobMap(machine, id);
  const [open, setOpen] = useState(() => rememberedOpen(machine, id) ?? false);
  const remembered = rememberedOpen(machine, id) !== undefined;
  if (map === undefined) {
    // A Job whose card he opened or closed before is one that had a map: its shapes stand in while it is read.
    if (!loading || !remembered) return null;
    return (
      <div className="pk-map" data-open={open}>
        <div className="pk-map__line pk-map__line--loading" aria-busy="true">
          <GitBranch className="pk-map__branch" size={14} strokeWidth={2} aria-hidden="true" />
          <Skeleton width="40%" />
        </div>
        {open ? <Card ownTitle={title} open={openJob} loading /> : null}
      </div>
    );
  }
  if (map.nodes.length === 0) return null;
  const folded = foldedOf(map);
  const toggle = () => {
    rememberOpen(machine, id, !open);
    setOpen(!open);
  };
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <div className="pk-map" data-open={open}>
      {/* The whole row takes a press; the button in it is the keyboard's stop and the name a screen reader reads. */}
      {/* biome-ignore lint/a11y/useKeyWithClickEvents: the button inside takes the key */}
      <div className="pk-map__line" onClick={toggle}>
        <button
          type="button"
          className="pk-map__toggle"
          aria-expanded={open}
          aria-controls={`pk-map-${id}`}
          aria-label="Jobs below this one"
        >
          <GitBranch className="pk-map__branch" size={14} strokeWidth={2} aria-hidden="true" />
          {folded.asking === undefined ? null : (
            <span className="pk-map__asks">
              <CircleQuestionMark size={12} strokeWidth={2.25} aria-hidden="true" />
              <span className="pk-map__asks-text">{`${folded.asking.title} asks you`}</span>
            </span>
          )}
          {folded.working === undefined ? null : (
            <span className="pk-map__working">{folded.working}</span>
          )}
        </button>
        <span className="pk-map__dots" role="list">
          {folded.dots.map((dot) => (
            <span
              key={dot.id}
              className="pk-map__dot"
              role="listitem"
              data-kind={dot.kind}
              aria-label={dot.label}
              title={dot.label}
            />
          ))}
        </span>
        <Chevron className="pk-map__chevron" size={14} strokeWidth={2} aria-hidden="true" />
      </div>
      {open ? (
        <div id={`pk-map-${id}`}>
          <Card map={map} ownTitle={title} open={openJob} loading={false} />
        </div>
      ) : null}
    </div>
  );
}
