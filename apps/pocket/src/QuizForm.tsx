// A Job's quiz round, answered in place as the native card answers it. One question stands in front, with a dot for
// each question of the round; its options are radios for a single pick and checkboxes for several, each with what
// choosing it costs, and under them a note. Discuss opens the question's talk and More like this is a switch that
// answers nothing. After the last question the round's end asks: keep going, wrap up, or his own words. Nothing is sent
// until that end is chosen, and then once, with every answer in the order asked.

import { useState } from "react";
import { Check, Circle, CircleDot, Square, SquareCheck } from "lucide-react";
import { Button } from "./kit/components/primitives/Button/Button";
import { Textarea } from "./kit/components/primitives/Textarea/Textarea";
import { Tooltip } from "./kit/components/primitives/Tooltip/Tooltip";
import type { QuizAnswer, QuizEnd, QuizQuestionView, QuizView } from "./wire";

/** The end of a round, by its place in the rows drawn: the two the agent offers, then his own words. */
const OTHER = 2;

/** A round's band: its name and number. */
export const quizBand = (view: QuizView): string => `Quiz: ${view.quiz}, round ${view.number}`;

type Props = {
  view: QuizView;
  /** What he types is kept under this, as every box on the card is. */
  keep: string;
  /** The item's frame already says the band. */
  headed?: boolean;
  /** Sends the round, and answers whether Fleet took it. */
  answer: (answers: QuizAnswer[], end: QuizEnd) => Promise<boolean>;
  /** Sends his words on one question, by its id, and answers whether Fleet took them. */
  discuss: (question: string, text: string) => Promise<boolean>;
};

/** What he has done to each question, by its place in the round. */
type Marks = {
  picked: number[][];
  other: boolean[];
  skipped: boolean[];
  more: boolean[];
};

const blank = (total: number): Marks => ({
  picked: Array.from(
    {
      length: total,
    },
    () => [],
  ),
  other: Array<boolean>(total).fill(false),
  skipped: Array<boolean>(total).fill(false),
  more: Array<boolean>(total).fill(false),
});

const named = (one: QuizQuestionView): string => (one.header === "" ? one.question : one.header);

/** The round's end in the order drawn: the agent's pick first. */
const endsOf = (view: QuizView) =>
  view.wrap_pick
    ? ([
        "Wrap up",
        "Keep going",
      ] as const)
    : ([
        "Keep going",
        "Wrap up",
      ] as const);

/** What each end costs him, in the order the ends are drawn. */
function costsOf(view: QuizView): [
  string,
  string,
] {
  const left = view.left.join(", ");
  const keep = left === "" ? "The agent asks what it still needs" : `Next round: ${left}`;
  const wrap =
    left === ""
      ? "The page goes to review"
      : "The page goes to review; what is left is marked not settled";
  return view.wrap_pick
    ? [
        wrap,
        keep,
      ]
    : [
        keep,
        wrap,
      ];
}

/** One option, or one end: a radio or a checkbox with its words and what it costs. */
function Row({
  role,
  on,
  label,
  cost,
  chip,
  onPress,
}: {
  role: "radio" | "checkbox";
  on: boolean;
  label: string;
  cost?: string;
  chip?: string;
  onPress: () => void;
}) {
  const Glyph = role === "radio" ? (on ? CircleDot : Circle) : on ? SquareCheck : Square;
  return (
    <button type="button" role={role} aria-checked={on} className="pk-choice" onClick={onPress}>
      <Glyph size={16} aria-hidden="true" className="pk-quiz__mark" />
      <span className="pk-choice__words">
        {label}
        {cost === undefined || cost === "" ? null : <span className="pk-choice__says">{cost}</span>}
      </span>
      {chip === undefined ? null : <span className="pk-quiz__chip">{chip}</span>}
    </button>
  );
}

/** A press that stays lit while what it set is on. */
function Lit({
  on,
  said,
  tip,
  onPress,
}: {
  on: boolean;
  said: string;
  tip: string;
  onPress: () => void;
}) {
  return (
    <Tooltip label={tip}>
      <Button variant="secondary" size="sm" aria-pressed={on} data-lit={on} onClick={onPress}>
        {said}
        {on ? <Check size={14} aria-hidden="true" /> : null}
      </Button>
    </Tooltip>
  );
}

export function QuizForm({ view, keep, headed = false, answer, discuss }: Props) {
  const total = view.questions.length;
  const [front, setFront] = useState(0);
  const [marks, setMarks] = useState<Marks>(() => blank(total));
  const [talking, setTalking] = useState(false);
  const [ending, setEnding] = useState(false);
  const [endPick, setEndPick] = useState<number | undefined>(undefined);
  const [sending, setSending] = useState(false);
  const [notes, setNotes] = useState<Record<string, string>>({});
  const [others, setOthers] = useState<Record<string, string>>({});
  const [said, setSaid] = useState<Record<string, string>>({});
  const [endWords, setEndWords] = useState("");

  const question = view.questions[front];
  if (question === undefined) return null;
  const last = front + 1 === total;
  const wordsOf = (id: string) => (others[id] ?? "").trim();
  const chosenOf = (at: number) =>
    (marks.picked[at] ?? []).flatMap((n) => {
      const label = view.questions[at]?.options[n]?.label;
      return label === undefined
        ? []
        : [
            label,
          ];
    });
  const answered = (at: number) => {
    const id = view.questions[at]?.id ?? "";
    return chosenOf(at).length > 0 || ((marks.other[at] ?? false) && wordsOf(id) !== "");
  };
  const settled = (at: number) => (marks.skipped[at] ?? false) || answered(at);
  const everySettled = view.questions.every((_, at) => settled(at));

  const mark = (change: (was: Marks) => Marks) => setMarks(change);
  const goTo = (at: number) => {
    setFront(Math.min(Math.max(at, 0), total - 1));
    setEnding(false);
    setTalking(false);
  };

  const pick = (n: number) => {
    setTalking(false);
    mark((was) => {
      const picked = was.picked.map((one) => [
        ...one,
      ]);
      const skipped = [
        ...was.skipped,
      ];
      const other = [
        ...was.other,
      ];
      skipped[front] = false;
      if (question.multi) {
        const here = picked[front] ?? [];
        picked[front] = here.includes(n)
          ? here.filter((one) => one !== n)
          : [
              ...here,
              n,
            ];
      } else {
        picked[front] = [
          n,
        ];
        other[front] = false;
      }
      return {
        ...was,
        picked,
        skipped,
        other,
      };
    });
    if (!question.multi && !last) setFront(front + 1);
  };

  const pickOther = () => {
    setTalking(false);
    mark((was) => {
      const other = [
        ...was.other,
      ];
      const picked = was.picked.map((one) => [
        ...one,
      ]);
      const skipped = [
        ...was.skipped,
      ];
      other[front] = question.multi ? !other[front] : true;
      skipped[front] = false;
      if (!question.multi) picked[front] = [];
      return {
        ...was,
        other,
        picked,
        skipped,
      };
    });
  };

  const skip = () => {
    mark((was) => {
      const skipped = [
        ...was.skipped,
      ];
      const picked = was.picked.map((one) => [
        ...one,
      ]);
      const other = [
        ...was.other,
      ];
      skipped[front] = true;
      picked[front] = [];
      other[front] = false;
      return {
        ...was,
        skipped,
        picked,
        other,
      };
    });
    setTalking(false);
    if (!last) setFront(front + 1);
  };

  const more = () =>
    mark((was) => {
      const next = [
        ...was.more,
      ];
      next[front] = !next[front];
      return {
        ...was,
        more: next,
      };
    });

  const wire = (): QuizAnswer[] =>
    view.questions.map((one, at) => {
      const skipped = marks.skipped[at] ?? false;
      const chosen = skipped ? [] : chosenOf(at);
      const other = skipped || !(marks.other[at] ?? false) ? "" : wordsOf(one.id);
      const note = (notes[one.id] ?? "").trim();
      return {
        question: one.id,
        ...(chosen.length === 0
          ? {}
          : {
              chosen,
            }),
        ...(other === ""
          ? {}
          : {
              other,
            }),
        ...(note === ""
          ? {}
          : {
              note,
            }),
        ...(skipped
          ? {
              skipped: true,
            }
          : {}),
        ...(marks.more[at] === true
          ? {
              more_like_this: true,
            }
          : {}),
      };
    });

  const ends = endsOf(view);
  const endOf = (): QuizEnd | undefined => {
    if (endPick === undefined) return undefined;
    if (endPick === OTHER)
      return endWords.trim() === ""
        ? undefined
        : {
            kind: "other",
            text: endWords.trim(),
          };
    return {
      kind: ends[endPick] === "Wrap up" ? "wrap_up" : "keep_going",
    };
  };
  const end = endOf();

  const send = () => {
    if (end === undefined || sending) return;
    setSending(true);
    void answer(wire(), end).then(() => setSending(false));
  };

  const say = () => {
    const text = (said[question.id] ?? "").trim();
    if (text === "") return;
    void discuss(question.id, text).then((went) => {
      if (went)
        setSaid((was) => ({
          ...was,
          [question.id]: "",
        }));
    });
  };

  const dots = (
    <ol className="pk-quiz__dots" aria-label="Questions">
      {view.questions.map((one, at) => {
        const done = answered(at);
        const skipped = marks.skipped[at] ?? false;
        const words = done
          ? `${named(one)}: ${[
              ...chosenOf(at),
              ...((marks.other[at] ?? false) && wordsOf(one.id) !== ""
                ? [
                    wordsOf(one.id),
                  ]
                : []),
            ].join(", ")}`
          : skipped
            ? `${named(one)}: skipped`
            : named(one);
        return (
          <li key={one.id}>
            <Tooltip label={words}>
              <button
                type="button"
                className="pk-quiz__dot"
                aria-label={words}
                aria-current={!ending && at === front ? "step" : undefined}
                data-done={done}
                data-skipped={skipped}
                onClick={() => goTo(at)}
              >
                {done ? <Check size={12} aria-hidden="true" /> : at + 1}
              </button>
            </Tooltip>
          </li>
        );
      })}
    </ol>
  );
  const band = (
    <div className="pk-quiz__band">
      {headed ? null : <span className="pk-quiz__name">{quizBand(view)}</span>}
      {dots}
    </div>
  );

  if (ending) {
    const costs = costsOf(view);
    const left = view.left.join(", ");
    const title = `Round ${view.number} sent. Keep going, or wrap up?`;
    return (
      <div className="pk-ask pk-quiz" role="group" aria-label={title}>
        {band}
        <p className="pk-quiz__title">{title}</p>
        {left === "" ? null : <p className="pk-quiz__left">{`Left to settle: ${left}`}</p>}
        <div className="pk-choices" role="radiogroup" aria-label="Options">
          <Row
            role="radio"
            on={endPick === 0}
            label={ends[0]}
            cost={costs[0]}
            chip="My pick"
            onPress={() => setEndPick(0)}
          />
          <Row
            role="radio"
            on={endPick === 1}
            label={ends[1]}
            cost={costs[1]}
            onPress={() => setEndPick(1)}
          />
          <Row
            role="radio"
            on={endPick === OTHER}
            label="Other"
            onPress={() => setEndPick(OTHER)}
          />
        </div>
        {endPick === OTHER ? (
          <Textarea
            keep={`${keep}:end`}
            rows={2}
            aria-label="Other"
            placeholder="Other"
            value={endWords}
            onChange={(event) => setEndWords(event.target.value)}
          />
        ) : null}
        <div className="pk-quiz__acts">
          <Button
            variant="primary"
            data-primary
            disabled={end === undefined || sending}
            pending={sending}
            onClick={send}
          >
            Go on
          </Button>
        </div>
      </div>
    );
  }

  const talk = question.talk;
  const role = question.multi ? "checkbox" : "radio";
  const otherOn = marks.other[front] ?? false;
  const primary = last ? "Send round" : "Next";
  const ready = last ? everySettled : settled(front);
  return (
    <div className="pk-ask pk-quiz" role="group" aria-label={question.question}>
      {band}
      {question.header === "" ? null : <p className="pk-quiz__header">{question.header}</p>}
      <p className="pk-question">{question.question}</p>
      <div
        className="pk-choices"
        role={question.multi ? "group" : "radiogroup"}
        aria-label="Options"
      >
        {question.options.map((option, n) => (
          <Row
            key={option.label}
            role={role}
            on={(marks.picked[front] ?? []).includes(n)}
            label={option.label}
            {...(talking
              ? {}
              : {
                  cost: option.cost,
                })}
            onPress={() => pick(n)}
          />
        ))}
        <Row role={role} on={otherOn} label="Other" onPress={pickOther} />
      </div>
      {otherOn ? (
        <Textarea
          keep={`${keep}:other:${question.id}`}
          rows={2}
          aria-label="Other"
          placeholder="Other"
          value={others[question.id] ?? ""}
          onChange={(event) =>
            setOthers((was) => ({
              ...was,
              [question.id]: event.target.value,
            }))
          }
        />
      ) : null}
      <Textarea
        keep={`${keep}:note:${question.id}`}
        rows={1}
        aria-label="Note"
        placeholder="Note"
        value={notes[question.id] ?? ""}
        onChange={(event) =>
          setNotes((was) => ({
            ...was,
            [question.id]: event.target.value,
          }))
        }
      />
      {talk.length === 0 && !talking ? null : (
        <div className="pk-quiz__talk" role="group" aria-label="Talk">
          {talk.map((line, at) => (
            <div key={`${String(at)}`} className="pk-quiz__said" data-by={line.by}>
              <span className="pk-quiz__by">{line.by === "you" ? "You" : "Agent"}</span>
              <span>{line.text}</span>
            </div>
          ))}
          {talking ? (
            <>
              <Textarea
                keep={`${keep}:talk:${question.id}`}
                rows={2}
                aria-label="Reply"
                placeholder="Reply"
                value={said[question.id] ?? ""}
                onChange={(event) =>
                  setSaid((was) => ({
                    ...was,
                    [question.id]: event.target.value,
                  }))
                }
              />
              <Button
                variant="secondary"
                size="sm"
                disabled={(said[question.id] ?? "").trim() === ""}
                onClick={say}
              >
                Send reply
              </Button>
            </>
          ) : null}
        </div>
      )}
      <div className="pk-quiz__acts">
        <Lit
          on={talking}
          said="Discuss"
          tip={talking ? "Put the talk away" : "Talk about this question"}
          onPress={() => setTalking(!talking)}
        />
        <Lit
          on={marks.more[front] ?? false}
          said="More like this"
          tip={marks.more[front] ? "Asked for more like this" : "Ask for more like this"}
          onPress={more}
        />
        <span className="pk-quiz__rest">
          <Tooltip label="Leave this question and go on">
            <Button variant="ghost" size="sm" onClick={skip}>
              Skip question
            </Button>
          </Tooltip>
          <Button
            variant="primary"
            data-primary
            disabled={!ready}
            onClick={() => (last ? setEnding(true) : goTo(front + 1))}
          >
            {primary}
          </Button>
        </span>
      </div>
    </div>
  );
}
