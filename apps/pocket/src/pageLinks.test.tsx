// @vitest-environment happy-dom
// A link in a Job's document that names another document of the same Job opens that document, and any other link is left alone.

import { act } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import { PageBody } from "./PageBody";
import { documentNamedBy } from "./thread";

(
  globalThis as {
    IS_REACT_ACT_ENVIRONMENT?: boolean;
  }
).IS_REACT_ACT_ENVIRONMENT = true;

const DOCS = "/Users/user/armada/.armada/documents";
const FROM = `${DOCS}/how-jobs-work.html`;
const VOYAGES = `${DOCS}/how-jobs-work-voyages.html`;
const session = {
  attachments: [
    {
      kind: "artifact",
      form: "document",
      id: FROM,
    },
    {
      kind: "artifact",
      form: "document",
      id: VOYAGES,
    },
    {
      kind: "artifact",
      form: "sketch",
      id: `${DOCS}/a-sketch.html`,
    },
  ],
} as unknown as Parameters<typeof documentNamedBy>[0];

describe("documentNamedBy", () => {
  it("reads a relative href against the folder of the page it is on", () => {
    expect(documentNamedBy(session, FROM, "how-jobs-work-voyages.html")).toBe(VOYAGES);
    expect(documentNamedBy(session, FROM, "./how-jobs-work-voyages.html")).toBe(VOYAGES);
    expect(documentNamedBy(session, VOYAGES, "../documents/how-jobs-work.html")).toBe(FROM);
  });

  it("drops the fragment and the query", () => {
    expect(documentNamedBy(session, FROM, "how-jobs-work-voyages.html#boats")).toBe(VOYAGES);
    expect(documentNamedBy(session, FROM, "how-jobs-work-voyages.html?x=1")).toBe(VOYAGES);
  });

  it("names nothing for an address, an anchor, a missing page or a page that is not a document", () => {
    expect(documentNamedBy(session, FROM, "https://example.com/how-jobs-work-voyages.html")).toBe(
      undefined,
    );
    expect(documentNamedBy(session, FROM, "mailto:a@b.c")).toBeUndefined();
    expect(documentNamedBy(session, FROM, "#top")).toBeUndefined();
    expect(documentNamedBy(session, FROM, "nowhere.html")).toBeUndefined();
    expect(documentNamedBy(session, FROM, "a-sketch.html")).toBeUndefined();
  });
});

describe("a link in a page", () => {
  let host: HTMLElement | undefined;
  afterEach(() => {
    host?.remove();
    host = undefined;
  });
  const drawn = async (onOpenPage: (href: string) => void) => {
    host = document.createElement("div");
    document.body.append(host);
    const html = `<html><body><h1 id="top">Jobs</h1>
      <a id="rel" href="how-jobs-work-voyages.html#boats">Voyages</a>
      <a id="gone" href="nowhere.html">Gone</a>
      <a id="anchor" href="#top">Top</a></body></html>`;
    await act(async () => {
      createRoot(host as HTMLElement).render(
        <PageBody text={html} title="Jobs" onOpenPage={onOpenPage} />,
      );
    });
    return host;
  };
  const press = (link: Element | null) => {
    const click = new MouseEvent("click", {
      bubbles: true,
      cancelable: true,
    });
    act(() => void link?.dispatchEvent(click));
    return click;
  };

  it("hands a relative href to the page opener, and keeps the browser from following it", async () => {
    const opened = vi.fn();
    const click = press((await drawn(opened)).querySelector("#d-rel"));
    expect(opened).toHaveBeenCalledWith("how-jobs-work-voyages.html#boats");
    expect(click.defaultPrevented).toBe(true);
  });

  it("does not follow a relative href from the app's own address, whether or not it opens a page", async () => {
    const click = press((await drawn(() => {})).querySelector("#d-gone"));
    expect(click.defaultPrevented).toBe(true);
  });

  it("does not hand an anchor to the page opener", async () => {
    const opened = vi.fn();
    press((await drawn(opened)).querySelector("#d-anchor"));
    expect(opened).not.toHaveBeenCalled();
  });
});
