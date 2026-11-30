import { Button } from "../../primitives/Button/Button";
import { Square } from "lucide-react";

/** Ends the turn that is running, beside the working mark. The Session then rests, and its box takes the next message. */
export function SessionStop({ onStop }: { onStop: () => void }) {
  return (
    <Button
      variant="ghost"
      size="sm"
      data-stop=""
      aria-label="Stop"
      onClick={(event) => {
        // On a folded tool group's head this press must not open the group.
        event.preventDefault();
        event.stopPropagation();
        onStop();
      }}
    >
      {/* Filled, so it reads as Stop and not as an empty checkbox. */}
      <Square size={10} strokeWidth={0} fill="currentColor" aria-hidden />
      Stop
    </Button>
  );
}
