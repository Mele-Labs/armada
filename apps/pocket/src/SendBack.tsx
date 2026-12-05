// Ask for changes on a takes part: his note sends the takes back with none of them picked, as the Mac's card does.

import { type ReactNode, useState } from "react";
import { Reply } from "lucide-react";
import { Button } from "./kit/components/primitives/Button/Button";
import { Textarea } from "./kit/components/primitives/Textarea/Textarea";
import type { ArtifactPart } from "./wire";

/** The footer's Ask for changes, and once pressed the note box with Send and Cancel in its place. `pick` is the footer's own send. */
export function SendBack({
  keep,
  pick,
  onSend,
}: {
  keep: string;
  pick: ReactNode;
  onSend: (words: string) => void;
}) {
  const [asking, setAsking] = useState(false);
  const [words, setWords] = useState("");
  if (!asking)
    return (
      <>
        {pick}
        <Button size="sm" variant="secondary" onClick={() => setAsking(true)}>
          Ask for changes
        </Button>
      </>
    );
  return (
    <div className="pk-art__send-back">
      <Textarea
        aria-label="What should change"
        placeholder="What should change?"
        rows={3}
        autoFocus
        keep={`${keep}:changes`}
        value={words}
        onChange={(event) => setWords(event.currentTarget.value)}
      />
      <div className="pk-art__send-back-acts">
        <Button
          size="sm"
          variant="primary"
          disabled={words.trim() === ""}
          onClick={() => onSend(words.trim())}
        >
          Send
        </Button>
        <Button size="sm" variant="ghost" onClick={() => setAsking(false)}>
          Cancel
        </Button>
      </div>
    </div>
  );
}

/** A takes part he sent back: Changes asked and his note. */
export function SentBack({
  part,
}: {
  part: Extract<
    ArtifactPart,
    {
      kind: "takes";
    }
  >;
}) {
  if (part.state !== "sent_back") return null;
  return (
    <p className="pk-art__settled" data-how="sent_back">
      <Reply size={16} strokeWidth={2} aria-hidden="true" />
      Changes asked
      {part.answer?.words === undefined ? null : (
        <span className="pk-art__settled-words">{part.answer.words}</span>
      )}
    </p>
  );
}
