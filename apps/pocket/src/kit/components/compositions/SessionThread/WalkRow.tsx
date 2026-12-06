// A native walk in a Job's thread, as native Bridge draws it (`crates/bridge-native/src/job_view/walk_card.rs`): its card at the
// thread's end while it waits on him, each showing a quiet line where it was shown, and his Changes asked and approvals where
// the thread keeps them. A walk plays only on the Mac, so the card answers nothing here and says where it opens.

import type { ReactNode } from "react";
import { AppWindow, Check, Eye, LoaderCircle, Pencil } from "lucide-react";
import { Stamp } from "../../primitives/Stamp/Stamp";
import { Tooltip } from "../../primitives/Tooltip/Tooltip";
import type { TakeShots, WalkShot } from "../../../../wire/index";

/** Where a walk stands, as native's `walk_card::Read` has it. */
export type WalkRead =
  | "changing"
  | "building_changes"
  | "building"
  | "ready_again"
  | "no_change"
  | "ready"
  | "failed";

/** The chip's word and its tooltip, native's own. */
export const WALK_READ: Record<
  WalkRead,
  {
    word: string;
    tip: string;
  }
> = {
  changing: {
    word: "Changing",
    tip: "The Job is still changing the walk. Nothing waits on you yet",
  },
  building_changes: {
    word: "Building your changes",
    tip: "Fleet is building the walk with the Job's changes",
  },
  building: {
    word: "Building",
    tip: "Fleet is building this walk from the Job's branch",
  },
  ready_again: {
    word: "Ready again",
    tip: "Built again from the Job's changes",
  },
  no_change: {
    word: "No change",
    tip: "Built again, and the walk is as it was when you wrote your notes",
  },
  ready: {
    word: "Ready",
    tip: "The walk is built and waits on you",
  },
  failed: {
    word: "Not ready",
    tip: "The build failed and the Job was told",
  },
};

/** Fleet or the Job is at work on it, so its mark turns. */
const works = (read: WalkRead) =>
  read === "changing" || read === "building_changes" || read === "building";

/** What a walk row draws. */
export type WalkFacts =
  /** The card at the thread's end: folded to one line while the Job changes it for his notes. `noted` is when his notes reached the Job. */
  | {
      form: "card";
      /** The walk's address, which his answers on it name. */
      url: string;
      title: string;
      read: WalkRead;
      folded: boolean;
      /** He approved or shipped it, and Fleet has not closed it: the card stands as a line saying so. */
      answered?: "Approved" | "Shipped";
      /** Whether Approve and Ask for changes take a press. */
      answerable: boolean;
      /** The names of the walk's takes, each with an Approve of its own. */
      takes?: readonly string[];
      brief?: string;
      noted?: string;
      /** Each step's picture and words, where the build is ready and took them. */
      shots?: readonly WalkShot[];
      /** Where the walk has takes, each take's own steps under its name, in the takes' order, in place of `shots`. */
      takeShots?: readonly TakeShots[];
      /** What draws them, which the host reads from the Mac. */
      strip?: ReactNode;
      /** What answers the walk, which the host sends from. */
      answers?: ReactNode;
    }
  /** Where the Job showed the walk. */
  | {
      form: "shown";
      title: string;
    }
  /** His Ask for changes, with his note. */
  | {
      form: "asked";
      title: string;
      note: string;
    }
  /** His Approve or Ship it. */
  | {
      form: "did";
      title: string;
      word: "Approved" | "Shipped";
    };

export const OPENS_ON_THE_MAC = "Opens on the Mac";

function WalkKind() {
  return (
    <span className="pk-walk__kind">
      <Eye size={12} strokeWidth={2} aria-hidden />
      Walk
    </span>
  );
}

function ReadChip({ read }: { read: WalkRead }) {
  const { word, tip } = WALK_READ[read];
  return (
    <Tooltip label={tip}>
      <span className="pk-walk__read" data-read={read} role="status" aria-label={word}>
        {works(read) ? (
          <LoaderCircle size={12} strokeWidth={2} aria-hidden className="pk-walk__turn" />
        ) : null}
        {word}
      </span>
    </Tooltip>
  );
}

/** The line under the head that says what his notes came to. */
function NotedLine({ read, noted }: { read: WalkRead; noted: string | undefined }) {
  const said =
    read === "changing" && noted !== undefined ? (
      <>
        The Job has your notes from <Stamp still at={noted} />
      </>
    ) : read === "ready_again" ? (
      "Holds your changes"
    ) : read === "no_change" ? (
      "The Job made no change since your notes"
    ) : null;
  return said === null ? null : (
    <p className="pk-walk__noted" data-read={read} role="status">
      {said}
    </p>
  );
}

export function WalkRow({
  row,
}: {
  row: WalkFacts & {
    id: string;
    at: string;
  };
}) {
  if (row.form === "shown")
    return (
      <li className="pk-walk-shown" aria-label={`Walk shown: ${row.title}`}>
        <AppWindow size={14} strokeWidth={2} aria-hidden />
        <span className="pk-walk-shown__title">{row.title}</span>
      </li>
    );
  if (row.form === "asked")
    return (
      <li className="pk-walk-row">
        <article className="pk-walk" aria-label={`Walk: ${row.title}, Changes asked`}>
          <div className="pk-walk__asked">
            <Pencil size={14} strokeWidth={2} aria-hidden className="pk-walk__asked-mark" />
            <span className="pk-walk__asked-chip">Changes asked</span>
            <span className="pk-walk__asked-note">{row.note}</span>
            <Stamp still at={row.at} className="pk-walk__at" />
          </div>
        </article>
      </li>
    );
  if (row.form === "did")
    return (
      <li className="armada-session-did" role="region" aria-label={`You ${row.word.toLowerCase()}`}>
        <span className="armada-session-did__eyebrow">{row.word}</span>
        <span
          className="armada-session-did__chip"
          role="img"
          aria-label={`${row.word}: ${row.title}`}
        >
          <Check size={12} strokeWidth={2} aria-hidden />
          <span className="armada-session-did__target">{row.title}</span>
        </span>
        <Stamp at={row.at} className="armada-session-did__at" />
      </li>
    );
  const name = `Walk: ${row.title}, ${row.answered ?? WALK_READ[row.read].word}`;
  if (row.folded)
    return (
      <li className="pk-walk-row">
        <article className="pk-walk" aria-label={name}>
          <div className="pk-walk__fold">
            <WalkKind />
            <span className="pk-walk__title">{row.title}</span>
            {row.answered === undefined ? (
              <ReadChip read={row.read} />
            ) : (
              <span className="pk-walk__answered" role="status">
                <Check size={12} strokeWidth={2} aria-hidden />
                {row.answered}
              </span>
            )}
          </div>
        </article>
      </li>
    );
  return (
    <li className="pk-walk-row">
      <article className="pk-walk" aria-label={name}>
        <div className="pk-walk__head">
          <WalkKind />
          <span className="pk-walk__title">{row.title}</span>
          <ReadChip read={row.read} />
        </div>
        {row.brief === undefined ? null : <p className="pk-walk__brief">{row.brief}</p>}
        <NotedLine read={row.read} noted={row.noted} />
        {row.strip}
        <p className="pk-walk__mac">
          <AppWindow size={14} strokeWidth={2} aria-hidden />
          {OPENS_ON_THE_MAC}
        </p>
        {row.answerable ? row.answers : null}
      </article>
    </li>
  );
}
