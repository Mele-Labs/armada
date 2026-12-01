// An item's body: the one part of an artifact its form holds, drawn as the Job's own screen draws it. A drawing, takes,
// a table or buttons are `ArtifactParts` over an artifact of that one part, so they answer, show their pictures and keep
// their styles as they do on the Job. A page is a row that opens it.

import { FileText } from "lucide-react";
import { ArtifactParts } from "./Artifact";
import { documentPath, go } from "./router";
import { readList } from "./reviewList";
import type { Mac } from "./fleet";
import type { ArtifactPart, ItemForm as Formed, JobArtifact, ToReviewItem } from "./wire";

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
}: {
  mac: Mac;
  item: ToReviewItem;
  form: Formed;
  keep: string;
}) {
  const artifact: JobArtifact = {
    id: form.artifact,
    title: item.row.text,
    form: "sketch",
    revisions: [],
    state: "asking",
    parts: [
      form.part,
    ],
  };
  return form.part.kind === "page" ? (
    <PageRow mac={mac} item={item} path={form.part.path} />
  ) : (
    <div className="pk-rv__parts">
      <ArtifactParts
        machine={mac.machine}
        id={item.job.id}
        artifact={artifact}
        keep={keep}
        reread={() => void readList(mac.machine)}
      />
    </div>
  );
}
