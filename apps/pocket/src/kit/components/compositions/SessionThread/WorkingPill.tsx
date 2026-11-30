import { useNowWhile } from "../../clock";
import { elapsedWords } from "../SessionRetroRow/SessionRetroRow";
import { SessionStop } from "./SessionStop";

/** What the working line says: what Fleet says the agent is doing now, else Thinking. */
export function workingWords(doing: string | undefined): string {
  const said = doing?.trim();
  return said === undefined || said === "" ? "Thinking" : said;
}

/**
 * The running turn's line: the busy ring travels its border, it says what the agent is doing and
 * how long the turn has run, and Stop ends the turn.
 */
export function WorkingPill({
  doing,
  turnSince,
  onStop,
}: {
  doing?: string;
  turnSince?: string;
  onStop?: () => void;
}) {
  const now = useNowWhile(turnSince !== undefined);
  const since = turnSince === undefined ? Number.NaN : Date.parse(turnSince);
  const words = workingWords(doing);
  return (
    <div className="pk-ring pk-ring--line armada-working-pill" role="status" aria-label={words}>
      <span className="armada-working-pill__words">{words}</span>
      {Number.isNaN(since) ? null : (
        <span className="armada-working-pill__time">{elapsedWords(now - since)}</span>
      )}
      {onStop === undefined ? null : <SessionStop onStop={onStop} />}
    </div>
  );
}
