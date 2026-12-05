// A block's words, which the schema writes as inline markdown only (`crates/ipc/src/blocks.rs`, `Prose`): `**strong**`,
// `*emphasis*`, `` `code` ``, `[words](https://…)`, and `[words](#block-id)`, which jumps to that block. `Prose` draws
// whole markdown and leaves a `#` link as its words, so a block's own few marks are read here.

import type { ReactNode } from "react";

/** Where a `#block-id` link goes: the element of that block. */
export const blockAnchor = (id: string) => `blk-${id}`;

const MARK = /\*\*([^*]+)\*\*|\*([^*]+)\*|`([^`]+)`|\[([^\]]+)\]\(([^)\s]+)\)/g;

/** The words as they read, marks dropped and a link its words: what a screen reader and a search are given. */
export function plainOf(text: string): string {
  return text.replace(MARK, (_, strong, em, code, words) => strong ?? em ?? code ?? words ?? "");
}

export function Inline({ text }: { text: string }) {
  const out: ReactNode[] = [];
  let at = 0;
  for (const found of text.matchAll(MARK)) {
    const start = found.index ?? 0;
    if (start > at) out.push(text.slice(at, start));
    const [, strong, em, code, words, href] = found;
    const key = String(start);
    if (strong !== undefined)
      out.push(
        <strong key={key} className="pk-blk__strong">
          {strong}
        </strong>,
      );
    else if (em !== undefined) out.push(<em key={key}>{em}</em>);
    else if (code !== undefined)
      out.push(
        <code key={key} className="pk-blk__code-inline">
          {code}
        </code>,
      );
    else if (words !== undefined && href !== undefined) out.push(link(key, words, href));
    at = start + found[0].length;
  }
  if (at < text.length) out.push(text.slice(at));
  return <>{out}</>;
}

function link(key: string, words: string, href: string): ReactNode {
  if (href.startsWith("#"))
    return (
      <a
        key={key}
        className="pk-blk__link"
        href={`#${blockAnchor(href.slice(1))}`}
        onClick={(event) => {
          event.preventDefault();
          document.getElementById(blockAnchor(href.slice(1)))?.scrollIntoView({
            block: "start",
          });
        }}
      >
        {words}
      </a>
    );
  if (!/^https?:\/\//.test(href)) return <span key={key}>{words}</span>;
  return (
    <a key={key} className="pk-blk__link" href={href} target="_blank" rel="noopener noreferrer">
      {words}
    </a>
  );
}
