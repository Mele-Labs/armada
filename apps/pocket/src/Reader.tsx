// An artifact opened, after native Bridge's narrow reader, "Fold" (`crates/bridge-native/src/job_view/reader_draw.rs`): the header
// band filled with where it stands, one row of its kind, title, state, revision, contents and close, then what it is for on one
// line a tap unfolds, the answers in the band, and the words under it, each note under its paragraph. Its links are in the
// contents. Tables and figures take the full width.

import { useState, type ReactNode } from "react";
import { CircleDot, ExternalLink, GitPullRequest, List } from "lucide-react";
import {
  Answers,
  AskBox,
  DismissAct,
  KindTile,
  RevisionChip,
  StateChip,
  YoursPill,
  useAsk,
  type BandActs,
  type BandFacts,
} from "./kit/components/compositions/BandCard/BandCard";
import {
  DropdownMenu,
  type DropdownMenuEntry,
} from "./kit/components/primitives/DropdownMenu/DropdownMenu";
import { Back } from "./ui";
import type { ArtifactLink } from "./wire";
import type { Head } from "./PageBody";

/** One revision a picker offers: its number, who kept it and when. */
export type RevisionOf = {
  number: number;
  by: "agent" | "owner";
  at: string;
};

const stamp = (at: string): string => {
  const when = new Date(at);
  return Number.isNaN(when.getTime())
    ? ""
    : when.toLocaleString("en-GB", {
        day: "numeric",
        month: "short",
        hour: "2-digit",
        minute: "2-digit",
        hour12: false,
      });
};

/** The revision picker: a menu of every revision, newest first, each with who kept it and when. */
function Picker({
  revisions,
  shown,
  onPick,
}: {
  revisions: readonly RevisionOf[];
  shown: number;
  onPick: (revision: number) => void;
}) {
  const entries = [
    ...revisions,
  ]
    .sort((a, b) => b.number - a.number)
    .map(
      (one): DropdownMenuEntry => ({
        kind: "item",
        id: String(one.number),
        label: `Revision ${String(one.number)}`,
        detail: `${one.by === "owner" ? "you" : "the Job"}, ${stamp(one.at)}`,
        selected: one.number === shown,
      }),
    );
  return (
    <DropdownMenu
      plain
      align="start"
      triggerLabel={`Revision ${String(shown)}`}
      triggerTooltip="Revision"
      entries={entries}
      onSelect={(id) => onPick(Number(id))}
    />
  );
}

const LINK = "link:";
const LINK_GLYPH = {
  pull_request: GitPullRequest,
  plan_step: CircleDot,
  task: CircleDot,
  link: ExternalLink,
} as const;

/** The contents: a menu of the page's headings, which scrolls to the one chosen, then what it links to. An address opens; a step or a pull request is only named. */
function Contents({ heads, links }: { heads: readonly Head[]; links: readonly ArtifactLink[] }) {
  const entries: DropdownMenuEntry[] = heads.map(
    (one): DropdownMenuEntry => ({
      kind: "item",
      id: one.id,
      label: one.text,
      ...(one.level > 1
        ? {
            member: true,
          }
        : {}),
    }),
  );
  if (links.length > 0)
    entries.push(
      ...(entries.length === 0
        ? []
        : [
            {
              kind: "separator" as const,
              id: "links-rule",
            },
          ]),
      {
        kind: "label",
        id: "links",
        label: "Links",
      },
      ...links.map(
        (link, n): DropdownMenuEntry => ({
          kind: "item",
          id: `${LINK}${String(n)}`,
          label: link.label,
          icon: LINK_GLYPH[link.kind],
          ...(/^https?:\/\//.test(link.target)
            ? {}
            : {
                disabled: true,
              }),
        }),
      ),
    );
  return (
    <DropdownMenu
      plain
      align="end"
      icon={List}
      triggerLabel="Contents"
      entries={entries}
      onSelect={(id) => {
        if (id.startsWith(LINK)) {
          const link = links[Number(id.slice(LINK.length))];
          if (link !== undefined) window.open(link.target, "_blank", "noopener");
          return;
        }
        document.getElementById(id)?.scrollIntoView({
          block: "start",
        });
      }}
    />
  );
}

/** What it is for, on one line cut short: a tap shows the whole sentence, and another folds it. */
function ForSentence({ text }: { text: string }) {
  const [whole, setWhole] = useState(false);
  return (
    <button
      type="button"
      className="pk-reader__for"
      aria-expanded={whole}
      data-whole={whole ? "true" : undefined}
      onClick={() => setWhole((was) => !was)}
    >
      <span className="pk-reader__for-line">
        <span className="pk-bc__for-head">For:</span> {text}
      </span>
    </button>
  );
}

export function Reader({
  facts,
  keep,
  onBack,
  back = "Back to the Job",
  revisions,
  shown,
  onPick,
  heads,
  acts,
  says,
  ready,
  titled = true,
  children,
}: {
  facts: BandFacts;
  /** Names what he types in the note box, which is kept. */
  keep: string;
  onBack: () => void;
  back?: string;
  revisions?: readonly RevisionOf[];
  /** The revision the words are of, which is the newest unless a picker chose another. */
  shown?: number;
  onPick?: (revision: number) => void;
  heads?: readonly Head[];
  /** Its answers: each is absent where the reader cannot send it, and all are while an earlier revision is read. */
  acts?: BandActs;
  says?: string | undefined;
  /** It can be sent back with nothing typed, since notes beside the words say enough. */
  ready?: boolean;
  /** The band names the title. A document of blocks names its own, so the band does not say it twice. */
  titled?: boolean;
  children: ReactNode;
}) {
  const newest = revisions?.reduce((most, one) => Math.max(most, one.number), 0);
  const earlier = shown !== undefined && newest !== undefined && shown < newest;
  const asking = facts.stand === "asking" && !earlier && acts !== undefined;
  const ask = useAsk(keep, asking);
  const noted = acts?.ask !== undefined;
  const contents = heads ?? [];
  const links = facts.forLine?.links ?? [];
  const forText = facts.forLine?.text?.trim() ?? "";
  return (
    <section className="pk-screen pk-reader" aria-label={facts.title}>
      <header className="pk-reader__head" data-stand={facts.stand}>
        <div className="pk-reader__top">
          <KindTile form={facts.form} />
          {titled ? (
            <h1 className="pk-reader__title">{facts.title}</h1>
          ) : (
            <span className="pk-reader__title" />
          )}
          <StateChip stand={facts.stand} words={facts.words} />
          {revisions === undefined || revisions.length === 0 || shown === undefined ? (
            facts.revision === undefined ? null : (
              <RevisionChip {...facts.revision} />
            )
          ) : (
            <Picker revisions={revisions} shown={shown} onPick={(revision) => onPick?.(revision)} />
          )}
          {facts.yours === undefined || earlier ? null : <YoursPill said={facts.yours} />}
          {contents.length < 2 && links.length === 0 ? null : (
            <Contents heads={contents.length < 2 ? [] : contents} links={links} />
          )}
          <Back label={back} onClick={onBack} />
        </div>
        {forText === "" ? null : <ForSentence text={forText} />}
        {asking && acts !== undefined ? (
          <div className="pk-reader__acts">
            <Answers acts={acts} ask={ask} />
            {acts.dismiss === undefined ? null : <DismissAct onDismiss={acts.dismiss} />}
          </div>
        ) : null}
      </header>
      <div className="pk-body pk-reader__body">
        {earlier ? (
          <p className="pk-reader__earlier" role="status">
            Revision {shown} is for reading. Revision {newest} is the one you answer.
          </p>
        ) : null}
        {ask.noting && noted && acts?.ask !== undefined ? (
          <AskBox ask={ask} onSend={acts.ask} says={says} ready={ready === true} />
        ) : says === undefined ? null : (
          <p className="pk-bc__says" role="status">
            {says}
          </p>
        )}
        {children}
      </div>
    </section>
  );
}
