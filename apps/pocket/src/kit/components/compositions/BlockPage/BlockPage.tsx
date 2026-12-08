// A document a Job wrote as blocks (`crates/ipc/src/blocks.rs`), drawn on the phone as the native Bridge draws it in a
// narrow pane (`crates/bridge-native/src/job_view/blocks/`): the title and one quiet line, what changed with Show, then
// each block on its surface. Grids and stacks fall to one column at phone width. A note stands under its block.

import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  Check,
  CircleCheck,
  CircleDot,
  CircleX,
  Copy,
  Eye,
  GitMerge,
  GitPullRequest,
  Info,
  OctagonAlert,
  Quote,
  Sparkles,
  Square,
  TriangleAlert,
  type LucideIcon,
} from "lucide-react";
import type { Block, BlockDocument, Cell, Column, Take, Tone } from "../../../../wire";
import { Button } from "../../primitives/Button/Button";
import { Tooltip } from "../../primitives/Tooltip/Tooltip";
import { BlockChart, drawable } from "./BlockChart";
import { blockAnchor, Inline, plainOf } from "./inline";

/** Where a Job's or a pull request's card stands, as a word the card's colour and glyph are read from. */
export type CardStand = "running" | "waiting" | "done" | "failed" | "merged" | "closed";

/** What a card draws: Fleet's where the phone has it, else the snapshot the Job wrote. */
export type CardFacts = {
  title: string;
  stand: CardStand;
  word: string;
  line?: string;
  /** Fleet has it, so a press opens it. */
  opens?: () => void;
};

/** What the phone knows that the document does not. */
export type BlockWorld = {
  revision: number;
  project?: string;
  /** The day the revision was written, as `3 Dec`. */
  when?: string;
  /** The Job that writes it is still at work. */
  live: boolean;
  /** The pick Fleet holds on each takes block, by its id. */
  votes: Readonly<Record<string, string>>;
  jobs: Readonly<Record<string, CardFacts>>;
};

const GLYPH: Record<CardStand, LucideIcon> = {
  running: CircleDot,
  waiting: Eye,
  done: CircleCheck,
  failed: CircleX,
  merged: GitMerge,
  closed: Square,
};

/** A snapshot's state word, read as Fleet's would be. */
export function standOf(word: string | undefined): CardStand {
  switch ((word ?? "").toLowerCase()) {
    case "merged":
      return "merged";
    case "done":
    case "passed":
    case "green":
    case "approved":
      return "done";
    case "failed":
    case "failing":
    case "red":
      return "failed";
    case "waiting":
    case "needs you":
    case "asking":
    case "ready":
      return "waiting";
    case "closed":
    case "stopped":
    case "ended":
      return "closed";
    default:
      return "running";
  }
}

const raised = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);

/** The level-2 headings, by the element id a contents entry scrolls to: the document's contents. */
export function headsOf(document: BlockDocument): {
  id: string;
  level: number;
  text: string;
}[] {
  const out: {
    id: string;
    level: number;
    text: string;
  }[] = [];
  const walk = (blocks: readonly Block[]) => {
    for (const block of blocks) {
      if (block.type === "heading" && (block.level ?? 2) === 2 && block.id !== undefined)
        out.push({
          id: blockAnchor(block.id),
          level: 2,
          text: block.text,
        });
      if (block.type === "grid" || block.type === "stack") walk(block.blocks);
    }
  };
  walk(document.blocks);
  return out;
}

type Props = {
  document: BlockDocument;
  world: BlockWorld;
  /** Send pick: the take cast on the takes block. Fleet's refusal, else null. */
  onVote: (block: string, take: string) => Promise<string | null>;
  /** Ask for changes on a takes block, where his words can go back to the Job. */
  onAsk?: (block: string, question: string) => void;
  /** What stands under a block: his notes on it. */
  under?: (block: string) => ReactNode;
  /** Told the words he selected and the block they are in, or that none are. */
  onSelect?: (
    picked:
      | {
          quote: string;
          block: string;
        }
      | undefined,
  ) => void;
};

export function BlockPage({ document, world, onVote, onAsk, under, onSelect }: Props) {
  const root = useRef<HTMLDivElement>(null);
  const theme = typeof document.theme === "object" ? document.theme : undefined;

  useEffect(() => {
    if (onSelect === undefined) return;
    const read = () => {
      const selection = window.getSelection();
      const into = root.current;
      if (
        into === null ||
        selection === null ||
        selection.isCollapsed ||
        !into.contains(selection.anchorNode)
      )
        return onSelect(undefined);
      const start =
        selection.anchorNode instanceof Element
          ? selection.anchorNode
          : selection.anchorNode?.parentElement;
      const block = start?.closest<HTMLElement>("[data-block]")?.dataset.block;
      const quote = selection.toString().replace(/\s+/g, " ").trim();
      onSelect(
        block === undefined || quote === ""
          ? undefined
          : {
              quote,
              block,
            },
      );
    };
    window.document.addEventListener("selectionchange", read);
    return () => window.document.removeEventListener("selectionchange", read);
  }, [
    onSelect,
  ]);

  const [first, ...others] = document.blocks;
  const lead = first?.type === "prose" && first.size === "lead" ? first : undefined;
  const rest = lead === undefined ? document.blocks : others;
  const draw = (block: Block, at: number) => (
    <BlockOf
      key={block.id ?? String(at)}
      block={block}
      world={world}
      onVote={onVote}
      onAsk={onAsk}
      under={under}
    />
  );
  return (
    <div
      ref={root}
      className="pk-blk"
      role="article"
      aria-label={document.title}
      data-density={theme?.density}
      data-radius={theme?.radius}
      data-dividers={theme?.dividers}
      data-display={theme?.display}
      data-body={theme?.body}
    >
      <Header document={document} world={world} />
      {lead === undefined ? null : draw(lead, -1)}
      <Changes lines={document.changes ?? []} revision={world.revision} />
      {rest.map(draw)}
    </div>
  );
}

const RICH: readonly Block["type"][] = [
  "chart",
  "table",
  "takes",
  "grid",
  "stack",
  "job",
  "pr",
];

/** A card's miniature: the first words, then the first block that shows what the page is. Nothing in it presses. */
export function BlockMiniature({
  document,
  world,
}: {
  document: BlockDocument;
  world: BlockWorld;
}) {
  const lead = document.blocks.find((one) => one.type === "prose");
  const rich = document.blocks.find((one) => RICH.includes(one.type));
  return (
    <div className="pk-blk" data-miniature="true" inert>
      {[
        lead,
        rich,
      ].map((block, at) =>
        block === undefined ? null : (
          <BlockOf
            key={String(at)}
            block={block}
            world={world}
            onVote={() => Promise.resolve(null)}
            onAsk={undefined}
            under={undefined}
          />
        ),
      )}
    </div>
  );
}

function Header({ document, world }: { document: BlockDocument; world: BlockWorld }) {
  const quiet = [
    ...(document.kind.trim() === ""
      ? []
      : [
          raised(document.kind.trim()),
        ]),
    ...(world.project === undefined
      ? []
      : [
          world.project,
        ]),
    `Revision ${String(world.revision)}`,
    ...(world.when === undefined
      ? []
      : [
          world.when,
        ]),
  ].join(" · ");
  return (
    <header className="pk-blk__header">
      <h1 className="pk-blk__title">{document.title}</h1>
      <p className="pk-blk__quiet">
        {quiet}
        {world.live ? (
          <Tooltip label="The Job is still writing it">
            <span className="pk-blk__live">
              {" · "}
              <span className="pk-blk__live-dot" aria-hidden="true" />
              Live
            </span>
          </Tooltip>
        ) : null}
      </p>
    </header>
  );
}

/** What this revision changed: one line, its lines unfolded under it on Show. Nothing on a first revision. */
function Changes({ lines, revision }: { lines: readonly string[]; revision: number }) {
  const [open, setOpen] = useState(false);
  if (lines.length === 0 || revision < 2) return null;
  return (
    <section className="pk-blk__changes" aria-label="What changed">
      <div className="pk-blk__changes-line">
        <span className="pk-blk__changes-dot" aria-hidden="true" />
        <span className="pk-blk__changes-said">Changed since revision {revision - 1}</span>
        <Button
          variant="ghost"
          size="sm"
          aria-expanded={open}
          title={open ? "Fold what changed away" : "What this revision changed"}
          onClick={() => setOpen((was) => !was)}
        >
          {open ? "Hide" : "Show"}
        </Button>
      </div>
      {open ? (
        <ul className="pk-blk__changes-list">
          {lines.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      ) : null}
    </section>
  );
}

type Drawn = {
  block: Block;
  world: BlockWorld;
  onVote: Props["onVote"];
  onAsk: Props["onAsk"];
  under: Props["under"];
};

/** One block on its surface, its notes under it. */
function BlockOf({ block, world, onVote, onAsk, under }: Drawn) {
  const id = block.id ?? "";
  const body = bodyOf({
    block,
    world,
    onVote,
    onAsk,
    under,
  });
  const surfaced =
    block.surface === undefined || block.surface === "flat" || block.type === "callout" ? (
      body
    ) : (
      <div className="pk-blk__surface" data-surface={block.surface} data-tone={block.tone}>
        {body}
      </div>
    );
  return (
    <div
      className="pk-blk__block"
      id={id === "" ? undefined : blockAnchor(id)}
      data-block={id === "" ? undefined : id}
      data-type={block.type}
      data-span={block.span}
    >
      {surfaced}
      {id === "" || under === undefined ? null : under(id)}
    </div>
  );
}

function bodyOf({ block, world, onVote, onAsk, under }: Drawn): ReactNode {
  const id = block.id ?? "";
  switch (block.type) {
    case "prose":
      return (
        <p className="pk-blk__prose" data-size={block.size ?? "body"}>
          <Inline text={block.text} />
        </p>
      );
    case "heading": {
      const level = Math.min(Math.max(block.level ?? 2, 1), 4);
      const Tag = `h${String(level + 1)}` as "h2" | "h3" | "h4" | "h5";
      return (
        <Tag className="pk-blk__heading" data-level={level}>
          {block.text}
        </Tag>
      );
    }
    case "callout":
      return <Callout title={block.title} text={block.text} tone={block.tone} />;
    case "quote":
      return (
        <figure className="pk-blk__quote">
          <Quote className="pk-blk__quote-mark" size={16} aria-hidden="true" />
          <blockquote>
            <p>
              <Inline text={block.text} />
            </p>
            {block.cite === undefined ? null : (
              <figcaption className="pk-blk__cite">{block.cite}</figcaption>
            )}
          </blockquote>
        </figure>
      );
    case "code":
      return <Code text={block.text} lang={block.lang} />;
    case "table":
      return <Table columns={block.columns} rows={block.rows} />;
    case "chart": {
      const chart = block.graph === undefined ? drawable(block.spec) : undefined;
      if (chart === undefined) return <Elsewhere what="This chart" />;
      return (
        <figure className="pk-blk__chart">
          {chart.title === "" ? null : (
            <figcaption className="pk-blk__chart-title">{chart.title}</figcaption>
          )}
          <BlockChart chart={chart} />
          <figcaption className="pk-blk__chart-axes">
            <span>{chart.y.title}</span>
            <span>{chart.x.title}</span>
          </figcaption>
        </figure>
      );
    }
    case "takes":
      return (
        <Takes
          id={id}
          question={block.question}
          takes={block.takes}
          cast={world.votes[id]}
          onVote={onVote}
          onAsk={onAsk}
        />
      );
    case "job": {
      const facts =
        world.jobs[block.ref.job] ??
        (block.snapshot === undefined
          ? undefined
          : {
              title: block.snapshot.title,
              stand: standOf(block.snapshot.state),
              word: raised(block.snapshot.state ?? ""),
              ...(block.snapshot.line === undefined
                ? {}
                : {
                    line: block.snapshot.line,
                  }),
            });
      return <CardOf kind="Job" facts={facts} />;
    }
    case "pr": {
      const facts =
        block.snapshot === undefined
          ? undefined
          : {
              title: block.snapshot.title,
              stand: standOf(block.snapshot.state),
              word: raised(block.snapshot.state ?? ""),
              ...(block.snapshot.line === undefined
                ? {}
                : {
                    line: block.snapshot.line,
                  }),
            };
      return <CardOf kind="Pull request" number={block.ref.pr} facts={facts} />;
    }
    case "grid":
      return (
        <div className="pk-blk__grid" data-cols={block.cols ?? 12} data-gap={block.gap}>
          {block.blocks.map((one, at) => (
            <BlockOf
              key={one.id ?? String(at)}
              block={one}
              world={world}
              onVote={onVote}
              onAsk={onAsk}
              under={under}
            />
          ))}
        </div>
      );
    case "stack":
      return (
        <div
          className="pk-blk__stack"
          data-direction={block.direction ?? "column"}
          data-gap={block.gap}
          data-align={block.align}
        >
          {block.blocks.map((one, at) => (
            <BlockOf
              key={one.id ?? String(at)}
              block={one}
              world={world}
              onVote={onVote}
              onAsk={onAsk}
              under={under}
            />
          ))}
        </div>
      );
    default:
      return <Elsewhere what="This block" />;
  }
}

/** A block the phone does not draw: said in a line, never left blank. */
function Elsewhere({ what }: { what: string }) {
  return <p className="pk-blk__elsewhere">{what} opens on the Mac.</p>;
}

const CALLOUT_GLYPH: Record<Tone, LucideIcon> = {
  neutral: Info,
  accent: Info,
  info: Info,
  success: CircleCheck,
  caution: TriangleAlert,
  danger: OctagonAlert,
};

function Callout({ title, text, tone }: { title?: string; text: string; tone?: Tone }) {
  const hue = tone ?? "info";
  const Glyph = CALLOUT_GLYPH[hue];
  return (
    <aside className="pk-blk__callout" data-tone={hue} aria-label={title ?? plainOf(text)}>
      <Glyph className="pk-blk__callout-mark" size={16} aria-hidden="true" />
      <div className="pk-blk__callout-words">
        {title === undefined ? null : <p className="pk-blk__callout-title">{title}</p>}
        <p>
          <Inline text={text} />
        </p>
      </div>
    </aside>
  );
}

const COPIED_FOR = 2000;

function Code({ text, lang }: { text: string; lang?: string }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const done = setTimeout(() => setCopied(false), COPIED_FOR);
    return () => clearTimeout(done);
  }, [
    copied,
  ]);
  return (
    <figure className="pk-blk__codeblock" aria-label={`Code: ${text.slice(0, 60)}`}>
      <figcaption className="pk-blk__code-top">
        <span className="pk-blk__code-lang">{lang}</span>
        <Tooltip label={copied ? "Copied to the clipboard" : "Copy the code"}>
          <Button
            variant="ghost"
            size="sm"
            onClick={() =>
              void navigator.clipboard?.writeText(text).then(
                () => setCopied(true),
                () => undefined,
              )
            }
          >
            {copied ? (
              <Check size={14} aria-hidden="true" />
            ) : (
              <Copy size={14} aria-hidden="true" />
            )}
            {copied ? "Copied" : "Copy"}
          </Button>
        </Tooltip>
      </figcaption>
      <pre className="pk-blk__code">
        <code>{text}</code>
      </pre>
    </figure>
  );
}

const labelOf = (column: Column) => (typeof column === "string" ? column : column.label);
const kindOf = (column: Column | undefined) =>
  column === undefined || typeof column === "string" ? "text" : (column.kind ?? "text");
const textOf = (cell: Cell | undefined) =>
  cell === undefined ? "" : typeof cell === "string" ? cell : cell.text;
const toneOf = (cell: Cell | undefined) =>
  cell === undefined || typeof cell === "string" ? undefined : cell.tone;

function Table({
  columns,
  rows,
}: {
  columns: readonly Column[];
  rows: readonly (readonly Cell[])[];
}) {
  return (
    <div className="pk-blk__table-box" tabIndex={0} role="region" aria-label="Table">
      <table className="pk-blk__table">
        <thead>
          <tr>
            {columns.map((column, at) => (
              <th
                key={String(at)}
                scope="col"
                data-kind={kindOf(column)}
                data-secondary={typeof column === "object" && column.secondary ? "true" : undefined}
              >
                {labelOf(column)}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((cells, row) => (
            <tr key={String(row)}>
              {columns.map((column, at) => {
                const cell = cells[at];
                const kind = kindOf(column);
                return (
                  <td
                    key={String(at)}
                    data-kind={kind}
                    data-tone={toneOf(cell)}
                    data-secondary={
                      typeof column === "object" && column.secondary ? "true" : undefined
                    }
                  >
                    {kind === "status" ? (
                      <span className="pk-blk__status">
                        <span className="pk-blk__status-dot" aria-hidden="true" />
                        {textOf(cell)}
                      </span>
                    ) : kind === "text" ? (
                      <Inline text={textOf(cell)} />
                    ) : (
                      textOf(cell)
                    )}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** Takes put to him: a tile each, the Job's pick first and chosen until he chooses another. Send pick casts it. */
function Takes({
  id,
  question,
  takes,
  cast,
  onVote,
  onAsk,
}: {
  id: string;
  question: string;
  takes: readonly Take[];
  cast: string | undefined;
  onVote: Props["onVote"];
  onAsk: Props["onAsk"];
}) {
  const [picked, setPicked] = useState<string | undefined>(undefined);
  const [sent, setSent] = useState<string | undefined>(undefined);
  const [sending, setSending] = useState(false);
  const [said, setSaid] = useState<string | null>(null);
  const standing = sent ?? cast;
  const chosen = picked ?? standing ?? takes[0]?.id;
  const fresh = chosen !== undefined && chosen !== standing && !sending;
  const named = takes.find((one) => one.id === standing)?.title;
  const send = () => {
    if (chosen === undefined) return;
    setSending(true);
    setSaid(null);
    void onVote(id, chosen).then((refused) => {
      setSending(false);
      if (refused === null) setSent(chosen);
      else setSaid(refused);
    });
  };
  return (
    <fieldset className="pk-blk__takes">
      <legend className="pk-blk__takes-question">{question}</legend>
      <div className="pk-blk__take-list">
        {takes.map((take, at) => {
          const on = take.id === chosen;
          return (
            <label key={take.id} className="pk-blk__take" data-on={on ? "true" : undefined}>
              <span className="pk-blk__take-head">
                <span className="pk-blk__take-title">{take.title}</span>
                <input
                  type="radio"
                  className="armada-radio__input"
                  name={`takes-${id}`}
                  value={take.id}
                  checked={on}
                  onChange={() => {
                    setPicked(take.id);
                    setSaid(null);
                  }}
                  aria-label={at === 0 ? `${take.title}, the Job's pick` : take.title}
                />
                <span className="armada-radio__ring" aria-hidden="true">
                  <span className="armada-radio__dot" />
                </span>
              </span>
              {take.text === undefined ? null : (
                <span className="pk-blk__take-text">
                  <Inline text={take.text} />
                </span>
              )}
              {at === 0 ? (
                <Tooltip label="The take the Job would choose">
                  <span className="pk-blk__take-theirs">
                    <Sparkles size={12} aria-hidden="true" />
                    Job's pick
                  </span>
                </Tooltip>
              ) : null}
            </label>
          );
        })}
      </div>
      <div className="pk-blk__takes-acts">
        <Button
          variant="primary"
          disabled={!fresh}
          pending={sending}
          title="Send this take to the Job as your pick"
          onClick={send}
        >
          Send pick
        </Button>
        {onAsk === undefined ? null : (
          <Button
            variant="ghost"
            title="Ask the Job to change the takes"
            onClick={() => onAsk(id, question)}
          >
            Ask for changes
          </Button>
        )}
        {named === undefined ? null : (
          <span className="pk-blk__picked" role="status">
            <CircleCheck size={14} aria-hidden="true" />
            You picked {named}
          </span>
        )}
      </div>
      {said === null ? null : (
        <p className="pk-bc__says" role="status">
          {said}
        </p>
      )}
    </fieldset>
  );
}

function CardOf({
  kind,
  number,
  facts,
}: {
  kind: "Job" | "Pull request";
  number?: number;
  facts: CardFacts | undefined;
}) {
  if (facts === undefined) return <p className="pk-blk__elsewhere">{kind} not found.</p>;
  const Glyph =
    number === undefined || facts.stand !== "running" ? GLYPH[facts.stand] : GitPullRequest;
  const inner = (
    <>
      <span className="pk-blk__card-head">
        <span className="pk-blk__card-tile" aria-hidden="true">
          <Glyph size={14} />
        </span>
        <span className="pk-blk__card-names">
          <span className="pk-blk__card-title">{facts.title}</span>
          {number === undefined ? null : <span className="pk-blk__card-number">#{number}</span>}
        </span>
        {facts.word === "" ? null : (
          <Tooltip label={`${kind}: ${facts.word}`}>
            <span className="pk-blk__card-chip">{facts.word}</span>
          </Tooltip>
        )}
      </span>
      {facts.line === undefined ? null : <span className="pk-blk__card-line">{facts.line}</span>}
    </>
  );
  return facts.opens === undefined ? (
    <div className="pk-blk__card" data-stand={facts.stand} role="group" aria-label={facts.title}>
      {inner}
    </div>
  ) : (
    <button
      type="button"
      className="pk-blk__card"
      data-stand={facts.stand}
      data-opens="true"
      aria-label={`Open ${facts.title}`}
      onClick={facts.opens}
    >
      {inner}
    </button>
  );
}
