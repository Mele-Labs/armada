import { Square } from "lucide-react";
import type { RunningWork } from "../../../../wire/index";
import { useNowWhile } from "../../clock";
import { elapsedWords } from "../SessionRetroRow/SessionRetroRow";

/** What one row calls its kind: a background task is a command. */
const KIND_WORD = {
  subagent: "subagent",
  background_task: "command",
} as const;

/** The subagents and commands running past the line above, folded into one list: no id twice, the record's word for it first. */
export function mergedBackground(
  ...lists: readonly (readonly RunningWork[])[]
): readonly RunningWork[] {
  const seen = new Map<string, RunningWork>();
  for (const list of lists) for (const one of list) if (!seen.has(one.id)) seen.set(one.id, one);
  return [
    ...seen.values(),
  ];
}

/**
 * What runs beyond the live line, under it: a small label and one row for each subagent or background command, with how long it
 * has run and a Stop of its own. That Stop ends the one, never the turn. A subagent's name opens its thread where `onOpen` is given.
 */
export function BackgroundSection({
  work,
  onStopRunning,
  onOpen,
}: {
  work: readonly RunningWork[];
  onStopRunning?: (id: string) => void;
  onOpen?: (id: string) => void;
}) {
  const now = useNowWhile(work.length > 0);
  if (work.length === 0) return null;
  return (
    <section className="armada-background" aria-label="In the background">
      <span className="armada-background__label">In the background</span>
      <ul className="armada-background__rows">
        {work.map((one) => {
          const from = Date.parse(one.since);
          const name =
            one.kind === "subagent" && onOpen !== undefined ? (
              <button
                type="button"
                className="armada-background__name armada-background__name--press"
                aria-label={`Subagent ${one.what}`}
                onClick={() => onOpen(one.id)}
              >
                {one.what}
              </button>
            ) : (
              <span className="armada-background__name">{one.what}</span>
            );
          return (
            <li key={one.id} className="armada-background__row">
              <span className="armada-background__kind">{KIND_WORD[one.kind]}</span>
              {name}
              {Number.isNaN(from) ? null : (
                <span className="armada-background__time">{elapsedWords(now - from)}</span>
              )}
              {onStopRunning === undefined ? null : (
                <button
                  type="button"
                  className="armada-background__stop"
                  aria-label={`Stop ${one.what}`}
                  onClick={(event) => {
                    event.preventDefault();
                    event.stopPropagation();
                    onStopRunning(one.id);
                  }}
                >
                  {/* Filled, as the turn's Stop is, so it reads as Stop and not as an empty checkbox. */}
                  <Square size={7} strokeWidth={0} fill="currentColor" aria-hidden />
                  Stop
                </button>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}
