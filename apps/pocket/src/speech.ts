// The browser's speech recognition, where it has one: Safari and Chrome name it differently and the DOM types carry neither.
// Where it is missing a screen draws no mic button.

type Alternative = {
  transcript: string;
};
type Heard = {
  results: ArrayLike<ArrayLike<Alternative>>;
};
export type Recognition = {
  lang: string;
  interimResults: boolean;
  continuous: boolean;
  onresult: ((event: Heard) => void) | null;
  onerror: ((event: { error: string }) => void) | null;
  onend: (() => void) | null;
  start: () => void;
  stop: () => void;
};

/** The recognition the browser offers, else none. */
export function recognitionOf(): (new () => Recognition) | undefined {
  const scope = globalThis as {
    SpeechRecognition?: new () => Recognition;
    webkitSpeechRecognition?: new () => Recognition;
  };
  return scope.SpeechRecognition ?? scope.webkitSpeechRecognition;
}

/** What was said, as one line. */
export const saidOf = (event: Heard): string =>
  Array.from(event.results, (one) => one[0]?.transcript ?? "")
    .join(" ")
    .replace(/\s+/g, " ")
    .trim();

/** A refusal's code as the sentence for it. */
export const unheardOf = (code: string): string =>
  code === "not-allowed" || code === "service-not-allowed"
    ? "The microphone is not allowed for Armada."
    : "Nothing was heard.";
