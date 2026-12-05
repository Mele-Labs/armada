// A document a Job wrote as blocks, as the phone reads it: each revision as the Job wrote it
// (`/api/sessions/artifacts/page/source`, which the native Bridge reads too), the picks Fleet holds on its takes, and Send
// pick (`/api/sessions/artifacts/vote`). `crates/ipc/src/blocks.rs`.

import { useEffect, useState } from "react";
import type { BlockDocument, CastPageVote, JobArtifact } from "./wire";
import type { CardFacts, CardStand } from "./kit/components/compositions/BlockPage/BlockPage";

import { call, getJson, refusal } from "./client";
import { bodyOf } from "./jobState";
import { itemOf, type Mac } from "./fleet";
import type { Machine } from "./machines";
import { lampOf, type Lamp } from "./rowState";

/** A document is drawn as blocks where its path ends so, as `ipc::blocks::is_block_document` reads it. */
export const isBlockDocument = (page: string): boolean => page.endsWith(".json");

export type BlocksRead =
  | {
      kind: "ready";
      document: BlockDocument;
    }
  | {
      kind: "refused";
      says: string;
    };

const sourceOf = (id: string, page: string, revision: number) =>
  `/api/sessions/artifacts/page/source?session_id=${encodeURIComponent(id)}&artifact=${encodeURIComponent(page)}&revision=${String(revision)}`;

/** Revision `revision` of the document, read once each time it changes. `undefined` while it comes. */
export function useBlocks(
  machine: Machine | undefined,
  id: string,
  page: string,
  revision: number | undefined,
): BlocksRead | undefined {
  const [read, setRead] = useState<BlocksRead | undefined>(undefined);
  useEffect(() => {
    if (machine === undefined || revision === undefined) return;
    let gone = false;
    setRead(undefined);
    getJson<BlockDocument>(machine, sourceOf(id, page, revision)).then(
      (document) =>
        !gone &&
        setRead({
          kind: "ready",
          document,
        }),
      (why) =>
        !gone &&
        setRead({
          kind: "refused",
          says: refusal(why, machine),
        }),
    );
    return () => {
      gone = true;
    };
  }, [
    machine?.origin,
    id,
    page,
    revision,
  ]);
  return read;
}

/** The newest pick Fleet holds on each takes block of the document, by the block's id. */
export function picksOf(artifact: JobArtifact | undefined): Record<string, string> {
  const out: Record<string, string> = {};
  for (const cast of artifact?.votes ?? [])
    if (cast.result.form === "pick") out[cast.vote] = cast.result.take;
  return out;
}

/** Send pick: take `take` cast on takes block `block`, the block's id the vote's. Fleet's refusal in words, else null. */
export async function castPick(
  machine: Machine,
  id: string,
  page: string,
  revision: number,
  block: string,
  take: string,
): Promise<string | null> {
  const body: CastPageVote = {
    session_id: id,
    artifact: page,
    revision,
    vote: block,
    result: {
      form: "pick",
      take,
    },
  };
  try {
    await call(machine, "/api/sessions/artifacts/vote", {
      method: "POST",
      body,
    });
    return null;
  } catch (why) {
    return bodyOf(why).message ?? refusal(why, machine);
  }
}

/** The day an instant falls on, as `3 Dec`. */
export function dayOf(at: string | undefined): string | undefined {
  if (at === undefined) return undefined;
  const when = new Date(at);
  return Number.isNaN(when.getTime())
    ? undefined
    : when.toLocaleDateString("en-GB", {
        day: "numeric",
        month: "short",
      });
}

const STAND: Record<Lamp, CardStand> = {
  needs: "waiting",
  ready: "waiting",
  failed: "failed",
  running: "running",
  done: "done",
  idle: "closed",
};

/** Each Job the document's cards name that this Mac lists: its card from Fleet's row, which a press opens. */
export function jobCardsOf(
  mac: Mac | undefined,
  named: readonly string[],
  open: (job: string) => void,
): Record<string, CardFacts> {
  const out: Record<string, CardFacts> = {};
  if (mac === undefined) return out;
  for (const session of [
    ...mac.needs,
    ...mac.live,
  ]) {
    if (!named.includes(session.id) || out[session.id] !== undefined) continue;
    const item = itemOf(mac, session);
    out[session.id] = {
      title: session.title ?? session.id,
      stand: STAND[lampOf(item)],
      word: item.said,
      opens: () => open(session.id),
    };
  }
  return out;
}
