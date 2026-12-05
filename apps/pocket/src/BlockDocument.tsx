// A Job's document written as blocks, opened on the phone: the band as for any page (state, revision, contents and its
// answers), then the blocks drawn by `BlockPage`. A pick on takes goes to Fleet as Bridge's does. His notes stand under the
// block they quote and go back with Ask for changes, as on a page: the Mac's margin threads are not on the phone's routes.

import { useCallback, useMemo, useState } from "react";
import { Plus } from "lucide-react";
import type { Block } from "./wire";
import {
  BlockMiniature,
  BlockPage,
  headsOf,
  type BlockWorld,
} from "./kit/components/compositions/BlockPage/BlockPage";
import { Skeleton } from "./kit/components/primitives/Skeleton/Skeleton";
import { Tooltip } from "./kit/components/primitives/Tooltip/Tooltip";

import { castPick, dayOf, jobCardsOf, picksOf, useBlocks } from "./blocks";
import { NoteCard, putNotes, useDocument } from "./Document";
import { itemOf, macOf } from "./fleet";
import { lampOf } from "./rowState";
import { Reader } from "./Reader";
import { go, jobPath } from "./router";
import { Trouble } from "./ui";
import type { Machine } from "./machines";

type BlockNote = {
  id: string;
  quote: string;
  block: string;
  text: string;
};

/** Every Job a card of the document names. */
const jobsNamed = (blocks: readonly Block[]): string[] =>
  blocks.flatMap((one) =>
    one.type === "job"
      ? [
          one.ref.job,
        ]
      : one.type === "grid" || one.type === "stack"
        ? jobsNamed(one.blocks)
        : [],
  );

export function BlockDocumentView({
  origin,
  id,
  page,
}: {
  origin: string;
  id: string;
  page: string;
}) {
  const { machine, read, doc, artifact, relist, shown, keep, answer, dismiss, readerProps } =
    useDocument(origin, id, page);
  const mac = macOf(origin);
  const revision = shown === 0 ? undefined : shown;
  const blocks = useBlocks(machine, id, page, revision);
  const [notes, setNotes] = useState<readonly BlockNote[]>([]);
  const [selected, setSelected] = useState<Pick<BlockNote, "quote" | "block"> | undefined>(
    undefined,
  );
  const select = useCallback(
    (now: Pick<BlockNote, "quote" | "block"> | undefined) => setSelected(now),
    [],
  );
  const asks = doc?.waits === true;
  const addNote = (on: Pick<BlockNote, "quote" | "block">) => {
    setNotes((was) => [
      ...was,
      {
        id: `n${String(was.length + 1)}`,
        ...on,
        text: "",
      },
    ]);
    window.getSelection()?.removeAllRanges();
  };

  const document = blocks?.kind === "ready" ? blocks.document : undefined;
  const self = mac?.live.find((one) => one.id === id) ?? mac?.needs.find((one) => one.id === id);
  const when = dayOf(artifact?.revisions.find((one) => one.number === revision)?.at);
  const world: BlockWorld = useMemo(
    () => ({
      revision: revision ?? 1,
      ...(self?.project === undefined
        ? {}
        : {
            project: self.project,
          }),
      ...(when === undefined
        ? {}
        : {
            when,
          }),
      live: mac !== undefined && self !== undefined && lampOf(itemOf(mac, self)) === "running",
      votes: picksOf(artifact),
      jobs: jobCardsOf(mac, document === undefined ? [] : jobsNamed(document.blocks), (job) =>
        go(jobPath(origin, job)),
      ),
    }),
    [
      revision,
      self,
      artifact,
      when,
      mac,
      document,
      origin,
    ],
  );

  return (
    <Reader
      {...readerProps}
      titled={document === undefined}
      heads={document === undefined ? [] : headsOf(document)}
      ready={notes.some((one) => one.text.trim() !== "")}
      {...(asks
        ? {
            acts: {
              approve: () =>
                answer({
                  choice: 0,
                }),
              ask: (typed: string) =>
                answer({
                  text: putNotes(typed, notes),
                }),
              dismiss,
            },
          }
        : {})}
    >
      {read.thread === undefined ? <Trouble says={read.error ?? ""} /> : null}
      {doc === undefined && read.thread !== undefined ? (
        <Trouble says="That Job did not write that document." />
      ) : null}
      {blocks?.kind === "refused" ? <Trouble says={blocks.says} /> : null}
      {blocks === undefined && doc !== undefined ? (
        <div className="pk-bc__shapes" role="status" aria-label="Loading the document">
          <Skeleton width="60%" />
          <Skeleton width="30%" />
          <Skeleton />
          <Skeleton width="90%" />
          <Skeleton width="70%" />
        </div>
      ) : null}
      {document === undefined || machine === undefined ? null : (
        <BlockPage
          document={document}
          world={world}
          onVote={(block, take) =>
            castPick(machine, id, page, revision ?? 1, block, take).then((refused) => {
              if (refused === null) relist();
              return refused;
            })
          }
          {...(asks
            ? {
                onAsk: (block: string, question: string) =>
                  addNote({
                    block,
                    quote: question,
                  }),
                onSelect: select,
              }
            : {})}
          under={(block) =>
            notes
              .filter((one) => one.block === block)
              .map((note) => (
                <NoteCard
                  key={note.id}
                  note={note}
                  keep={`${keep}:note`}
                  onText={(typed) =>
                    setNotes((was) =>
                      was.map((one) =>
                        one.id === note.id
                          ? {
                              ...one,
                              text: typed,
                            }
                          : one,
                      ),
                    )
                  }
                  onDrop={() => setNotes((was) => was.filter((one) => one.id !== note.id))}
                />
              ))
          }
        />
      )}
      {selected === undefined || !asks ? null : (
        <div className="pk-note-add">
          <Tooltip label="Add a note under this block">
            <button
              type="button"
              className="pk-bc__act"
              data-kind="secondary"
              onClick={() => addNote(selected)}
            >
              <Plus size={14} aria-hidden="true" />
              Add note
            </button>
          </Tooltip>
        </div>
      )}
    </Reader>
  );
}

/** A document of blocks' first screen, for a card's well: its first words and first rich block. Shapes while it comes. */
export function BlockScreen({
  machine,
  id,
  page,
  revision,
}: {
  machine: Machine;
  id: string;
  page: string;
  revision: number;
}) {
  const blocks = useBlocks(machine, id, page, revision);
  if (blocks === undefined)
    return (
      <div className="pk-bc__shapes" role="status" aria-label="Loading">
        <Skeleton width="40%" />
        <Skeleton />
        <Skeleton width="85%" />
      </div>
    );
  if (blocks.kind !== "ready") return null;
  return (
    <BlockMiniature
      document={blocks.document}
      world={{
        revision,
        live: false,
        votes: {},
        jobs: {},
      }}
    />
  );
}
