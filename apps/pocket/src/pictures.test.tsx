// @vitest-environment happy-dom
// Pictures on the phone: a document's inline image, a `show_file` whose path Fleet resolved, and a picture a `Read` looked at.

import { act } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { getJson } from "./client";
import { fixtureMacs } from "./fixture/wire";
import { readViewedPicture } from "./jobState";
import { CallsCard } from "./kit/components/compositions/SessionThread/CallsCard";
import type { SessionThreadRow } from "./kit/components/compositions/SessionThread/SessionThread";
import { readPage } from "./kit/screens/document-page";
import { rowsOfThread } from "./kit/screens/sessions-wire";
import type { Machine } from "./machines";
import { rowsOf, sessionOfThread } from "./thread";
import type { SessionRow } from "./wire";

const machine = {
  origin: "https://studio.tail0.ts.net",
  name: "Studio",
} as Machine;

vi.mock("./client", async (real) => ({
  ...(await real<typeof import("./client")>()),
  call: vi.fn(),
  getJson: vi.fn(),
}));

(
  globalThis as {
    IS_REACT_ACT_ENVIRONMENT?: boolean;
  }
).IS_REACT_ACT_ENVIRONMENT = true;

const said = vi.mocked(getJson);
const DOT =
  "data:image/jpeg;base64,/9j/4AAQSkZJRgABAQEASABIAAD/2wBDAAMCAgMCAgMDAwMEAwMEBQgFBQQEBQoHBwYIDAoMDAsKCwsNDhIQDQ4RDgsLEBYQERMUFRUVDA8XGBYUGBIUFRT/wAALCAABAAEBAREA/8QAFAABAAAAAAAAAAAAAAAAAAAACf/EABQQAQAAAAAAAAAAAAAAAAAAAAD/2gAIAQEAAD8AKp//2Q==";

afterEach(() => {
  vi.restoreAllMocks();
  said.mockReset();
});

describe("a document's picture", () => {
  it("is kept where its bytes are in the page, with its words, and dropped where it names an address", () => {
    const page = readPage(
      `<html><body><h1>Shots</h1>
        <img src="${DOT}" alt="The cockpit">
        <img src="https://example.com/remote.png" alt="Remote">
      </body></html>`,
    );
    const pictures = Array.from(page.root.querySelectorAll("img"));
    expect(pictures).toHaveLength(1);
    expect(pictures[0]!.getAttribute("src")).toBe(DOT);
    expect(pictures[0]!.getAttribute("alt")).toBe("The cockpit");
  });
});

describe("a show_file whose path Fleet resolved", () => {
  it("is the file's row, though the call said /tmp and the ledger holds /private/tmp", () => {
    const wire = structuredClone(
      fixtureMacs(Date.now(), {
        studio: "https://studio",
        laptop: "https://laptop",
      })["https://studio"]!.threads["f1"]!,
    );
    wire.session.attachments = [
      {
        kind: "artifact",
        target: "/private/tmp/x/shot.png",
        state: "standing",
        detail: {
          form: "file",
          title: "shot.png",
        },
        since: new Date().toISOString(),
        changed_at: new Date().toISOString(),
      },
    ];
    wire.rows = [
      {
        kind: "tool",
        id: "t1",
        at: new Date().toISOString(),
        text: "show_file /tmp/x/shot.png",
      },
    ];
    expect(rowsOf(sessionOfThread(wire))).toMatchObject([
      {
        kind: "file",
        path: "/private/tmp/x/shot.png",
        name: "shot.png",
      },
    ]);
  });
});

describe("a Read of a picture", () => {
  const picture = "/r/shot.png";

  it("keeps the wire row's image on the thread row", () => {
    const wire: SessionRow = {
      kind: "tool",
      id: "t1",
      at: new Date().toISOString(),
      text: `Read ${picture}`,
      image: picture,
    };
    expect(
      rowsOfThread(
        "S1",
        [
          wire,
        ],
        () => undefined,
      ),
    ).toMatchObject([
      {
        kind: "tool",
        image: picture,
      },
    ]);
  });

  it("is read from the Mac as a data address", async () => {
    said.mockResolvedValueOnce({
      kind: "picture",
      bytes: "AAAA",
      type: "image/jpeg",
    });
    await expect(readViewedPicture(machine, "S1", picture)).resolves.toEqual({
      kind: "picture",
      url: "data:image/jpeg;base64,AAAA",
    });
    expect(said).toHaveBeenCalledExactlyOnceWith(
      machine,
      `/api/sessions/repository_file?session_id=S1&path=${encodeURIComponent(picture)}`,
    );
  });

  describe("on the calls card's face", () => {
    let host: HTMLDivElement;
    beforeEach(() => {
      host = document.createElement("div");
      document.body.appendChild(host);
      // A frame reads once it is near; here it is near at once.
      vi.stubGlobal(
        "IntersectionObserver",
        class {
          constructor(private seen: IntersectionObserverCallback) {}
          observe() {
            this.seen(
              [
                {
                  isIntersecting: true,
                } as IntersectionObserverEntry,
              ],
              this as unknown as IntersectionObserver,
            );
          }
          disconnect() {}
          unobserve() {}
        },
      );
    });
    afterEach(() => {
      host.remove();
      vi.unstubAllGlobals();
    });

    it("draws the picture while the card is closed", async () => {
      const read = vi.fn().mockResolvedValue({
        kind: "picture",
        url: "data:image/png;base64,AAAA",
      });
      const rows: SessionThreadRow[] = [
        {
          id: "t1",
          at: new Date().toISOString(),
          kind: "tool",
          text: `Read ${picture}`,
          image: picture,
        },
      ];
      const root = createRoot(host);
      await act(async () => {
        root.render(
          <CallsCard rows={rows as never} live={false} tails={[]} onReadPicture={read} />,
        );
      });
      expect(read).toHaveBeenCalledWith(picture);
      expect(host.querySelector("img")?.getAttribute("src")).toBe("data:image/png;base64,AAAA");
      await act(async () => root.unmount());
    });
  });
});
