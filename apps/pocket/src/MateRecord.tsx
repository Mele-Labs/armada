// The first mate's Record, native's `first_mate/record.rs`: a catch-up card on top holding what it did since he last looked,
// kept per project; the starts it holds; what he can still undo, each with Undo in a fixed column; the rest folded under
// Earlier. Your notes lists each note he left and what became of it. Approved 2 Dec 2026, the long Record on 3 Dec.

import { useState } from "react";
import {
  Bot,
  ChevronDown,
  ChevronRight,
  CircleX,
  Clock,
  CornerDownRight,
  Hourglass,
  ListOrdered,
  Merge,
  SquareTerminal,
  Ticket,
} from "lucide-react";
import { Button } from "./kit/components/primitives/Button/Button";
import { Textarea } from "./kit/components/primitives/Textarea/Textarea";
import { Tooltip } from "./kit/components/primitives/Tooltip/Tooltip";
import { forgetKept, readKept, writeKept } from "./kit/components/keep";
import type {
  FirstMateAct,
  FirstMateActs,
  FirstMateNote,
  FirstMateNotes,
  HeldStarts,
  UndoChoice,
  UndoFirstMateAct,
} from "./wire";

import { call, refusal } from "./client";
import {
  heldNow,
  lineOf,
  mateRoute,
  needsOf,
  NOTES_ROUTE,
  outcomeLine,
  seenKey,
  undoable,
  useRead,
  whenOf,
} from "./firstMate";
import type { itemOf } from "./fleet";
import { StateGlyph } from "./JobList";
import type { Machine } from "./machines";
import { Trouble } from "./ui";

type Titled = (job: string) => ReturnType<typeof itemOf> | undefined;

/** The three ways an Undo of a Job it started ends, native's `render_asking`. */
const CHOICES: {
  choice: UndoChoice;
  label: string;
  said: string;
}[] = [
  {
    choice: "end",
    label: "End it",
    said: "End the Job it started",
  },
  {
    choice: "keep",
    label: "Keep its work",
    said: "Stop its turn and pause it",
  },
  {
    choice: "let_go",
    label: "Let it run",
    said: "Mark it undone and change nothing",
  },
];

export function MateRecord({
  machine,
  project,
  titled,
}: {
  machine: Machine;
  project: string;
  titled: Titled;
}) {
  // He looked now: the catch-up holds what came after his last look, which is kept for next time.
  const [since] = useState(() => {
    const kept = readKept<string>(seenKey(project));
    writeKept(seenKey(project), new Date().toISOString());
    return kept;
  });
  const [mine, setMine] = useState(false);
  const [acts, again] = useRead<FirstMateActs>(machine, mateRoute(project, "/acts"));
  const [starts] = useRead<HeldStarts>(machine, mateRoute(project, "/starts"));
  const [notes] = useRead<FirstMateNotes>(machine, mine ? NOTES_ROUTE : undefined);
  const [earlier, setEarlier] = useState(false);
  const [asking, setAsking] = useState<string | undefined>(undefined);
  const [undoing, setUndoing] = useState<string | undefined>(undefined);
  const [refused, setRefused] = useState<
    | {
        id: string;
        why: string;
      }
    | undefined
  >(undefined);
  const title = (job: string | undefined) =>
    job === undefined ? undefined : (titled(job)?.session.title ?? job);

  const sendUndo = async (id: string, undo: UndoFirstMateAct) => {
    setUndoing(id);
    setRefused(undefined);
    try {
      await call(machine, mateRoute(project, `/acts/${encodeURIComponent(id)}/undo`), {
        method: "POST",
        body: undo,
      });
      setAsking(undefined);
      forgetKept(answerKey(id));
      again();
    } catch (why) {
      setRefused({
        id,
        why: refusal(why, machine),
      });
    } finally {
      setUndoing(undefined);
    }
  };
  const answerKey = (id: string) => `first-mate:undo:${machine.origin}:${id}`;
  const undo = (act: FirstMateAct) => {
    const needs = needsOf(act);
    if (needs === "never") return;
    if (needs === "nothing") void sendUndo(act.id, {});
    else {
      setRefused(undefined);
      setAsking(asking === act.id ? undefined : act.id);
    }
  };

  const filter = (
    <div className="pk-mate-filter" role="radiogroup" aria-label="Show">
      {(
        [
          [
            false,
            "What it did",
          ],
          [
            true,
            "Your notes",
          ],
        ] as const
      ).map(([which, label]) => (
        <button
          key={label}
          type="button"
          role="radio"
          className="pk-mate-area"
          aria-checked={mine === which}
          aria-pressed={mine === which}
          onClick={() => setMine(which)}
        >
          {label}
        </button>
      ))}
    </div>
  );

  if (mine) {
    const held = (notes.value?.notes ?? [])
      .filter(
        (note) =>
          note.kind === "annotation" && (note.project === undefined || note.project === project),
      )
      .reverse();
    return (
      <div className="pk-record">
        {filter}
        <Trouble says={notes.error ?? ""} />
        {notes.value === undefined ? null : held.length === 0 ? (
          <p className="pk-record__quiet">No notes yet</p>
        ) : (
          <ul className="pk-record__rows" aria-label="Your notes">
            {held.map((note) => (
              <NoteRow key={note.id} note={note} titled={titled} />
            ))}
          </ul>
        )}
      </div>
    );
  }

  const all = acts.value?.acts ?? [];
  const after = (act: FirstMateAct) =>
    since === undefined || Date.parse(act.at) > Date.parse(since);
  const fresh = all.filter(after).reverse();
  const old = all.filter((act) => !after(act)).reverse();
  const still = old.filter(undoable);
  const rest = old.filter((act) => !undoable(act));
  const holding = (starts.value?.starts ?? []).filter(heldNow);
  const row = (act: FirstMateAct) => {
    const can = undoable(act);
    const said = lineOf(act, title(act.job));
    const state =
      act.outcome === "refused"
        ? `Refused: ${act.why ?? ""}`
        : act.undone_at !== undefined
          ? "Undone"
          : undefined;
    const needs = needsOf(act);
    return (
      <li key={act.id} className="pk-record__row" data-done={!can || undefined}>
        <span className="pk-record__words">
          <span>{said}</span>
          {state === undefined ? null : <span className="pk-record__state">{state}</span>}
        </span>
        <span className="pk-record__when">{whenOf(act.at)}</span>
        <span className="pk-record__undo">
          {!can ? null : (
            <Tooltip label="Undo what the first mate did">
              <Button
                variant="ghost"
                size="sm"
                pending={undoing === act.id}
                aria-label={`Undo: ${said}`}
                aria-expanded={needs === "nothing" ? undefined : asking === act.id}
                onClick={() => undo(act)}
              >
                Undo
              </Button>
            </Tooltip>
          )}
        </span>
        {asking !== act.id ? null : needs === "choice" ? (
          <span className="pk-record__asking">
            {CHOICES.map((one) => (
              <Tooltip key={one.choice} label={one.said}>
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() =>
                    void sendUndo(act.id, {
                      choice: one.choice,
                    })
                  }
                >
                  {one.label}
                </Button>
              </Tooltip>
            ))}
          </span>
        ) : (
          <UndoAnswer
            keep={answerKey(act.id)}
            onSend={(answer) =>
              void sendUndo(act.id, {
                answer,
              })
            }
          />
        )}
        {refused?.id !== act.id ? null : <span className="pk-record__refused">{refused.why}</span>}
      </li>
    );
  };
  return (
    <div className="pk-record">
      {filter}
      <Trouble says={acts.error ?? ""} />
      <section className="pk-catch-up" aria-label="Catch-up">
        <h2 className="pk-catch-up__band">
          <Bot size={14} aria-hidden="true" />
          {since === undefined ? "What it did" : `Since ${whenOf(since)}`}
        </h2>
        {acts.value === undefined ? null : fresh.length === 0 ? (
          <p className="pk-record__quiet">Nothing new</p>
        ) : (
          <ul className="pk-record__rows">{fresh.map(row)}</ul>
        )}
      </section>
      {holding.length === 0 ? null : (
        <section aria-label="Starts it holds">
          <h3 className="pk-record__head">Starts it holds</h3>
          <ul className="pk-record__rows">
            {holding.map((start) => {
              const queued = start.state === "queued";
              const said = queued ? "Queued past the cap" : "Held for the first mate";
              return (
                <li key={start.id} className="pk-record__row">
                  <span className="pk-record__words pk-record__words--glyph">
                    <Tooltip label={said}>
                      <span className="pk-glyph" data-bucket="waiting" role="img" aria-label={said}>
                        {queued ? (
                          <ListOrdered size={14} aria-hidden="true" />
                        ) : (
                          <Clock size={14} aria-hidden="true" />
                        )}
                      </span>
                    </Tooltip>
                    <span>
                      <span>{start.title}</span>
                      <span className="pk-record__state">{`For ${title(start.job) ?? "a Job"}`}</span>
                    </span>
                  </span>
                  <span className="pk-record__when">{whenOf(start.held_at)}</span>
                  <span className="pk-record__undo" />
                </li>
              );
            })}
          </ul>
        </section>
      )}
      {still.length === 0 ? null : (
        <section aria-label="You can still undo">
          <h3 className="pk-record__head">You can still undo</h3>
          <ul className="pk-record__rows">{still.map(row)}</ul>
        </section>
      )}
      {rest.length === 0 ? null : (
        <section aria-label="Earlier">
          <button
            type="button"
            className="pk-record__fold"
            aria-expanded={earlier}
            onClick={() => setEarlier(!earlier)}
          >
            {earlier ? (
              <ChevronDown size={14} aria-hidden="true" />
            ) : (
              <ChevronRight size={14} aria-hidden="true" />
            )}
            Earlier
          </button>
          {earlier ? <ul className="pk-record__rows">{rest.map(row)}</ul> : null}
        </section>
      )}
    </div>
  );
}

/** His real answer, under an act whose Undo needs it, kept while he types. */
function UndoAnswer({ keep, onSend }: { keep: string; onSend: (answer: string) => void }) {
  const [words, setWords] = useState("");
  return (
    <span className="pk-record__asking pk-record__asking--answer">
      <Textarea
        aria-label="Your real answer"
        placeholder="Your real answer"
        rows={1}
        grow
        keep={keep}
        value={words}
        onChange={(event) => setWords(event.currentTarget.value)}
      />
      <Button
        variant="secondary"
        size="sm"
        disabled={words.trim() === ""}
        onClick={() => onSend(words.trim())}
      >
        Undo and send
      </Button>
    </span>
  );
}

/** A note he left, with what the first mate did with it: its outcome's glyph and words. */
function NoteRow({ note, titled }: { note: FirstMateNote; titled: Titled }) {
  const outcome = note.settled?.outcome;
  const said = outcomeLine(note, (id) => titled(id)?.session.title);
  const job = outcome?.kind === "job" ? titled(outcome.session_id) : undefined;
  const glyph =
    job !== undefined ? (
      <StateGlyph state={job.state} said={job.said} size={14} />
    ) : (
      <Tooltip label={said}>
        <span
          className="pk-glyph pk-note-outcome"
          data-outcome={outcome?.kind ?? (note.lapsed_at === undefined ? "open" : "lapsed")}
          role="img"
          aria-label={said}
        >
          {outcome?.kind === "job" ? (
            <SquareTerminal size={14} aria-hidden="true" />
          ) : outcome?.kind === "issue" ? (
            <Ticket size={14} aria-hidden="true" />
          ) : outcome?.kind === "held" ? (
            <Clock size={14} aria-hidden="true" />
          ) : outcome?.kind === "dropped" ? (
            <CircleX size={14} aria-hidden="true" />
          ) : outcome?.kind === "merged_into" ? (
            <Merge size={14} aria-hidden="true" />
          ) : note.lapsed_at !== undefined ? (
            <CornerDownRight size={14} aria-hidden="true" />
          ) : (
            <Hourglass size={14} aria-hidden="true" />
          )}
        </span>
      </Tooltip>
    );
  return (
    <li className="pk-record__row pk-record__row--note">
      <span className="pk-record__words pk-record__words--glyph">
        {glyph}
        <span>
          <span>{note.title}</span>
          <span className="pk-record__state">{said}</span>
        </span>
      </span>
      <span className="pk-record__when">{whenOf(note.held_at)}</span>
    </li>
  );
}
