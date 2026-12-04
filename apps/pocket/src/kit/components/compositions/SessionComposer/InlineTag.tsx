import {
  type LucideIcon,
  SquareTerminal,
  GitPullRequest,
  GitBranch,
  Ticket,
  Bug,
  Layers,
  Terminal,
  PenTool,
  LayoutTemplate,
  FileText,
  ScrollText,
} from "lucide-react";
import { Tooltip } from "../../primitives/Tooltip/Tooltip";

/**
 * What a message tags: **`@` another Session**, **`#` an issue or a pull request by its
 * number**, whose `id` is the number and whose `title` leads with it, `#2214 The title`. A branch is
 * still a kind a message can carry, though neither trigger offers one. **A reported bug** rides the Job started
 * on it: its `id` is the report's, its `title` the report's. **A feature** is `@`'s too: its `id` is
 * `<project id>/<slug>` and its `title` the feature's, with its area's title in `area` for the row to say beside it.
 * **A design entry** is `component/<name>` or `pattern/<name>`, a component's file in `url`. **An artifact** is
 * `<job id>/<artifact id>`, with its Job's title in `job`.
 */
export type ComposerTag = {
  kind:
    | "session"
    | "pull_request"
    | "branch"
    | "issue"
    | "report"
    | "terminal"
    | "feature"
    | "design"
    | "artifact";
  id: string;
  title: string;
  /** What the `@` row says beside the title: a feature's area's title, a design entry's or an artifact's kind. It is not sent. */
  area?: string;
  /** The title of the Job an artifact is of, at the `@` row's end. It is not sent. */
  job?: string;
  /** The forge's address of an issue or a pull request, sent with it. */
  url?: string;
};

/**
 * The title without the reference it leads with: `#2214 ` on the forge, and a key such as `ABC-12 ` where
 * the issue's tag id is that key.
 */
export function titleWithoutReference(tag: Pick<ComposerTag, "kind" | "id" | "title">): string {
  const forge = tag.title.replace(/^#\d+\s*/, "");
  if (forge !== tag.title || tag.kind !== "issue") return forge;
  return tag.title.toLowerCase().startsWith(tag.id.toLowerCase())
    ? tag.title.slice(tag.id.length).trimStart()
    : tag.title;
}

export const TAG_GLYPH: Record<ComposerTag["kind"], LucideIcon> = {
  session: SquareTerminal,
  pull_request: GitPullRequest,
  branch: GitBranch,
  issue: Ticket,
  report: Bug,
  terminal: Terminal,
  feature: Layers,
  design: PenTool,
  artifact: ScrollText,
};

/** An artifact's form, read off its id after the Job's: `sketch:<title>`, `draft:<title>`, else a page's path. */
export function artifactForm(id: string): "sketch" | "draft" | "page" {
  const own = id.slice(id.indexOf("/") + 1);
  return own.startsWith("sketch:") ? "sketch" : own.startsWith("draft:") ? "draft" : "page";
}

const FORM_GLYPH: Record<ReturnType<typeof artifactForm>, LucideIcon> = {
  sketch: LayoutTemplate,
  draft: FileText,
  page: ScrollText,
};

/** A tag's glyph: its kind's, and an artifact's form's. */
export const tagGlyph = (tag: Pick<ComposerTag, "kind" | "id">): LucideIcon =>
  tag.kind === "artifact" ? FORM_GLYPH[artifactForm(tag.id)] : TAG_GLYPH[tag.kind];

/** What colours a tag's glyph, as `data-tag-look`: a design entry, or an artifact's form. Nothing for the rest. */
export const tagLook = (tag: Pick<ComposerTag, "kind" | "id">): string | undefined =>
  tag.kind === "design" ? "design" : tag.kind === "artifact" ? artifactForm(tag.id) : undefined;

/**
 * A tag drawn in the line it was written in: its kind's glyph and its title, in one unit. In the
 * message box it is atomic, so Backspace takes it whole; in the thread it is the same unit, read-only.
 * **With `onOpen` it is a link** to where Bridge shows what it names, with its kind and title on hover.
 */
export function InlineTag({
  tag,
  atomic = false,
  onOpen,
}: {
  tag: ComposerTag;
  atomic?: boolean;
  onOpen?: () => void;
}) {
  const Glyph = tagGlyph(tag);
  if (onOpen !== undefined) {
    return (
      <Tooltip label={`${TAG_KIND_SAID[tag.kind]} · ${titleWithoutReference(tag)}`} asChild>
        <a
          className="armada-inline-tag armada-inline-tag--link"
          href={`#${tag.kind}`}
          onClick={(event) => {
            event.preventDefault();
            onOpen();
          }}
        >
          <Glyph size={12} strokeWidth={2} aria-hidden />
          {tag.title}
        </a>
      </Tooltip>
    );
  }
  return (
    <span
      className="armada-inline-tag"
      {...(atomic
        ? {
            contentEditable: false,
            "data-tag-kind": tag.kind,
            "data-tag-id": tag.id,
            "data-tag-title": tag.title,
            ...(tag.url === undefined
              ? {}
              : {
                  "data-tag-url": tag.url,
                }),
          }
        : {})}
    >
      <Glyph size={12} strokeWidth={2} aria-hidden />
      {tag.title}
    </span>
  );
}

const TAG_KIND_SAID: Record<ComposerTag["kind"], string> = {
  session: "Job",
  pull_request: "Pull request",
  branch: "Branch",
  issue: "Issue",
  report: "Reported bug",
  terminal: "Terminal",
  feature: "Feature",
  design: "Design",
  artifact: "Artifact",
};
