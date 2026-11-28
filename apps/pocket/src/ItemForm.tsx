// An item's body: the one part of an artifact its form holds, drawn as the Job's own screen draws it. A drawing, takes,
// a table or buttons are `ArtifactParts` over an artifact of that one part, so they answer, show their pictures and keep
// their styles as they do on the Job. A page is a row that opens it. An Operator's card has no artifact to answer: its
// takes are its options, and a pick answers the card with the option of the same label, else the same place.

import { FileText } from "lucide-react";
import { ArtifactParts } from "./Artifact";
import { attempt } from "./jobState";
import { documentPath, go } from "./router";
import { answersOn, readList } from "./reviewList";
import type { Mac } from "./fleet";
import type { ArtifactPart, ItemForm as Formed, JobArtifact, ToReviewItem } from "./wire";

/** The words a card's read says under its form. */
export function Read({ text }: { text: string }) {
  return <p className="pk-rv__read">{text}</p>;
}

/** Whether the part answers on its own, with its own Approve or pick, so the item needs no second one. */
export const answersItself = (part: ArtifactPart): boolean =>
  part.asks && part.state === "open" && part.kind !== "buttons";

function PageRow({ mac, item, path }: { mac: Mac; item: ToReviewItem; path: string }) {
  const name = path.split("/").pop() ?? path;
  return (
    <button
      type="button"
      className="pk-rv__page"
      onClick={() => go(documentPath(mac.machine.origin, item.job.id, path))}
    >
      <FileText size={16} aria-hidden="true" />
      <span className="pk-rv__page-name">{name}</span>
    </button>
  );
}

export function ItemForm({
  mac,
  item,
  form,
  keep,
  onSaid,
}: {
  mac: Mac;
  item: ToReviewItem;
  form: Formed;
  keep: string;
  onSaid: (says: string) => void;
}) {
  const card = item.answer.op === "operator_answer" ? item.answer : undefined;
  const part: ArtifactPart =
    card !== undefined && form.part.kind === "takes"
      ? {
          ...form.part,
          asks: true,
          state: "open",
        }
      : form.part;
  const options = item.row.act.kind === "answer" ? item.row.act.options : [];
  const pick =
    card === undefined || part.kind !== "takes"
      ? undefined
      : async (take: string): Promise<string | null> => {
          const at = part.takes.findIndex((one) => one.id === take);
          const title = part.takes[at]?.title;
          const option = options.find((one) => one.label === title) ?? options[at];
          if (option === undefined) return "That take has no option.";
          const refused = await attempt(
            () =>
              answersOn(mac.machine).operatorAnswer(
                {
                  id: card.id,
                  answer: "yes",
                  option: option.label,
                },
                item.job.id,
              ),
            mac.machine,
          );
          onSaid(refused ?? "");
          return refused;
        };
  const artifact: JobArtifact = {
    id: form.artifact,
    title: item.row.text,
    form: "sketch",
    revisions: [],
    state: "asking",
    parts: [
      part,
    ],
  };
  return (
    <>
      {part.kind === "page" ? (
        <PageRow mac={mac} item={item} path={part.path} />
      ) : (
        <div className="pk-rv__parts">
          <ArtifactParts
            machine={mac.machine}
            id={item.job.id}
            artifact={artifact}
            keep={keep}
            reread={() => void readList(mac.machine)}
            {...(pick === undefined
              ? {}
              : {
                  onPick: pick,
                })}
          />
        </div>
      )}
      {item.read === undefined ? null : <Read text={item.read} />}
    </>
  );
}
