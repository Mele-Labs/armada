import type { RunningWork } from "../../../../wire/index";
import { useNowWhile } from "../../clock";
import { elapsedWords } from "../SessionRetroRow/SessionRetroRow";
import { BackgroundSection } from "./BackgroundSection";
import { SessionStop } from "./SessionStop";

/** What the working line says: what Fleet says the agent is doing now, else Thinking. */
export function workingWords(doing: string | undefined): string {
  const said = doing?.trim();
  return said === undefined || said === "" ? "Thinking" : said;
}

/**
 * The running turn's line: the busy ring travels its border, it says what the agent is doing and
 * how long the turn has run, and Stop ends the turn. With work running in the background it grows
 * into a card, that work listed under the line, each row with a Stop that ends only it.
 */
export function WorkingPill({
  doing,
  turnSince,
  onStop,
  background = [],
  onStopRunning,
  onOpenBackground,
}: {
  doing?: string;
  turnSince?: string;
  onStop?: () => void;
  background?: readonly RunningWork[];
  onStopRunning?: (id: string) => void;
  onOpenBackground?: (id: string) => void;
}) {
  const now = useNowWhile(turnSince !== undefined);
  const since = turnSince === undefined ? Number.NaN : Date.parse(turnSince);
  const words = workingWords(doing);
  return (
    <div
      className="pk-ring pk-ring--line armada-working-pill"
      data-card={background.length === 0 ? undefined : ""}
      role="status"
      aria-label={words}
    >
      <div className="armada-working-pill__line">
        <span className="armada-working-pill__words">{words}</span>
        {Number.isNaN(since) ? null : (
          <span className="armada-working-pill__time">{elapsedWords(now - since)}</span>
        )}
        {onStop === undefined ? null : <SessionStop onStop={onStop} />}
      </div>
      <BackgroundSection
        work={background}
        {...(onStopRunning === undefined
          ? {}
          : {
              onStopRunning,
            })}
        {...(onOpenBackground === undefined
          ? {}
          : {
              onOpen: onOpenBackground,
            })}
      />
    </div>
  );
}
