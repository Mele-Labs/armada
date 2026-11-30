import { readdirSync, readFileSync } from "node:fs";
import type { SessionRow, WaitingItem } from "./wire";
import { describe, expect, it, vi } from "vitest";

import { homeOf, type Mac } from "./fleet";
import { answer } from "./fixture/gateway";
import { PARTS_JOB, STEP_BAR } from "./fixture/artifacts";
import { artifactsJob, ARTIFACTS_JOB, everyState, fixtureMacs, partsJob } from "./fixture/wire";
import { owesOf, rowStateOf } from "./rowState";
import {
  approvalOf,
  asksOf,
  choicesOf,
  documentOf,
  draftsOf,
  handedOf,
  inAskOrder,
  linksOf,
  onMacOf,
  OPEN_ON_MAC,
  pressesOf,
  rowsOf,
  runsOf,
  sessionOfThread,
  stepsOf,
  takesWords,
  withEarlier,
} from "./thread";
import { jobTags } from "./taggable";
import { jobStateOf } from "./kit/screens/session-state";
import { sketchAnswerOf, documentAnswerOf } from "./kit/screens/thread-cards";
import { call, Refused } from "./client";
import { attemptPage, withNewest } from "./jobState";
import { fit, followScreen } from "./viewport";
import type { PhoneSession } from "./gateway";
import { codeFromInput, linkOf, linkTrouble, waitForConfirm } from "./pairing";
import { openPathOf } from "./ArtifactsList";
import { routeOf } from "./router";
import { bytesOf } from "./push";
import { SseParser } from "./sse";
import { bodyHash, hex, signHeaders, signedMessage, storeHeaders } from "./signing";

// A fixed P-256 key (test only).
const PRIVATE = {
  kty: "EC",
  crv: "P-256",
  x: "f83OJ3D2xF1Bg8vub9tLe1gHMzV76e8Tus9uPHvRVEU",
  y: "x_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0",
  d: "jpsQnnGQmL-YBIffH1136cspYG6-0iY7X1fCE9-E9LI",
};

const EMPTY = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

describe("the signer", () => {
  it("joins method, target, time and the body hash with nothing between", async () => {
    expect(await bodyHash("")).toBe(EMPTY);
    expect(await signedMessage("GET", "/api/sessions?state=ended", 1760000000, "")).toBe(
      `GET/api/sessions?state=ended1760000000${EMPTY}`,
    );
  });

  it("signs that message with the key, as 64 raw bytes the public key verifies", async () => {
    const key = await crypto.subtle.importKey(
      "jwk",
      PRIVATE,
      {
        name: "ECDSA",
        namedCurve: "P-256",
      },
      false,
      [
        "sign",
      ],
    );
    const headers = await signHeaders(key, "abc", "POST", "/api/x", '{"a":1}', 1760000000);
    expect(headers["X-Pocket-Device"]).toBe("abc");
    expect(headers["X-Pocket-Time"]).toBe("1760000000");
    expect(headers["X-Pocket-Signature"]).toMatch(/^[0-9a-f]{128}$/);
    const { d: _private, ...open } = PRIVATE;
    const verify = await crypto.subtle.importKey(
      "jwk",
      open,
      {
        name: "ECDSA",
        namedCurve: "P-256",
      },
      false,
      [
        "verify",
      ],
    );
    const message = new TextEncoder().encode(
      await signedMessage("POST", "/api/x", 1760000000, '{"a":1}'),
    );
    const raw = Uint8Array.from(
      headers["X-Pocket-Signature"].match(/../g)!.map((byte) => parseInt(byte, 16)),
    );
    expect(
      await crypto.subtle.verify(
        {
          name: "ECDSA",
          hash: "SHA-256",
        },
        verify,
        raw,
        message,
      ),
    ).toBe(true);
    expect(hex(raw)).toBe(headers["X-Pocket-Signature"]);
  });

  it("signs the store's text, with the nonce after the time, as the store's test vector does", async () => {
    // The store's own vector (apps/store/test-vectors/signing.json): ECDSA signs differently each run, so the
    // signature the phone makes is checked by verifying it with the vector's public key, not by comparing it.
    const vector = JSON.parse(
      readFileSync(new URL("../../store/test-vectors/signing.json", import.meta.url), "utf8"),
    ) as Record<string, string>;
    const bytes = (base64: string) => Uint8Array.from(atob(base64), (char) => char.charCodeAt(0));
    const curve = {
      name: "ECDSA",
      namedCurve: "P-256",
    };
    const key = await crypto.subtle.importKey(
      "pkcs8",
      bytes(vector["private_key_pkcs8_base64"]!),
      curve,
      false,
      [
        "sign",
      ],
    );
    const open = await crypto.subtle.importKey(
      "spki",
      bytes(vector["public_key_spki_base64"]!),
      curve,
      false,
      [
        "verify",
      ],
    );
    const headers = await storeHeaders(
      key,
      "7001.phone",
      vector["method"]!,
      vector["path_and_query"]!,
      vector["body"]!,
      vector["time"]!,
      vector["nonce"]!,
    );
    expect(await bodyHash(vector["body"]!)).toBe(vector["body_sha256_hex"]);
    expect(headers).toMatchObject({
      "X-Armada-Device": "7001.phone",
      "X-Armada-Time": vector["time"],
      "X-Armada-Nonce": vector["nonce"],
    });
    expect(headers["X-Armada-Signature"]).toMatch(/^[0-9a-f]{128}$/);
    const verifies = (signature: string) =>
      crypto.subtle.verify(
        {
          name: "ECDSA",
          hash: "SHA-256",
        },
        open,
        Uint8Array.from(signature.match(/../g)!.map((byte) => parseInt(byte, 16))),
        new TextEncoder().encode(vector["signed_text"]),
      );
    // The vector's own signature reads true against its text, so a pass below means the phone signed exactly that text.
    expect(await verifies(vector["signature_hex"]!)).toBe(true);
    expect(await verifies(headers["X-Armada-Signature"])).toBe(true);
  });
});

describe("a call a Mac refuses with no words", () => {
  // Fleet's phone filter once answered Refresh preview an empty 404, and the phone said the Mac was not answering.
  it("says the Mac turned it away, with the status, and not that it is not answering", async () => {
    const key = await crypto.subtle.importKey(
      "jwk",
      PRIVATE,
      {
        name: "ECDSA",
        namedCurve: "P-256",
      },
      false,
      [
        "sign",
      ],
    );
    const machine = {
      origin: "https://studio.example",
      name: "Studio",
      deviceId: "abc",
      key,
    };
    const fetched = vi.spyOn(globalThis, "fetch").mockResolvedValue(
      new Response("", {
        status: 404,
      }),
    );
    try {
      await expect(
        call(machine, "/api/fleet/build/change", {
          method: "POST",
          body: {},
        }),
      ).rejects.toThrow("Armada on Studio turned this away (404).");
    } finally {
      fetched.mockRestore();
    }
  });
});

describe("the SSE parser", () => {
  it("returns an event once its blank line arrives, across chunk boundaries", () => {
    const parser = new SseParser();
    expect(parser.feed('data: {"change":"ses')).toEqual([]);
    expect(parser.feed('sion"}\n')).toEqual([]);
    expect(parser.feed('\ndata: {"change":"resync"}\n\n')).toEqual([
      '{"change":"session"}',
      '{"change":"resync"}',
    ]);
  });

  it("joins multi-line data, ignores other fields and comments, and reads CRLF", () => {
    const parser = new SseParser();
    expect(parser.feed(": hello\r\nevent: x\r\ndata: a\r\ndata: b\r\n\r\n")).toEqual([
      "a\nb",
    ]);
  });
});

describe("the push key", () => {
  it("decodes base64url, without padding, to the bytes of the point", () => {
    expect(Array.from(bytesOf("BAH_-w"))).toEqual([
      4,
      1,
      255,
      251,
    ]);
  });
});

describe("codeFromInput", () => {
  const code = "0123456789abcdef0123456789abcdef";
  it("reads the code from a whole link", () => {
    expect(codeFromInput(`https://mac.example:7777/pair?code=${code}`)).toBe(code);
    expect(codeFromInput(`  https://mac.example/pair?code=${code}\n`)).toBe(code);
  });
  it("accepts a bare code", () => expect(codeFromInput(code)).toBe(code));
  it("refuses junk", () => {
    expect(codeFromInput("")).toBe("");
    expect(codeFromInput("hello")).toBe("");
    expect(codeFromInput("https://mac.example/pair?code=abc")).toBe("");
  });
});

describe("linkOf", () => {
  const code = "0123456789abcdef0123456789abcdef";
  it("takes the Mac from the link and this page's Mac for a bare code", () => {
    expect(
      linkOf(`https://laptop.tail0.ts.net/pair?code=${code}`, "https://studio.tail0.ts.net"),
    ).toEqual({
      origin: "https://laptop.tail0.ts.net",
      code,
    });
    expect(linkOf(code, "https://studio.tail0.ts.net")).toEqual({
      origin: "https://studio.tail0.ts.net",
      code,
    });
    expect(
      linkOf("https://laptop.tail0.ts.net/pair", "https://studio.tail0.ts.net"),
    ).toBeUndefined();
  });
  it("takes a Cloudflare tunnel's link as it takes any other Mac's", () =>
    expect(linkOf(`https://home.armada.codes/pair?code=${code}`, "")).toEqual({
      origin: "https://home.armada.codes",
      code,
    }));
  it("refuses a link that pairs two Macs", () =>
    expect(linkOf(`https://home.armada.codes/pair/mac?code=${code}`, "")).toBeUndefined());
});

describe("linkTrouble", () => {
  const code = "0123456789abcdef0123456789abcdef";
  it("says nothing while the box is empty or the link is usable", () => {
    expect(linkTrouble("")).toBe("");
    expect(linkTrouble(`https://home.armada.codes/pair?code=${code}`)).toBe("");
    expect(linkTrouble(code)).toBe("");
  });
  it("names what was pasted instead of a phone's pairing link", () => {
    expect(linkTrouble("https://home.armada.codes")).toMatch(/^That is the Mac's address/);
    expect(linkTrouble(`https://home.armada.codes/pair/mac?code=${code}`)).toMatch(
      /pairs two Macs/,
    );
    expect(linkTrouble("https://home.armada.codes/pair?code=0123")).toMatch(/cut short/);
    expect(linkTrouble("home.armada.codes")).toMatch(/^That is not a pairing link/);
  });
});

describe("routeOf", () => {
  it("reads a Job's Mac and id, and what it showed", () => {
    const mac = encodeURIComponent("https://studio.tail0.ts.net");
    expect(routeOf(`/jobs/${mac}/s1`)).toEqual({
      screen: "job",
      origin: "https://studio.tail0.ts.net",
      id: "s1",
    });
    expect(routeOf("/jobs/_/s1")).toEqual({
      screen: "job",
      origin: undefined,
      id: "s1",
    });
    expect(routeOf(`/jobs/${mac}/s1/file?path=%2Fa%2Fb.md`)).toEqual({
      screen: "file",
      origin: "https://studio.tail0.ts.net",
      id: "s1",
      path: "/a/b.md",
    });
    expect(routeOf(`/jobs/${mac}/s1/sketch?id=sketch%3AHome`)).toEqual({
      screen: "sketch",
      origin: "https://studio.tail0.ts.net",
      id: "s1",
      sketch: "sketch:Home",
    });
    expect(routeOf("/pair?code=abc")).toEqual({
      screen: "pair",
      code: "abc",
    });
    expect(routeOf(`/drafts/${mac}/d1`)).toEqual({
      screen: "draft",
      origin: "https://studio.tail0.ts.net",
      id: "d1",
    });
    expect(routeOf("/drafts/_/d1")).toEqual({
      screen: "draft",
      origin: "_",
      id: "d1",
    });
    expect(routeOf("/nowhere")).toEqual({
      screen: "home",
    });
  });
});

describe("a Job's artifacts screen", () => {
  const mac = encodeURIComponent("https://studio.tail0.ts.net");

  it("is the route /jobs/<Mac>/<id>/artifacts, for a Mac the push named", () => {
    expect(routeOf(`/jobs/${mac}/g7/artifacts`)).toEqual({
      screen: "artifacts",
      origin: "https://studio.tail0.ts.net",
      id: "g7",
    });
    // `_` is a push that did not say which Mac, which has no list to open.
    expect(routeOf("/jobs/_/g7/artifacts")).toEqual({
      screen: "job",
      origin: undefined,
      id: "g7",
    });
  });

  describe("openPathOf", () => {
    const origin = "https://studio.tail0.ts.net";
    const showed = artifactsJob(Date.now()).artifacts;
    const of = (id: string) => showed.find((one) => one.id === id)!;
    const at = (path: string) => `/jobs/${mac}/${ARTIFACTS_JOB}${path}`;

    it("opens a sketch on its sketch screen, and a page on its document", () => {
      expect(openPathOf(origin, ARTIFACTS_JOB, of("sketch:Slot lifecycle"))).toBe(
        at(`/sketch?id=${encodeURIComponent("sketch:Slot lifecycle")}`),
      );
      const table = "/Users/user/armada/.armada/documents/slot-colour-table.html";
      expect(openPathOf(origin, ARTIFACTS_JOB, of(table))).toBe(
        at(`/document?page=${encodeURIComponent(table)}`),
      );
    });

    it("opens a draft with no parts on the screen that reads it", () => {
      expect(openPathOf(origin, ARTIFACTS_JOB, of("draft:Slot pool description"))).toBe(
        at(`/artifact?id=${encodeURIComponent("draft:Slot pool description")}`),
      );
    });

    it("opens an artifact that holds parts on its artifact screen, whatever its form", () => {
      const grown = partsJob(Date.now()).artifacts.find((one) => one.id === STEP_BAR)!;
      expect(openPathOf(origin, PARTS_JOB, grown)).toBe(
        `/jobs/${mac}/${PARTS_JOB}/artifact?id=${encodeURIComponent(STEP_BAR)}`,
      );
      // A page that holds parts leaves the document screen, which reads one page only.
      const page = {
        ...of("/Users/user/armada/.armada/documents/colour-audit.html"),
        parts: grown.parts!,
      };
      expect(openPathOf(origin, ARTIFACTS_JOB, page)).toBe(
        at(`/artifact?id=${encodeURIComponent(page.id)}`),
      );
    });
  });
});

describe("homeOf", () => {
  const session = (id: string, extra: Partial<PhoneSession> = {}): PhoneSession => ({
    id,
    title: `Job ${id}`,
    repository: "armada",
    kind: "hosted",
    waiting: false,
    working: false,
    held: false,
    started_at: "2026-10-08T10:00:00Z",
    ...extra,
  });
  /** A Job another started. */
  const startedBy = (id: string): Partial<PhoneSession> => ({
    from: {
      id,
      title: `Job ${id}`,
    },
  });
  const mac = (origin: string, extra: Partial<Mac>): Mac => ({
    machine: {
      origin,
      name: origin.slice(8),
      deviceId: "d",
      key: {} as CryptoKey,
    },
    paired: true,
    needs: [],
    live: [],
    ...extra,
  });
  /** Each repository's lines as `mac/id`, one step of indent per starter above it. */
  const tree = (home: ReturnType<typeof homeOf>) =>
    home.repositories.map((one) => ({
      name: one.name,
      lines: one.lines.map(
        ({ item, depth }) => `${"  ".repeat(depth)}${item.mac.machine.name}/${item.session.id}`,
      ),
    }));

  it("lists every live Job once, in its project's standing order, each with the state its fields read as", () => {
    const { live } = everyState(Date.parse("2026-10-08T12:00:00Z"));
    const home = homeOf({
      macs: [
        mac("https://a", {
          live,
        }),
      ],
    });
    // The Gateway names Armada's Jobs under their project, which groups them in place of their repository.
    expect(home.repositories.map((one) => one.name)).toEqual([
      "Armada",
    ]);
    const lines = home.repositories[0]!.lines;
    // The two that ask him, with no mark, are Needs you and leave their project.
    expect(home.needs.map((one) => one.session.id)).toEqual([
      "x-stuck",
      "x-gave-up",
    ]);
    // Failed first, then working, then held and paused, then the draft.
    expect(lines.map((one) => one.item.session.id)).toEqual([
      "x-failing",
      "x-unstarted",
      "x-reading",
      "x-queue",
      "x-checks",
      "x-watch",
      "x-job",
      "x-limited",
      "x-restarting",
      "x-quit",
      "x-paused",
      "x-blank",
    ]);
    expect(lines).toHaveLength(live.length - home.needs.length);
    expect(lines.every((one) => one.depth === 0)).toBe(true);
    const state = (id: string) =>
      [
        ...lines.map((one) => one.item),
        ...home.needs,
      ].find((one) => one.session.id === id)!.state;
    expect(state("x-blank")).toBe("blank");
    expect(state("x-stuck")).toBe("stuck");
    expect(state("x-paused")).toBe("paused");
  });

  it("keeps Fleet's order, whatever order the Jobs started in", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          live: [
            session("z9", {
              started_at: "2026-10-08T09:00:00Z",
            }),
            session("a1", {
              started_at: "2026-10-08T11:00:00Z",
            }),
            session("m5", {
              started_at: "2026-10-08T10:00:00Z",
            }),
          ],
        }),
      ],
    });
    expect(tree(home)).toEqual([
      {
        name: "armada",
        lines: [
          "a/z9",
          "a/a1",
          "a/m5",
        ],
      },
    ]);
  });

  it("lists a Job another started right under its starter, and a grandchild one step deeper", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          live: [
            session("p1"),
            session("x1"),
            session("c1", startedBy("p1")),
            session("c3", startedBy("c1")),
            session("c2", startedBy("p1")),
          ],
        }),
      ],
    });
    expect(tree(home)).toEqual([
      {
        name: "armada",
        lines: [
          "a/p1",
          "  a/c1",
          "    a/c3",
          "  a/c2",
          "a/x1",
        ],
      },
    ]);
  });

  it("ends a starter's line at the last Job it started, and runs it on past a grandchild above that one", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          live: [
            session("p1"),
            session("c1", startedBy("p1")),
            session("c3", startedBy("c1")),
            session("c2", startedBy("p1")),
          ],
        }),
      ],
    });
    expect(
      home.repositories[0]!.lines.map(({ item, through, last }) => [
        item.session.id,
        through,
        last,
      ]),
    ).toEqual([
      [
        "p1",
        [],
        true,
      ],
      [
        "c1",
        [],
        false,
      ],
      [
        "c3",
        [
          true,
        ],
        true,
      ],
      [
        "c2",
        [],
        true,
      ],
    ]);
  });

  it("puts a Job under its starter even where Fleet listed it first", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          live: [
            session("c1", startedBy("p1")),
            session("p1"),
          ],
        }),
      ],
    });
    expect(tree(home)[0]!.lines).toEqual([
      "a/p1",
      "  a/c1",
    ]);
  });

  it("leaves a Job at depth 0 when its starter is not listed", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          live: [
            session("c1", startedBy("gone")),
            session("c3", startedBy("c1")),
          ],
        }),
      ],
    });
    expect(tree(home)[0]!.lines).toEqual([
      "a/c1",
      "  a/c3",
    ]);
    // It still says who started it, which is what the row's link mark names.
    expect(home.repositories[0]!.lines[0]!.item.session.from?.id).toBe("gone");
  });

  it("keeps each repository's Jobs together, in the order the repositories first appear", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          live: [
            session("s1", {
              repository: "store",
            }),
            session("a1"),
            session("s2", {
              repository: "store",
            }),
            session("n1", {
              repository: undefined,
            }),
          ],
        }),
      ],
    });
    expect(tree(home)).toEqual([
      {
        name: "store",
        lines: [
          "a/s1",
          "a/s2",
        ],
      },
      {
        name: "armada",
        lines: [
          "a/a1",
        ],
      },
      {
        name: "",
        lines: [
          "a/n1",
        ],
      },
    ]);
  });

  it("does not nest a Job under a starter in another repository", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          live: [
            session("p1"),
            session("c1", {
              ...startedBy("p1"),
              repository: "store",
            }),
          ],
        }),
      ],
    });
    expect(tree(home)).toEqual([
      {
        name: "armada",
        lines: [
          "a/p1",
        ],
      },
      {
        name: "store",
        lines: [
          "a/c1",
        ],
      },
    ]);
  });

  it("keeps one repository's name on two Macs apart: each Mac's Jobs nest under that Mac's starter", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          live: [
            session("p1"),
            session("c1", startedBy("p1")),
          ],
        }),
        mac("https://b", {
          live: [
            session("p1"),
            session("c2", startedBy("p1")),
          ],
        }),
      ],
    });
    expect(tree(home)).toEqual([
      {
        name: "armada",
        lines: [
          "a/p1",
          "  a/c1",
          "b/p1",
          "  b/c2",
        ],
      },
    ]);
  });

  it("leaves a Job at depth 0 when only another Mac lists its starter", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          live: [
            session("p1"),
          ],
        }),
        mac("https://b", {
          live: [
            session("c9", startedBy("p1")),
          ],
        }),
      ],
    });
    expect(tree(home)[0]!.lines).toEqual([
      "a/p1",
      "b/c9",
    ]);
  });

  it("leaves out an unpaired Mac's Jobs and lists it as troubled", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          live: [
            session("a1", {
              waiting: true,
              waiting_since: "2026-10-08T11:00:00Z",
            }),
          ],
        }),
        mac("https://b", {
          paired: false,
          live: [
            session("b1", {
              waiting: true,
            }),
          ],
        }),
      ],
    });
    expect(tree(home)).toEqual([]);
    expect(home.needs.map((one) => one.session.id)).toEqual([
      "a1",
    ]);
    expect(home.troubled.map((one) => one.machine.origin)).toEqual([
      "https://b",
    ]);
    expect(home.several).toBe(true);
  });

  it("lists a Mac that did not answer as troubled, and its Jobs still", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          error: "Not answering",
          live: [
            session("a1"),
          ],
        }),
      ],
    });
    expect(tree(home)[0]!.lines).toEqual([
      "a/a1",
    ]);
    expect(home.troubled.map((one) => one.machine.origin)).toEqual([
      "https://a",
    ]);
    expect(home.several).toBe(false);
  });

  it("lists a draft once, a Job waiting while it works as waiting, and an open Job with no turn running as idle, in standing order", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          needs: [
            session("d1", {
              held: true,
              waiting: true,
            }),
          ],
          live: [
            session("d1", {
              held: true,
              waiting: true,
            }),
            session("d2", {
              held: true,
            }),
            session("a1", {
              working: true,
              waiting: true,
            }),
            session("a2", {
              working: true,
            }),
            session("a3"),
          ],
        }),
      ],
    });
    expect(
      home.repositories[0]!.lines.map((one) => [
        one.item.session.id,
        one.item.state,
      ]),
    ).toEqual([
      [
        "a2",
        "working",
      ],
      [
        "d1",
        "draft",
      ],
      [
        "d2",
        "draft",
      ],
      [
        "a3",
        "idle",
      ],
    ]);
    expect(
      home.needs.map((one) => [
        one.session.id,
        one.state,
      ]),
    ).toEqual([
      [
        "a1",
        "waiting",
      ],
    ]);
  });

  const marked = (
    id: string,
    mark: NonNullable<PhoneSession["mark"]>,
    extra: Partial<PhoneSession> = {},
  ) =>
    session(id, {
      mark,
      ...extra,
    });
  const NEEDS = {
    state: "waiting",
    lamp: "needs",
    group: "needs",
  } as const;
  const READY = {
    state: "ready",
    lamp: "ready",
    group: "ready",
  } as const;
  const WORKING = {
    state: "working",
    lamp: "running",
    group: "working",
  } as const;

  it("lifts a Job marked Needs you and one marked Ready for you out of their project, each into its own group", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          live: [
            marked("n1", NEEDS, {
              waiting: true,
            }),
            marked("r1", READY),
            marked("w1", WORKING, {
              working: true,
            }),
            session("i1"),
          ],
        }),
      ],
    });
    expect(home.needs.map((one) => one.session.id)).toEqual([
      "n1",
    ]);
    expect(home.ready.map((one) => one.session.id)).toEqual([
      "r1",
    ]);
    expect(tree(home)).toEqual([
      {
        name: "armada",
        lines: [
          "a/w1",
          "a/i1",
        ],
      },
    ]);
  });

  it("files a Job that has a Needs you item under Needs you even where Ready for you work waits on it as well", () => {
    // Fleet's mark says Needs you for a Job owing both kinds; the list follows the mark.
    const home = homeOf({
      macs: [
        mac("https://a", {
          live: [
            marked("both", NEEDS, {
              waiting: true,
              owes: [
                "approve",
              ],
            }),
          ],
        }),
      ],
    });
    expect(home.needs.map((one) => one.session.id)).toEqual([
      "both",
    ]);
    expect(home.ready).toEqual([]);
  });

  it("lifts a waiting Job into Needs you when the Gateway sends no mark, and leaves a Job at rest in its project", () => {
    const home = homeOf({
      macs: [
        mac("https://a", {
          live: [
            session("old", {
              waiting: true,
            }),
            session("rest"),
          ],
        }),
      ],
    });
    expect(home.needs.map((one) => one.session.id)).toEqual([
      "old",
    ]);
    expect(home.ready).toEqual([]);
    expect(tree(home)).toEqual([
      {
        name: "armada",
        lines: [
          "a/rest",
        ],
      },
    ]);
  });

  it("says what he does for a row from what it owes: Answer, Run, Approve, Try, Walk or Read, and nothing where it is not told", () => {
    const item = (extra: Partial<PhoneSession>) => {
      const home = homeOf({
        macs: [
          mac("https://a", {
            live: [
              session("x", extra),
            ],
          }),
        ],
      });
      return [
        ...home.needs,
        ...home.ready,
        ...home.repositories.flatMap((one) => one.lines.map((line) => line.item)),
      ][0]!;
    };
    const needs = {
      mark: NEEDS,
      waiting: true,
    } satisfies Partial<PhoneSession>;
    const ready = {
      mark: READY,
    } satisfies Partial<PhoneSession>;
    expect(
      owesOf(
        item({
          ...needs,
          owes: [
            "answer",
            "run",
          ],
        }),
      ),
    ).toEqual([
      "answer",
      "run",
    ]);
    expect(
      owesOf(
        item({
          ...needs,
          owes: [
            "approve",
          ],
        }),
      ),
    ).toEqual([
      "approve",
    ]);
    for (const kind of [
      "try",
      "walk",
      "read",
    ] as const)
      expect(
        owesOf(
          item({
            ...ready,
            owes: [
              kind,
            ],
          }),
        ),
      ).toEqual([
        kind,
      ]);
    // The row's own ask tells Answer from Approve where the Gateway sent no kinds.
    const ask = {
      ask_id: "c",
      tool: "Bash",
      offers: [
        "allow_once",
        "refuse",
      ],
    } satisfies NonNullable<PhoneSession["ask"]>;
    expect(
      owesOf(
        item({
          ...needs,
          ask,
        }),
      ),
    ).toEqual([
      "approve",
    ]);
    expect(
      owesOf(
        item({
          ...needs,
          ask: {
            ...ask,
            offers: [],
            questions: [
              {
                question: "Which?",
                multi_select: false,
                options: [],
              },
            ],
          },
        }),
      ),
    ).toEqual([
      "answer",
    ]);
    // Not told: no chip, for either group, and none for a Job that is neither.
    expect(owesOf(item(needs))).toEqual([]);
    expect(owesOf(item(ready))).toEqual([]);
    expect(
      owesOf(
        item({
          mark: WORKING,
          working: true,
          owes: [
            "run",
          ],
        }),
      ),
    ).toEqual([]);
  });
});

describe("rowStateOf", () => {
  const session = (id: string, extra: Partial<PhoneSession>): PhoneSession => ({
    id,
    kind: "hosted",
    waiting: false,
    working: false,
    started_at: "2026-10-08T10:00:00Z",
    held: false,
    ...extra,
  });

  it("gives a row the state and the words its Job's header gives, in every state", () => {
    const { live, threads } = everyState(Date.parse("2026-10-08T12:00:00Z"));
    expect(live.length).toBeGreaterThan(0);
    for (const listed of live)
      expect(rowStateOf(listed), listed.id).toEqual(
        jobStateOf(sessionOfThread(threads[listed.id]!), () => true),
      );
  });

  it("reads a reply as idle, since the phone keeps no record of what he read", () => {
    expect(
      rowStateOf(
        session("r1", {
          standing: "replied",
        }),
      ).state,
    ).toBe("idle");
  });

  it("reads a Job Fleet has run out of ways to bring back as asking, and one it is still bringing back as waiting", () => {
    const stopped = (gave_up: boolean) =>
      rowStateOf(
        session("s1", {
          stopped: {
            reason: "process_gone",
            restart: "failed",
            gave_up,
          },
        }),
      ).state;
    expect(stopped(true)).toBe("stopped_asks");
    expect(stopped(false)).toBe("stopped");
  });
});

describe("the headers and the thread's width", () => {
  const css = readFileSync(new URL("./pocket.css", import.meta.url), "utf8");
  const depth = readFileSync(new URL("./kit/components/depth.css", import.meta.url), "utf8");
  const rule = (selector: string) => {
    const at = css.indexOf(`${selector} {`);
    expect(at).toBeGreaterThan(-1);
    return css.slice(at, css.indexOf("}", at));
  };
  it("clears the status bar past the look's band rule, whose :is() weighs four classes", () => {
    expect(depth).toContain(".pr-desc > .pr-what__head");
    const band = rule(':root[data-look="new"] .pk-app .deck-band');
    expect(band).toMatch(/padding-top:\s*env\(safe-area-inset-top\)/);
    expect(band).toMatch(
      /min-height:\s*calc\(var\(--h-title-bar\) \+ env\(safe-area-inset-top\)\)/,
    );
  });
  it("keeps a picture opened full screen within the screen, so a long take's title cannot push its close off it", () => {
    expect(rule(".pk-pictures")).toMatch(/grid-template-columns:\s*minmax\(0,\s*1fr\)/);
  });
  it("stops every column of the thread's end at the screen, so a long line cannot pan it", () => {
    for (const one of [
      ".pk-trailing",
      ".pk-ask",
      ".pk-card",
    ])
      expect(rule(one)).toMatch(/grid-template-columns:\s*minmax\(0,\s*1fr\)/);
  });
});

describe("the visible screen", () => {
  const root = () => {
    const props = new Map<string, string>();
    let keyboard = false;
    return {
      props,
      keyboard: () => keyboard,
      element: {
        style: {
          setProperty: (name: string, value: string) => void props.set(name, value),
        },
        toggleAttribute: (_name: string, on: boolean) => {
          keyboard = on;
        },
      } as unknown as HTMLElement,
    };
  };
  it("marks a keyboard when iOS shortens the layout's height with it", () => {
    const one = root();
    const view = {
      width: 402,
      height: 874,
      offsetTop: 0,
      scale: 1,
    };
    const follow = followScreen(view, one.element, () => undefined);
    follow();
    expect(one.keyboard()).toBe(false);
    view.height = 500;
    follow();
    expect(one.keyboard()).toBe(true);
    view.height = 874;
    follow();
    expect(one.keyboard()).toBe(false);
  });
  it("measures the screen again when it turns", () => {
    const one = root();
    const view = {
      width: 402,
      height: 874,
      offsetTop: 0,
      scale: 1,
    };
    const follow = followScreen(view, one.element, () => undefined);
    follow();
    view.width = 874;
    view.height = 402;
    follow();
    expect(one.keyboard()).toBe(false);
  });
  it("undoes a pan, and not a pinch zoom's", () => {
    const one = root();
    const view = {
      width: 402,
      height: 500,
      offsetTop: 0,
      scale: 1,
    };
    let unpanned = 0;
    const follow = followScreen(view, one.element, () => {
      unpanned += 1;
    });
    follow();
    expect(unpanned).toBe(0);
    view.offsetTop = 300;
    follow();
    expect(unpanned).toBe(1);
    view.scale = 2;
    follow();
    expect(unpanned).toBe(1);
  });
  it("takes the visual viewport's height and pan, and marks a keyboard", () => {
    const one = root();
    const view = {
      height: 500,
      offsetTop: 40,
      scale: 1,
    };
    fit(view, 844, one.element);
    expect(one.props.get("--pk-visible-height")).toBe(`${view.height}px`);
    expect(one.props.get("--pk-visible-top")).toBe(`${view.offsetTop}px`);
    expect(one.keyboard()).toBe(true);
  });
  it("marks no keyboard for a toolbar's height", () => {
    const one = root();
    fit(
      {
        height: 790,
        offsetTop: 0,
        scale: 1,
      },
      844,
      one.element,
    );
    expect(one.keyboard()).toBe(false);
  });
  it("leaves the app as it was through a pinch zoom", () => {
    const one = root();
    fit(
      {
        height: 300,
        offsetTop: 90,
        scale: 2,
      },
      844,
      one.element,
    );
    expect(one.props.size).toBe(0);
  });
});

describe("a Job's asks in its own order", () => {
  const ask = (id: string, order?: number, kind: "question" | "draft" | "build" = "question") => ({
    item: {
      id,
      text: id,
      since: "2026-11-26T00:00:00Z",
      source: "agent" as const,
      ...(order === undefined
        ? {}
        : {
            order,
          }),
    },
    kind,
  });
  const ids = (
    asks: readonly {
      item: {
        id: string;
      };
    }[],
  ) => asks.map((one) => one.item.id);
  it("sorts by the Job's order, 1 first, whatever order Fleet listed them in", () => {
    expect(
      ids(
        inAskOrder([
          ask("c", 3),
          ask("a", 1),
          ask("b", 2),
        ]),
      ),
    ).toEqual([
      "a",
      "b",
      "c",
    ]);
  });
  it("puts one with no place after the placed ones, in the order it came", () => {
    expect(
      ids(
        inAskOrder([
          ask("loose"),
          ask("second", 2),
          ask("zero", 0),
          ask("first", 1),
        ]),
      ),
    ).toEqual([
      "first",
      "second",
      "loose",
      "zero",
    ]);
  });
  it("keeps the list's own order where a Mac sends no places", () => {
    expect(
      ids(
        inAskOrder([
          ask("x"),
          ask("y"),
          ask("z"),
        ]),
      ),
    ).toEqual([
      "x",
      "y",
      "z",
    ]);
  });
  it("names the first as now, the next after it, and counts the rest", () => {
    const [first, ...rest] = inAskOrder([
      ask("draft", 2, "draft"),
      ask("question", 1),
      ask("build", 3, "build"),
      ask("more", 4),
    ]);
    expect(first!.item.id).toBe("question");
    expect(ids(rest)).toEqual([
      "draft",
      "build",
      "more",
    ]);
    expect(
      stepsOf([
        first!,
        ...rest,
      ]),
    ).toEqual({
      now: {
        kind: "question",
        words: "Answer",
      },
      next: {
        kind: "draft",
        words: "Approve a draft",
      },
      more: 2,
    });
    expect(stepsOf(rest.slice(1))).toEqual({
      now: {
        kind: "build",
        words: "Try the build",
      },
      next: {
        kind: "question",
        words: "Answer",
      },
      more: 0,
    });
    expect(stepsOf([])).toEqual({
      more: 0,
    });
  });
  it("names a question with options a pick", () => {
    const pick = ask("pick", 1);
    expect(
      stepsOf([
        {
          ...pick,
          item: {
            ...pick.item,
            options: [
              {
                label: "Amber",
              },
            ],
          },
        },
      ]).now?.words,
    ).toBe("Pick one");
  });
});

describe("what the owner is asked beside the thread", () => {
  const item = (source: WaitingItem["source"], more: Partial<WaitingItem> = {}): WaitingItem => ({
    id: source,
    text: source,
    since: "2026-11-03T00:00:00Z",
    source,
    ...more,
  });
  const session = (waitingFor: WaitingItem[]) =>
    ({
      waitingFor,
    }) as unknown as Parameters<typeof asksOf>[0];
  it("takes the agent's and Fleet's items with choices, and leaves another Job's to theirs", () => {
    const asked: WaitingItem["source"][] = [
      "agent",
      "delivery",
      "slot_choice",
      "task_done",
      "rule_act",
      "operator_suggestion",
      "watch_not_ours",
      "words_address",
    ];
    const left: WaitingItem["source"][] = [
      "sketch",
      "document",
      "draft",
      "walk",
      "first_message",
      "fleet_call",
    ];
    expect(
      asksOf(
        session(
          [
            ...asked,
            ...left,
          ].map((one) => item(one)),
        ),
      ).map((one) => one.source),
    ).toEqual(asked);
  });
  it("keeps a command for its Run card", () => {
    expect(
      asksOf(
        session([
          item("agent", {
            act: {
              kind: "run",
              target: "scripts/preview --restart",
            },
          }),
        ]),
      ),
    ).toEqual([]);
  });
  it("offers words only where Fleet takes them", () => {
    expect(
      (
        [
          "delivery",
          "slot_choice",
          "task_done",
          "rule_act",
        ] as const
      ).map((one) => takesWords(item(one))),
    ).toEqual([
      false,
      false,
      false,
      false,
    ]);
    expect(
      (
        [
          "agent",
          "watch_not_ours",
          "words_address",
        ] as const
      ).map((one) => takesWords(item(one))),
    ).toEqual([
      true,
      true,
      true,
    ]);
  });
  it("keeps each option's index on the wire, without an address's Other", () => {
    expect(
      choicesOf(
        item("words_address", {
          options: [
            {
              label: "a",
            },
            {
              label: "b",
            },
            {
              label: "Other",
            },
          ],
        }),
      ).map((one) => [
        one.label,
        one.choice,
      ]),
    ).toEqual([
      [
        "a",
        0,
      ],
      [
        "b",
        1,
      ],
    ]);
  });
  it("asks nothing while the slot it asked for is being made", () => {
    expect(
      choicesOf(
        item("slot_choice", {
          creating_since: "2026-11-03T00:00:00Z",
          options: [
            {
              label: "Wait for a slot",
            },
            {
              label: "Add a slot",
            },
          ],
        }),
      ),
    ).toEqual([]);
  });
});

describe("runsOf", () => {
  const thread = () =>
    fixtureMacs(Date.now(), {
      studio: "https://studio",
      laptop: "https://laptop",
    })["https://studio"]!.threads["r1"]!;
  const runs = (wire: ReturnType<typeof thread>) => runsOf(sessionOfThread(wire), wire);
  it("draws a command item as a card to run, with no ran mark before a run", () => {
    expect(runs(thread())).toMatchObject([
      {
        command: "scripts/preview --restart",
      },
    ]);
    expect(runs(thread())[0]!.ran).toBeUndefined();
  });
  it("marks it ran, with the exit code, once a newer ran row answers the same command", () => {
    const wire = thread();
    const at = new Date().toISOString();
    wire.rows.push({
      kind: "ran",
      id: "r1-ran",
      at,
      command: " scripts/preview --restart ",
      code: 2,
      tail: "",
    });
    expect(runs(wire)[0]!.ran).toEqual({
      code: 2,
    });
  });
  it("does not count a ran row older than the item, nor one for another command", () => {
    const wire = thread();
    wire.rows.push({
      kind: "ran",
      id: "r1-old",
      at: new Date(Date.now() - 3_600_000).toISOString(),
      command: "scripts/preview --restart",
      code: 0,
      tail: "",
    });
    wire.rows.push({
      kind: "ran",
      id: "r1-other",
      at: new Date().toISOString(),
      command: "ls",
      code: 0,
      tail: "",
    });
    expect(runs(wire)[0]!.ran).toBeUndefined();
  });
});

describe("the source folder", () => {
  // Vite tries `.ts` before `.tsx`, so on a Mac `./Pair` finds pair.ts and the build breaks.
  it("has no two files that differ only in case or extension", () => {
    const stems = readdirSync(new URL(".", import.meta.url)).map((name) =>
      name.replace(/\.[^.]+$/, "").toLowerCase(),
    );
    expect(stems.filter((stem, at) => stems.indexOf(stem) !== at)).toEqual([]);
  });
});

describe("the text fields", () => {
  // happy-dom does not compute imported CSS, so the stylesheet is read as text. iOS zooms into a focused field under 16 px.
  const css = readFileSync(new URL("./pocket.css", import.meta.url), "utf8");
  const tokens = readFileSync(
    new URL("../../../packages/tokens/tokens.css", import.meta.url),
    "utf8",
  );
  it("takes --text-touch-field, which is 16 px, on every field the phone types in", () => {
    expect(tokens).toMatch(/--text-touch-field:\s*16px/);
    const rule = /main\.pk-app\s*:is\(([^)]*)\)\s*\{([^}]*)\}/.exec(css);
    expect(rule?.[2]).toMatch(/font-size:\s*var\(--text-touch-field\)/);
    for (const field of [
      "textarea",
      "input",
      "select",
      '[contenteditable="true"]',
    ])
      expect(rule?.[1]).toContain(field);
  });
});

describe("a sketch's mock on the phone", () => {
  const studio = () =>
    fixtureMacs(Date.now(), {
      studio: "https://studio",
      laptop: "https://laptop",
    })["https://studio"]!;
  const HASH = "0123456789abcdef0123456789abcdef";

  it("takes the kept hash from the ledger's sketch, since the call in the thread is the agent's words", () => {
    const thread = studio().threads["a2"]!;
    expect(JSON.stringify(thread.rows)).not.toContain(HASH);
    const card = rowsOf(sessionOfThread(thread)).find((row) => row.kind === "sketch");
    expect(
      card?.kind === "sketch" && "nodes" in card.drawing
        ? card.drawing.nodes.find((node) => node.id === "card")?.kept
        : undefined,
    ).toBe(HASH);
  });

  it("reads the kept styles by hash from its Mac, and is told when the Mac holds none", () => {
    const mac = studio();
    const read = (hash: string) =>
      answer(mac, [], "GET", `/api/sessions/kept_styles?hash=${hash}`, "", true);
    const found = read(HASH);
    expect(found.status).toBe(200);
    expect(JSON.parse(found.body).sheets[0].path).toBe("apps/pocket/src/styles.css");
    expect(read("fedcba9876543210fedcba9876543210").status).toBe(404);
  });
});

describe("a Job handed on for context is one Job", () => {
  const threads = () =>
    fixtureMacs(Date.now(), {
      studio: "https://studio",
      laptop: "https://laptop",
    })["https://studio"]!.threads;

  it("lists the Job that took the place of a child, and not the child it replaced", () => {
    expect(linksOf(threads()["p1"]!).started).toEqual([
      {
        id: "c1",
        title: "Build the Draft screen",
      },
    ]);
  });

  it("reads the earlier Job's turns above its own, over a rule", () => {
    const all = threads();
    const ids = withEarlier(rowsOf(sessionOfThread(all["c1"]!)), all["c0"]).map((row) => row.id);
    expect(ids.slice(0, 4)).toEqual([
      "c0:c0-1",
      "c0:c0-2",
      "c0:c0-3",
      "divider-c0",
    ]);
    expect(ids).toContain("c1-2");
  });

  it("names the Job each side of the hand", () => {
    const all = threads();
    expect(handedOf(all["c1"]!.session, "replaces")).toBe("c0");
    expect(handedOf(all["c0"]!.session, "replaced_by")).toBe("c1");
    expect(handedOf(all["p1"]!.session, "replaces")).toBeUndefined();
  });
});

describe("what a Job waits on, on the phone", () => {
  const macs = () =>
    fixtureMacs(Date.now(), {
      studio: "https://studio",
      laptop: "https://laptop",
    });
  const wire = () => structuredClone(macs()["https://studio"]!.threads["f1"]!);
  const session = (thread = wire()) => sessionOfThread(thread);
  type Held = NonNullable<ReturnType<typeof wire>["session"]["attachments"]>[number];
  const attachment = (thread: ReturnType<typeof wire>, target: string): Held =>
    thread.session.attachments!.find((one) => one.target === target)!;
  /** How Fleet writes an answer to a page into its record: `settled` with the time. */
  const settle = (thread: ReturnType<typeof wire>, target: string) => {
    const detail = attachment(thread, target).detail!;
    detail["settled"] = "approved";
    detail["settled_at"] = new Date().toISOString();
  };
  const documents = (thread = wire()) =>
    rowsOf(session(thread)).flatMap((row) =>
      row.kind === "document"
        ? [
            row,
          ]
        : [],
    );
  const sketches = (thread = wire()) =>
    rowsOf(session(thread)).flatMap((row) =>
      row.kind === "sketch"
        ? [
            row,
          ]
        : [],
    );
  const waiting = (source: WaitingItem["source"]) =>
    session().waitingFor!.find((one) => one.source === source)!;

  describe("a document in the thread", () => {
    it("is a card for each page at its newest revision, waiting on him", () => {
      expect(documents()).toMatchObject([
        {
          title: "Slot pool",
          revision: 1,
          asked: true,
        },
        {
          title: "Phone reach",
          revision: 2,
          asked: true,
        },
      ]);
    });

    it("sits before the first row later than the time its revision was kept", () => {
      const ids = rowsOf(session()).map((row) => (row.kind === "document" ? row.title : row.id));
      expect(ids.indexOf("f1-3")).toBeLessThan(ids.indexOf("Slot pool"));
      expect(ids.indexOf("Slot pool")).toBeLessThan(ids.indexOf("f1-4"));
      expect(ids.indexOf("f1-4")).toBeLessThan(ids.indexOf("Phone reach"));
      expect(ids.indexOf("Phone reach")).toBeLessThan(ids.indexOf("f1-5"));
    });

    it("carries how he answered it", () => {
      const thread = wire();
      settle(thread, "/Users/user/armada/.armada/documents/slot-pool.html");
      const cards = documents(thread);
      expect(cards).toHaveLength(2);
      expect(cards[0]).toMatchObject({
        title: "Slot pool",
        settled: {
          how: "approved",
        },
      });
      expect(cards[1]!.settled).toBeUndefined();
    });

    it("answers with the revision the ledger holds, and an empty one for a page it never gave", () => {
      const held = session();
      const page = "/Users/user/armada/.armada/documents/phone-reach.html";
      expect(
        documentAnswerOf(held, page, {
          choice: 0,
        }),
      ).toEqual({
        session_id: "f1",
        document: `document:${page}`,
        revision: "2",
        how: "approved",
      });
      expect(
        documentAnswerOf(held, page, {
          text: "Cut the table.",
        }),
      ).toMatchObject({
        revision: "2",
        how: "sent_back",
        words: "Cut the table.",
      });
      expect(
        documentAnswerOf(held, "/nowhere.html", {
          choice: 0,
        }).revision,
      ).toBe("");
    });

    it("reads the newest revision to draw, and waits only while it is asked and not settled", () => {
      const page = "/Users/user/armada/.armada/documents/phone-reach.html";
      expect(documentOf(session(), page)).toMatchObject({
        title: "Phone reach",
        revision: 2,
        waits: true,
      });
      expect(documentOf(session(), page)!.revisions.at(-1)).toContain("phone-reach-r2");
      const thread = wire();
      settle(thread, page);
      expect(documentOf(session(thread), page)).toMatchObject({
        waits: false,
        settled: {
          how: "approved",
        },
      });
      expect(documentOf(session(), "/nowhere.html")).toBeUndefined();
    });
  });

  describe("a sketch's card", () => {
    it("holds that he was asked on the latest drawing only", () => {
      const thread = wire();
      thread.rows.push({
        kind: "tool",
        id: "f1-redraw",
        at: new Date().toISOString(),
        text: `show_sketch ${JSON.stringify({
          title: "Slot layout",
          scene: {
            nodes: [
              {
                id: "n0",
                kind: "box",
                x: 0,
                y: 0,
                body: "Redrawn",
              },
            ],
            edges: [],
          },
        })}`,
      });
      const layout = sketches(thread).filter((row) => row.title === "Slot layout");
      expect(layout).toHaveLength(2);
      expect(layout[0]!.replaced).toBe(true);
      expect(layout[0]!.asked).toBeUndefined();
      expect(layout[1]!.replaced).toBeUndefined();
      expect(layout[1]!.asked).toBe(true);
    });

    it("carries how he answered it", () => {
      const thread = wire();
      settle(thread, "sketch:Phone home");
      expect(sketches(thread).find((row) => row.title === "Phone home")).toMatchObject({
        asked: true,
        settled: {
          how: "approved",
        },
      });
    });

    it("answers with the drawing the ledger holds, and an empty one for a sketch it never gave", () => {
      expect(
        sketchAnswerOf(session(), "sketch:Phone home", {
          choice: 0,
        }),
      ).toEqual({
        session_id: "f1",
        sketch: "sketch:Phone home",
        drawn: "phone-home-1",
        how: "approved",
      });
      expect(
        sketchAnswerOf(session(), "sketch:Phone home", {
          text: "Wider.",
        }),
      ).toMatchObject({
        drawn: "phone-home-1",
        how: "sent_back",
        words: "Wider.",
      });
      expect(
        sketchAnswerOf(session(), "No such sketch", {
          choice: 0,
        }).drawn,
      ).toBe("");
    });
  });

  describe("an answer to a page", () => {
    const machine = {
      origin: "https://studio",
      name: "studio",
    } as unknown as Parameters<typeof attemptPage>[1];
    const refused = (status: number, body: string) => async () => {
      throw new Refused(status, body);
    };
    const fleet = (status: number, code: string, message = "Fleet's own words") =>
      refused(
        status,
        JSON.stringify({
          code,
          message,
        }),
      );

    it("is null once Fleet takes it", async () => {
      const reread = vi.fn();
      expect(await attemptPage(async () => undefined, machine, reread)).toBeNull();
      expect(reread).not.toHaveBeenCalled();
    });

    it.each([
      [
        "fleet.sketch_redrawn",
        "The Job drew this again. The new drawing is shown.",
      ],
      [
        "fleet.document_revised",
        "The Job revised this page. The new revision is shown.",
      ],
    ])("reads the Job again and says it changed on a 409 %s", async (code, says) => {
      const reread = vi.fn();
      expect(await attemptPage(fleet(409, code), machine, reread)).toBe(says);
      expect(reread).toHaveBeenCalledTimes(1);
    });

    it.each([
      [
        422,
        "fleet.sketch_answer_empty",
      ],
      [
        409,
        "fleet.sketch_not_open",
      ],
      [
        422,
        "fleet.document_not_open",
      ],
    ])("shows Fleet's message, and reads nothing again, on a %s %s", async (status, code) => {
      const reread = vi.fn();
      expect(await attemptPage(fleet(status, code), machine, reread)).toBe("Fleet's own words");
      expect(reread).not.toHaveBeenCalled();
    });

    it("keeps the Gateway's own 409, which has no code, a plain refusal", async () => {
      const reread = vi.fn();
      expect(
        await attemptPage(refused(409, "This Job is not on its start card."), machine, reread),
      ).toBe("This Job is not on its start card.");
      expect(reread).not.toHaveBeenCalled();
    });

    it("says the Mac did not answer when nothing was refused", async () => {
      expect(
        await attemptPage(
          async () => {
            throw new TypeError("Failed to fetch");
          },
          machine,
          vi.fn(),
        ),
      ).toContain("studio");
    });
  });

  describe("draftsOf", () => {
    it("draws a workflow change where the item is held, and marks it proposed since it has two options", () => {
      expect(draftsOf(session())).toMatchObject([
        {
          id: "f1-10",
          title: "Check before every walk",
          proposed: true,
        },
      ]);
    });

    it("draws none off the row alone, once the item is gone", () => {
      const held = session();
      expect(
        draftsOf({
          ...held,
          waitingFor: held.waitingFor!.filter((one) => one.id !== "draft:f1-10"),
        }),
      ).toEqual([]);
      expect(held.rows.some((row) => row.kind === "draft" && row.id === "f1-10")).toBe(true);
    });

    it("does not mark one proposed whose item has a single option", () => {
      const held = session();
      const [open] = draftsOf({
        ...held,
        waitingFor: held.waitingFor!.map((one) =>
          one.id === "draft:f1-10"
            ? {
                ...one,
                options: [
                  {
                    label: "Approve",
                  },
                ],
              }
            : one,
        ),
      });
      expect(open).toBeDefined();
      expect(open!.proposed).toBeUndefined();
    });

    it("leaves an ordinary draft unmarked, so it has no Dismiss", () => {
      const b3 = sessionOfThread(macs()["https://laptop"]!.threads["b3"]!);
      const open = draftsOf(b3);
      expect(open).toHaveLength(1);
      expect(open[0]!.proposed).toBeUndefined();
    });

    it("draws none for a dead Job", () => {
      expect(
        draftsOf({
          ...session(),
          dead: {},
        } as unknown as Parameters<typeof draftsOf>[0]),
      ).toEqual([]);
    });
  });

  describe("pressesOf", () => {
    it("opens the Job a held child's act names, and offers no dismiss", () => {
      const press = pressesOf(session()).find((one) => one.item.source === "held_child")!;
      expect(press.opens).toBe("d1");
      expect(press.dismissible).toBe(false);
    });

    it("dismisses a Fleet call", () => {
      const press = pressesOf(session()).find((one) => one.item.source === "fleet_call")!;
      expect(press.dismissible).toBe(true);
    });

    it("takes nothing else, and nothing from a dead Job", () => {
      expect(pressesOf(session()).map((one) => one.item.source)).toEqual([
        "held_child",
        "fleet_call",
      ]);
      expect(
        pressesOf({
          ...session(),
          dead: {},
        } as unknown as Parameters<typeof pressesOf>[0]),
      ).toEqual([]);
    });
  });

  describe("onMacOf", () => {
    it("takes each open walk and each question in one, and says to open them on the Mac", () => {
      expect(onMacOf(session()).map((one) => one.source)).toEqual([
        "walk",
        "window_ask",
      ]);
      expect(OPEN_ON_MAC).toBe("Open on your Mac");
    });

    it("takes none from a dead Job", () => {
      expect(
        onMacOf({
          ...session(),
          dead: {},
        } as unknown as Parameters<typeof onMacOf>[0]),
      ).toEqual([]);
    });

    it("keeps the question in a walk out of what is answered beside the thread", () => {
      expect(asksOf(session()).map((one) => one.source)).not.toContain("window_ask");
    });
  });

  describe("a browser's question", () => {
    it("is answered beside the thread by its choices alone", () => {
      const ask = waiting("browser_ask");
      expect(asksOf(session()).map((one) => one.source)).toContain("browser_ask");
      expect(takesWords(ask)).toBe(false);
      expect(
        choicesOf(ask).map((one) => [
          one.label,
          one.choice,
        ]),
      ).toEqual([
        [
          "Allow",
          0,
        ],
        [
          "Block",
          1,
        ],
      ]);
    });
  });

  describe("routeOf", () => {
    it("reads a document's page under a Job", () => {
      expect(
        routeOf(
          `/jobs/${encodeURIComponent("https://studio.tail0.ts.net")}/f1/document?page=${encodeURIComponent("/a/b.html")}`,
        ),
      ).toEqual({
        screen: "document",
        origin: "https://studio.tail0.ts.net",
        id: "f1",
        page: "/a/b.html",
      });
    });
  });
});

describe("approvalOf", () => {
  const wire = () =>
    structuredClone(
      fixtureMacs(Date.now(), {
        studio: "https://studio",
        laptop: "https://laptop",
      })["https://laptop"]!.threads["b1"]!,
    );
  const card = (thread = wire()) => approvalOf(sessionOfThread(thread), () => undefined);

  it("gives the plan card the summary, and each group's gives, paths, landing and tasks' words", () => {
    expect(card()).toMatchObject({
      version: 1,
      summary: wire().session.plan!.summary,
      approved: false,
      taskText: true,
      groups: [
        {
          id: "g1",
          agent: "rust",
          title: "Rename in the crate",
          gives: "The crate and its tests say slot",
          paths: [
            "crates/pool",
          ],
          landsIn: {
            label: "PR 1",
          },
          tasks: [
            {
              id: "t1",
              text: "Rename Pool to Slots",
            },
            {
              id: "t2",
              text: "Rename the tests",
            },
          ],
        },
        {
          id: "g2",
          agent: "bridge-engineer",
          title: "Rename in Bridge",
          gives: "Every screen says slot where it said pool",
          paths: [
            "apps/desktop/src",
          ],
          landsIn: {
            label: "PR 1",
          },
          tasks: [
            {
              id: "t3",
              text: "Rename the labels and tooltips",
            },
            {
              id: "t4",
              text: "Walk the Slots page",
            },
          ],
        },
        {
          id: "g3",
          agent: "docs-writer",
          title: "Rename in the docs",
          gives: "The docs say slot, with the old word named once",
          paths: [
            "docs/concepts",
          ],
          landsIn: {
            label: "PR 2",
          },
          tasks: [
            {
              id: "t5",
              text: "Rename the concept page",
            },
          ],
        },
      ],
    });
  });

  it("marks the group that goes to a Job of its own, and no other", () => {
    const groups = card()!.groups;
    expect(groups.map((one) => one.ownJob === true)).toEqual([
      false,
      false,
      true,
    ]);
    expect(groups[0]).not.toHaveProperty("ownJob");
  });

  it("leaves out a summary or a gives the plan does not have", () => {
    const thread = wire();
    thread.session.plan!.summary = "";
    delete thread.session.plan!.groups[0]!.gives;
    const bare = card(thread)!;
    expect(bare).not.toHaveProperty("summary");
    expect(bare.groups[0]).not.toHaveProperty("gives");
    expect(bare.groups[1]!.gives).toBe("Every screen says slot where it said pool");
  });

  it("says the Job opens pull requests where its delivery opens or lands one", () => {
    const delivered = (delivery: "open_pr" | "auto_land" | "keep_local") => {
      const thread = wire();
      thread.session.started = {
        delivery,
      };
      return card(thread)!;
    };
    expect(delivered("open_pr").opensPullRequests).toBe(true);
    expect(delivered("auto_land").opensPullRequests).toBe(true);
    expect(delivered("keep_local")).not.toHaveProperty("opensPullRequests");
    expect(card()).not.toHaveProperty("opensPullRequests");
  });

  it("approves through the handler it was given", () => {
    const onApprove = vi.fn();
    approvalOf(sessionOfThread(wire()), onApprove)!.onApprove();
    expect(onApprove).toHaveBeenCalledTimes(1);
  });
});

describe("withNewest", () => {
  const { session, rows } = fixtureMacs(Date.now(), {
    studio: "https://studio",
    laptop: "https://laptop",
  })["https://laptop"]!.threads["b4"]!;
  /** Rows `from` to `to` of the long Job, as one read of them: `older` where rows stand before them. */
  const read = (from: number, to: number, older?: true) => ({
    session,
    rows: rows.slice(from, to),
    ...(older === undefined
      ? {}
      : {
          older,
        }),
  });
  const ids = (from: number, to: number) => rows.slice(from, to).map((one) => one.id);
  type Message = Extract<
    SessionRow,
    {
      kind: "message";
    }
  >;

  it("is the newest rows alone where none are held, and says whether older ones stand before them", () => {
    const first = withNewest(undefined, read(250, 450, true));
    expect(first.thread.rows.map((one) => one.id)).toEqual(ids(250, 450));
    expect(first.older).toBe(true);
    expect(withNewest(undefined, read(0, 450)).older).toBe(false);
  });

  it("lays the newest rows over those held: a replaced row takes its new content, the older rows held stay", () => {
    const held = read(50, 450, true);
    const settled = {
      ...(rows[300] as Message),
      text: "Settled.",
    };
    const newest = {
      session: {
        ...session,
        title: "Renamed",
      },
      rows: [
        ...rows.slice(250, 300),
        settled,
        ...rows.slice(301, 450),
      ],
    };
    const laid = withNewest(held, newest);
    expect(laid.thread.rows.map((one) => one.id)).toEqual(ids(50, 450));
    expect((laid.thread.rows[250] as Message).text).toBe("Settled.");
    expect((rows[300] as Message).text).not.toBe("Settled.");
    expect(laid.thread.rows[0]).toBe(held.rows[0]);
    expect(laid.thread.session.title).toBe("Renamed");
    expect(laid.older).toBe(true);
  });

  it("keeps older false once the rows held reach the Job's first", () => {
    const laid = withNewest(read(0, 450), read(250, 450));
    expect(laid.thread.rows.map((one) => one.id)).toEqual(ids(0, 450));
    expect(laid.older).toBe(false);
  });

  it("takes in the rows that arrived since", () => {
    const laid = withNewest(read(250, 440, true), read(250, 450, true));
    expect(laid.thread.rows.map((one) => one.id)).toEqual(ids(250, 450));
    expect(laid.older).toBe(true);
  });

  it("is the newest rows alone where they no longer reach the rows held", () => {
    const laid = withNewest(read(0, 100), read(250, 450, true));
    expect(laid.thread.rows.map((one) => one.id)).toEqual(ids(250, 450));
    expect(laid.older).toBe(true);
  });
});

describe("waiting for Confirm on the Mac", () => {
  const waiting = async (status: number) => {
    const key = await crypto.subtle.generateKey(
      {
        name: "ECDSA",
        namedCurve: "P-256",
      },
      false,
      [
        "sign",
      ],
    );
    vi.stubGlobal(
      "fetch",
      async () =>
        new Response("", {
          status,
        }),
    );
    try {
      return await waitForConfirm(
        {
          origin: "https://studio.example.com",
          name: "",
          deviceId: "d1",
          key: key.privateKey,
        },
        1,
        20,
      );
    } finally {
      vi.unstubAllGlobals();
    }
  };

  it("reads a 403 as the owner's Decline, and a 200 as paired", async () => {
    expect(await waiting(403)).toBe("declined");
    expect(await waiting(200)).toBe("paired");
  });

  it("lapses while the Mac keeps answering 401", async () => {
    expect(await waiting(401)).toBe("lapsed");
  });
});

describe("jobTags", () => {
  const live = (id: string, title: string): PhoneSession => ({
    id,
    title,
    repository: "armada",
    kind: "hosted",
    waiting: false,
    working: false,
    held: false,
    started_at: "2026-10-08T10:00:00Z",
  });

  it("offers a Job once where the list holds its id twice", () => {
    const tags = jobTags(
      [
        live("m1", "Draw shown pictures in the thread"),
        live("a1", "Trim the Drone pool"),
        live("m1", "Pick the retry budget for pushes"),
      ],
      "a2",
    );
    expect(tags.map((one) => one.id)).toEqual([
      "m1",
      "a1",
    ]);
    expect(tags[0]!.title).toBe("Draw shown pictures in the thread");
  });
});
