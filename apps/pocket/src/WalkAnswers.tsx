// A walk card's answers, as the Mac card's foot has them: Approve, and Ask for changes, which opens a note box with Cancel and Send.
// Each sends the Job a message and the thread reads it back: Approve folds the card to its Approved line, and his note stands
// as his Changes asked line, so nothing here keeps what was sent.

import { useState } from "react";
import { Button } from "./kit/components/primitives/Button/Button";
import { Textarea } from "./kit/components/primitives/Textarea/Textarea";

export function WalkAnswers({
  title,
  keep,
  approve,
  ask,
}: {
  title: string;
  /** What the note box keeps its draft under. */
  keep: string;
  approve: () => Promise<boolean>;
  ask: (note: string) => Promise<boolean>;
}) {
  const [asking, setAsking] = useState(false);
  const [words, setWords] = useState("");
  const [going, setGoing] = useState<"approve" | "ask" | undefined>(undefined);
  // What was sent stays pressed until the thread's next read takes the card away or folds it.
  const [sent, setSent] = useState(false);
  const go = (which: "approve" | "ask", act: () => Promise<boolean>) => {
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
  return (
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
            onClick={() => go("approve", approve)}
          >
            Approve
          </Button>
        </div>
      )}
    </div>
  );
}
