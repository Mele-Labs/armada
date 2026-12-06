// A walk card's answers, as the Mac card's foot has them: Approve (one for each take, where the walk has takes), and Ask for changes, which opens a note box with Cancel and Send.
// Each sends the Job a message and the thread reads it back: Approve folds the card to its Approved line, and his note stands
// as his Changes asked line, so nothing here keeps what was sent.

import { useState, type ReactNode } from "react";
import { Button } from "./kit/components/primitives/Button/Button";
import { Textarea } from "./kit/components/primitives/Textarea/Textarea";

export function WalkAnswers({
  title,
  keep,
  takes = [],
  strips,
  approve,
  ask,
}: {
  title: string;
  /** What the note box keeps its draft under. */
  keep: string;
  /** The names of the walk's takes, each with its own Approve in place of the walk's. */
  takes?: readonly string[];
  /** Each take's step pictures, in the takes' order: the card draws each take as a group, its name, its pictures, then its own Approve. */
  strips?: readonly ReactNode[];
  /** Approve, with the take's place where the walk has takes. */
  approve: (take?: number) => Promise<boolean>;
  ask: (note: string) => Promise<boolean>;
}) {
  const [asking, setAsking] = useState(false);
  const [words, setWords] = useState("");
  const [going, setGoing] = useState<"approve" | "ask" | number | undefined>(undefined);
  // What was sent stays pressed until the thread's next read takes the card away or folds it.
  const [sent, setSent] = useState(false);
  const go = (which: "approve" | "ask" | number, act: () => Promise<boolean>) => {
    setGoing(which);
    void act()
      .then((went) => {
        if (!went) return;
        setSent(true);
        if (which === "ask") {
          setWords("");
          setAsking(false);
        }
      })
      .finally(() => setGoing(undefined));
  };
  const busy = going !== undefined || sent;
  const grouped = takes.length > 0 && strips !== undefined;
  return (
    <>
      {grouped ? (
        <div className="pk-walk__takes">
          {takes.map((name, at) => (
            <section key={`${at}:${name}`} className="pk-walk__take" aria-label={`Take ${name}`}>
              <h4 className="pk-walk__take-name">{name}</h4>
              {strips[at]}
              {asking ? null : (
                <div className="pk-walk__acts pk-walk__acts--solo pk-walk__take-act">
                  <Button
                    variant="primary"
                    pending={going === at}
                    disabled={busy}
                    aria-label={`Approve take ${name}`}
                    onClick={() => go(at, () => approve(at))}
                  >
                    Approve
                  </Button>
                </div>
              )}
            </section>
          ))}
        </div>
      ) : null}
      <div className="pk-walk__answers">
        {asking ? (
          <div className="pk-walk__note">
            <Textarea
              keep={keep}
              rows={3}
              grow
              aria-label={`What should change in ${title}`}
              placeholder="What should change?"
              value={words}
              onChange={(event) => setWords(event.target.value)}
            />
            <div className="pk-walk__acts">
              <Button
                variant="secondary"
                disabled={busy}
                aria-label={`Cancel the changes to ${title}`}
                onClick={() => setAsking(false)}
              >
                Cancel
              </Button>
              <Button
                variant="primary"
                pending={going === "ask"}
                disabled={busy || words.trim() === ""}
                aria-label={`Send the changes to ${title}`}
                onClick={() => go("ask", () => ask(words.trim()))}
              >
                Send
              </Button>
            </div>
          </div>
        ) : grouped ? (
          <div className="pk-walk__acts pk-walk__acts--solo">
            <Button
              variant="secondary"
              disabled={busy}
              aria-label={`Ask for changes ${title}`}
              onClick={() => setAsking(true)}
            >
              Ask for changes
            </Button>
          </div>
        ) : takes.length > 0 ? (
          <div className="pk-walk__acts">
            {takes.map((name, at) => (
              <Button
                key={`${at}:${name}`}
                variant="primary"
                pending={going === at}
                disabled={busy}
                aria-label={`Approve take ${name}`}
                onClick={() => go(at, () => approve(at))}
              >
                {name}
              </Button>
            ))}
            <Button
              variant="secondary"
              disabled={busy}
              aria-label={`Ask for changes ${title}`}
              onClick={() => setAsking(true)}
            >
              Ask for changes
            </Button>
          </div>
        ) : (
          <div className="pk-walk__acts">
            <Button
              variant="secondary"
              disabled={busy}
              aria-label={`Ask for changes ${title}`}
              onClick={() => setAsking(true)}
            >
              Ask for changes
            </Button>
            <Button
              variant="primary"
              pending={going === "approve"}
              disabled={busy}
              aria-label={`Approve ${title}`}
              onClick={() => go("approve", () => approve())}
            >
              Approve
            </Button>
          </div>
        )}
      </div>
    </>
  );
}
