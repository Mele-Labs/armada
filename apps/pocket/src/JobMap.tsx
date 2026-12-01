// The Jobs below one Job, pinned under its header: one surface whose folded line is its head, and that grows
// downward into every Job in its band, the steps it is on, what it is doing, and what each queued Job waits on.

import { useState, type ReactNode } from "react";
import {
  Check,
  ChevronDown,
  ChevronRight,
  CircleCheck,
  CircleDashed,
  CircleDot,
  CirclePause,
  Clock,
  Ellipsis,
  GitBranch,
  GitMerge,
  GitPullRequest,
  MessageCircleQuestion,
  Minus,
  Plus,
  TriangleAlert,
  X,
} from "lucide-react";
import type { ChangePlaces, JobMap, JobMapEdge, JobMapNode, JobMapPull, JobMapState } from "./wire";
import { Button } from "./kit/components/primitives/Button/Button";
import { Skeleton } from "./kit/components/primitives/Skeleton/Skeleton";
import { useNow } from "./kit/components/clock";
import {
  bandsOf,
  conditionSaid,
  foldedOf,
  isThis,
  lineOf,
  rememberOpen,
  rememberedOpen,
  stateSaid,
  useJobMap,
  waitedOf,
  waitsOf,
} from "./mapBands";
import type { Machine } from "./machines";
import { call } from "./client";
import { attempt } from "./jobState";
import { Trouble } from "./ui";

const GLYPH: Record<JobMapState, typeof CircleDot> = {
  working: CircleDot,
  stuck: TriangleAlert,
  asking: MessageCircleQuestion,
  paused: CirclePause,
  held: Clock,
  queued: Clock,
  planned: CircleDashed,
  merged: CircleCheck,
  ended: CircleCheck,
};

function Glyph({ state }: { state: JobMapState }) {
  const Mark = GLYPH[state];
  return <Mark className="pk-map__glyph" size={16} strokeWidth={2} aria-hidden="true" />;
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

/** The workflow's steps as segments with their names under them: those behind it tinted, the one it is on filled. */
function Track({ node }: { node: JobMapNode }) {
  const { track } = node;
  if (track === undefined || track.steps.length === 0) return null;
  return (
    <ol className="pk-map__track" aria-label="Steps">
      {track.steps.map((name, at) => {
        const place =
          track.current === undefined
            ? "ahead"
            : at < track.current
              ? "past"
              : at === track.current
                ? "current"
                : "ahead";
        return (
          <li
            key={`${at}:${name}`}
            className="pk-map__step"
            data-at={place}
            aria-current={place === "current" ? "step" : undefined}
          >
            <span className="pk-map__segment" aria-hidden="true" />
            <span className="pk-map__step-name">{name}</span>
          </li>
        );
      })}
    </ol>
  );
}

type Open = (id: string) => void;

/** The mark on the Job whose view the card is drawn in. */
function ThisJob() {
  return <span className="pk-map__me">This Job</span>;
}

/** A grandchild: a small row inside its starter's box. */
function Inside({ node, self, open }: { node: JobMapNode; self: string | undefined; open: Open }) {
  const step = node.track?.current === undefined ? undefined : node.track.steps[node.track.current];
  return (
    <button
      type="button"
      className="pk-map__inside"
      data-node={node.id}
      data-state={node.state}
      data-self={isThis(node, self) || undefined}
      aria-label={`${node.title}, ${stateSaid(node.state)}`}
      onClick={(event) => {
        event.stopPropagation();
        if (node.session_id !== undefined) open(node.session_id);
      }}
    >
      <Glyph state={node.state} />
      <span className="pk-map__inside-title">{node.title}</span>
      {isThis(node, self) ? <ThisJob /> : null}
      {step === undefined ? null : <span className="pk-map__inside-step">{step}</span>}
    </button>
  );
}

/**
 * A Job as a box: what leads it (its glyph, or its place in the queue), its title and pull request, and below,
 * indented to the title, what the caller says of it. The whole box opens the Job; the title is the keyboard's stop.
 */
function Box({
  node,
  self,
  lead,
  open,
  children,
}: {
  node: JobMapNode;
  self: string | undefined;
  lead: ReactNode;
  open: Open;
  children?: ReactNode;
}) {
  const go = () => node.session_id !== undefined && open(node.session_id);
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: the title inside takes the key
    <div
      className="pk-map__box"
      data-node={node.id}
      data-state={node.state}
      data-self={isThis(node, self) || undefined}
      role="group"
      aria-label={`${node.title}, ${stateSaid(node.state)}`}
      onClick={go}
    >
      <div className="pk-map__title-row">
        {lead}
        <button
          type="button"
          className="pk-map__title"
          onClick={(event) => {
            event.stopPropagation();
            go();
          }}
        >
          {node.title}
        </button>
        {node.pull === undefined ? null : <Pull pull={node.pull} />}
        {isThis(node, self) ? <ThisJob /> : null}
      </div>
      {children}
    </div>
  );
}

function Said({ node, now }: { node: JobMapNode; now: number }) {
  const line = lineOf(node, now);
  if (line === undefined) return null;
  return (
    <p className="pk-map__said" data-tone={line.tone}>
      {line.text}
    </p>
  );
}

function Working({
  node,
  inside,
  self,
  now,
  open,
}: {
  node: JobMapNode;
  inside: JobMapNode[];
  self: string | undefined;
  now: number;
  open: Open;
}) {
  return (
    <Box node={node} self={self} lead={<Glyph state={node.state} />} open={open}>
      <div className="pk-map__detail">
        <Track node={node} />
        {node.ask === undefined ? (
          <Said node={node} now={now} />
        ) : (
          <div className="pk-map__ask">
            <p className="pk-map__ask-text">{node.ask.text}</p>
            <Button
              variant="primary"
              size="sm"
              onClick={(event) => {
                event.stopPropagation();
                if (node.session_id !== undefined) open(node.session_id);
              }}
            >
              Answer
            </Button>
          </div>
        )}
        {inside.length === 0 ? null : (
          <div className="pk-map__inside-list">
            {inside.map((one) => (
              <Inside key={one.id} node={one} self={self} open={open} />
            ))}
          </div>
        )}
      </div>
    </Box>
  );
}

/** What a queued Job waits on: the glyph of the Job waited on and the words, `Environments ends`. */
function Wait({ map, edge, ownTitle }: { map: JobMap; edge: JobMapEdge; ownTitle: string }) {
  const waited = waitedOf(map, edge, ownTitle);
  const Mark = waited.state === undefined ? GitBranch : GLYPH[waited.state];
  const said = `${waited.title} ${conditionSaid(edge)}`;
  return (
    <span
      className="pk-map__wait"
      data-met={edge.met}
      data-held={edge.held_on_you}
      title={`Waits on ${said}`}
    >
      <Mark size={12} strokeWidth={2} aria-hidden="true" />
      <span className="pk-map__wait-text">{said}</span>
      <span className="pk-map__sr">{`${edge.met ? ", met" : ""}${edge.held_on_you ? ", waiting on you" : ""}`}</span>
    </span>
  );
}

function Queued({
  map,
  node,
  ownTitle,
  self,
  now,
  open,
}: {
  map: JobMap;
  node: JobMapNode;
  ownTitle: string;
  self: string | undefined;
  now: number;
  open: Open;
}) {
  const waits = waitsOf(map, node);
  return (
    <Box
      node={node}
      self={self}
      lead={
        <span className="pk-map__order" aria-hidden="true">
          {node.order}
        </span>
      }
      open={open}
    >
      {node.state === "held" || waits.length > 0 ? (
        <div className="pk-map__detail">
          <Said node={node} now={now} />
          {waits.length === 0 ? null : (
            <span className="pk-map__waits">
              {waits.map((edge, at) => (
                <Wait key={`${edge.from}:${at}`} map={map} edge={edge} ownTitle={ownTitle} />
              ))}
            </span>
          )}
        </div>
      ) : null}
    </Box>
  );
}

function Band({
  name,
  head,
  after,
  children,
}: {
  name: string;
  /** What the band's head says where it is not the whole of `name`: the rest of the line is `after`. */
  head?: string;
  after?: ReactNode;
  children: ReactNode;
}) {
  // Only the band's own word is in capitals: `NEXT · in order`, as native draws it.
  const [word, note] =
    head === undefined
      ? name.split(" · ")
      : [
          head,
        ];
  return (
    <section className="pk-map__band" aria-label={name}>
      <div className="pk-map__band-head">
        <h3 className="pk-map__band-name">{note === undefined ? word : `${word} ·`}</h3>
        {note === undefined ? null : <span className="pk-map__band-note">{note}</span>}
        {after}
      </div>
      {children}
    </section>
  );
}

/** Jobs below one Job that may run at once: at least this many, and at most that many. */
const PLACES_FEWEST = 1;
const PLACES_MOST = 8;

/**
 * The Now band: `Now · [-] 2 at a time [+]` for the Job the map is of, which sets its own number, or the number plain
 * where the card is another Job's. The number rises at once and the map confirms it; a refusal puts it back and is said.
 */
function NowBand({
  machine,
  map,
  stepper,
  children,
}: {
  machine: Machine;
  map: JobMap;
  stepper: boolean;
  children: ReactNode;
}) {
  const [pending, setPending] = useState<{
    from: number;
    to: number;
  }>();
  const [says, setSays] = useState("");
  if (!stepper) return <Band name={`Now · ${map.places} at a time`}>{children}</Band>;
  // A press in flight shows until the map says anything but what it said before it.
  const at = pending !== undefined && pending.from === map.places ? pending.to : map.places;
  const press = (to: number) => {
    const body: ChangePlaces = {
      session_id: map.session_id,
      places: to,
    };
    setSays("");
    setPending({
      from: map.places,
      to,
    });
    void attempt(async () => {
      await call(machine, "/api/sessions/change_places", {
        method: "POST",
        body,
      });
    }, machine).then((refused) => {
      if (refused === null) return;
      setPending(undefined);
      setSays(refused);
    });
  };
  const button = (name: string, to: number, ended: boolean, icon: ReactNode) => (
    <button
      type="button"
      className="pk-map__step-button"
      aria-label={name}
      aria-disabled={ended}
      onClick={() => {
        if (!ended) press(to);
      }}
    >
      {icon}
    </button>
  );
  return (
    <Band
      name={`Now · ${at} at a time`}
      head="Now ·"
      after={
        <span className="pk-map__places">
          {button(
            "Fewer at once",
            at - 1,
            at <= PLACES_FEWEST,
            <Minus size={12} strokeWidth={2} aria-hidden="true" />,
          )}
          <span role="status">{`${at} at a time`}</span>
          {button(
            "More at once",
            at + 1,
            at >= PLACES_MOST,
            <Plus size={12} strokeWidth={2} aria-hidden="true" />,
          )}
        </span>
      }
    >
      <Trouble says={says} />
      {children}
    </Band>
  );
}

/** A Job as a row of the Later and Done grid: glyph, title, meta, and the pull request in its own column. */
function Row({ node, self, open }: { node: JobMapNode; self: string | undefined; open?: Open }) {
  const meta = node.state === "ended" && node.pull === undefined ? "ended, nothing to land" : "";
  const cells = (
    <>
      <Glyph state={node.state} />
      <span className="pk-map__row-title">{node.title}</span>
      <span className="pk-map__meta">
        {meta === "" ? null : <span className="pk-map__meta-text">{meta}</span>}
        {isThis(node, self) ? <ThisJob /> : null}
      </span>
      <span className="pk-map__pull-cell">
        {node.pull === undefined ? null : <Pull pull={node.pull} />}
      </span>
    </>
  );
  const common = {
    className: "pk-map__row",
    "data-node": node.id,
    "data-state": node.state,
    "data-self": isThis(node, self) || undefined,
  };
  if (open === undefined || node.session_id === undefined) return <div {...common}>{cells}</div>;
  const id = node.session_id;
  return (
    <button
      type="button"
      {...common}
      aria-label={`${node.title}, ${stateSaid(node.state)}`}
      onClick={() => open(id)}
    >
      {cells}
    </button>
  );
}

function Card({
  machine,
  map,
  ownTitle,
  self,
  stepper,
  open,
}: {
  machine: Machine;
  map?: JobMap;
  ownTitle: string;
  self?: string | undefined;
  /** The Job the map is of sets its own number: the card of the Job that started this one holds no control. */
  stepper: boolean;
  open: Open;
}) {
  const now = useNow(60_000);
  if (map === undefined)
    return (
      <div className="pk-map__card" aria-busy="true">
        <div className="pk-map__body">
          <div className="pk-map__grid">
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
  return (
    <div className="pk-map__card">
      <div className="pk-map__scroll">
        <div className="pk-map__body">
          {bands.now.length === 0 ? null : (
            <NowBand machine={machine} map={map} stepper={stepper}>
              <div className="pk-map__grid">
                {bands.now.map(({ node, inside }) => (
                  <Working
                    key={node.id}
                    node={node}
                    inside={inside}
                    self={self}
                    now={now}
                    open={open}
                  />
                ))}
              </div>
            </NowBand>
          )}
          {bands.next.length === 0 ? null : (
            <Band name="Next · in order">
              <ol className="pk-map__grid">
                {bands.next.map((node) => (
                  <li key={node.id} className="pk-map__item">
                    <Queued
                      map={map}
                      node={node}
                      ownTitle={ownTitle}
                      self={self}
                      now={now}
                      open={open}
                    />
                  </li>
                ))}
              </ol>
            </Band>
          )}
          {bands.later.length === 0 ? null : (
            <Band name="Later · planned">
              <div className="pk-map__rows">
                {bands.later.map((node) => (
                  <Row key={node.id} node={node} self={self} />
                ))}
              </div>
            </Band>
          )}
          {bands.done.length === 0 ? null : (
            <Band name="Done">
              <div className="pk-map__rows">
                {bands.done.map((node) => (
                  <Row key={node.id} node={node} self={self} open={open} />
                ))}
              </div>
            </Band>
          )}
        </div>
      </div>
    </div>
  );
}

/**
 * One card's line and the card it opens, for the map of the Job `of`. `keep` is where the person's open or closed
 * is remembered; `self` is the Job the card is drawn in, where it stands among the map's Jobs.
 */
function MapLine({
  machine,
  of,
  keep,
  self,
  name,
  lead,
  ownTitle,
  openJob,
}: {
  machine: Machine;
  of: string;
  keep: string;
  self?: string;
  name: string;
  lead: ReactNode;
  ownTitle: string;
  openJob: Open;
}) {
  const { map, loading } = useJobMap(machine, of);
  const [open, setOpen] = useState(() => rememberedOpen(machine, keep) ?? false);
  const remembered = rememberedOpen(machine, keep) !== undefined;
  if (map === undefined) {
    // A Job whose card he opened or closed before is one that had a map: its shapes stand in while it is read.
    if (!loading || !remembered) return null;
    return (
      <div className="pk-map" data-open={open}>
        <div className="pk-map__line pk-map__line--loading" aria-busy="true">
          <GitBranch className="pk-map__branch" size={16} strokeWidth={2} aria-hidden="true" />
          <Skeleton width="40%" />
        </div>
        {open ? (
          <Card
            machine={machine}
            ownTitle={ownTitle}
            self={self}
            stepper={self === undefined}
            open={openJob}
          />
        ) : null}
      </div>
    );
  }
  if (map.nodes.length === 0) return null;
  const folded = foldedOf(map, self);
  const toggle = () => {
    rememberOpen(machine, keep, !open);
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
          aria-controls={`pk-map-${keep}`}
          aria-label={name}
        >
          <GitBranch className="pk-map__branch" size={16} strokeWidth={2} aria-hidden="true" />
          {lead}
          {open ? null : folded.asking !== undefined ? (
            <span className="pk-map__asks">
              <MessageCircleQuestion size={12} strokeWidth={2.25} aria-hidden="true" />
              <span className="pk-map__asks-text">{`${folded.asking.title} asks you`}</span>
            </span>
          ) : folded.working === undefined ? null : (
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
              data-self={dot.self}
              aria-label={dot.label}
              title={dot.label}
            />
          ))}
          {folded.more ? (
            <span
              className="pk-map__fold"
              data-fold="more"
              role="listitem"
              aria-label="More in the map"
              title="More in the map"
            >
              <Ellipsis size={16} strokeWidth={2} aria-hidden="true" />
            </span>
          ) : null}
          {folded.done ? (
            <span
              className="pk-map__fold"
              data-fold="done"
              role="listitem"
              aria-label="Done Jobs"
              title="Done Jobs"
            >
              <CircleCheck size={16} strokeWidth={2} aria-hidden="true" />
            </span>
          ) : null}
        </span>
        <Chevron className="pk-map__chevron" size={16} strokeWidth={2} aria-hidden="true" />
      </div>
      {open ? (
        <div id={`pk-map-${keep}`}>
          <Card
            machine={machine}
            map={map}
            ownTitle={ownTitle}
            self={self}
            stepper={self === undefined}
            open={openJob}
          />
        </div>
      ) : null}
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
  return (
    <MapLine
      machine={machine}
      of={id}
      keep={id}
      name="Jobs it started"
      lead={<span className="pk-map__heading">Jobs it started</span>}
      ownTitle={title}
      openJob={openJob}
    />
  );
}

/**
 * The map of the Job that started this one, drawn with this Job marked. Nothing where the phone cannot read the
 * parent's map, or where no title of the parent is known: a bare id says nothing.
 */
export function JobStarterLine({
  machine,
  id,
  from,
  openJob,
}: {
  machine: Machine;
  id: string;
  from: {
    id: string;
    title: string;
  };
  openJob: Open;
}) {
  const title = from.title.trim();
  if (title === "") return null;
  return (
    <MapLine
      machine={machine}
      of={from.id}
      keep={`${id}:from`}
      self={id}
      name={`Started by ${title}`}
      lead={
        <>
          <span className="pk-map__by">Started by</span>
          <span className="pk-map__heading">{title}</span>
        </>
      }
      ownTitle={title}
      openJob={openJob}
    />
  );
}
