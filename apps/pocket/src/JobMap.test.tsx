// @vitest-environment happy-dom
// The Now band of a Job's map card: the number of Jobs below it that run at once, with the two squares that set it.

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { childMap, phoneMap } from "./fixture/jobMap";
import type { Machine } from "./machines";
import type { JobMap } from "./wire";

(
  globalThis as {
    IS_REACT_ACT_ENVIRONMENT?: boolean;
  }
).IS_REACT_ACT_ENVIRONMENT = true;

const NOW = Date.parse("2026-11-30T12:00:00Z");

const client = vi.hoisted(() => ({
  maps: {} as Record<string, unknown>,
  posts: [] as {
    path: string;
    body: unknown;
  }[],
  refuse: undefined as string | undefined,
}));

vi.mock("./client", async (original) => ({
  ...(await original<typeof import("./client")>()),
  getJson: async (_machine: Machine, path: string) =>
    client.maps[new URL(path, "https://mac").searchParams.get("session_id") ?? ""],
  call: async (
    _machine: Machine,
    path: string,
    init: {
      body?: unknown;
    } = {},
  ) => {
    client.posts.push({
      path,
      body: init.body,
    });
    if (client.refuse !== undefined) {
      const { Refused } = await import("./client");
      throw new Refused(409, client.refuse);
    }
    return new Response("{}");
  },
}));

const machine = {
  origin: "https://mac",
  name: "Studio",
  deviceId: "phone",
  key: undefined as unknown as CryptoKey,
} satisfies Machine;

let root: Root | undefined;
let host: HTMLElement;

async function draw(map: JobMap, as: "own" | "family") {
  client.maps = {
    [map.session_id]: map,
  };
  localStorage.setItem(`pocket:${machine.origin}:${as === "own" ? "p1" : "c1:from"}:map`, "open");
  const { JobMapLine, JobStarterLine } = await import("./JobMap");
  host = document.createElement("div");
  document.body.replaceChildren(host);
  await act(async () => {
    root = createRoot(host);
    root.render(
      as === "own" ? (
        <JobMapLine machine={machine} id="p1" title="Pocket" openJob={() => undefined} />
      ) : (
        <JobStarterLine
          machine={machine}
          id="c1"
          from={{
            id: "p1",
            title: "Pocket",
          }}
          openJob={() => undefined}
        />
      ),
    );
  });
}

const button = (name: string) =>
  host.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`);
const number = () => host.querySelector('[role="status"]')?.textContent;
const press = (name: string) =>
  act(async () => {
    button(name)?.click();
  });
const sent = () =>
  client.posts.map(
    (one) =>
      (
        one.body as {
          places: number;
        }
      ).places,
  );

beforeEach(() => {
  vi.resetModules();
  vi.useFakeTimers({
    now: NOW,
    toFake: [
      "Date",
    ],
  });
  client.posts = [];
  client.refuse = undefined;
  localStorage.clear();
});

afterEach(async () => {
  await act(async () => root?.unmount());
  root = undefined;
  vi.useRealTimers();
});

describe("the places stepper in the Now band", () => {
  it("sends the number one up or one down and shows it at once", async () => {
    await draw(
      {
        ...phoneMap(NOW),
        places: 4,
      },
      "own",
    );
    expect(number()).toBe("4 at a time");
    await press("More at once");
    expect(client.posts[0]).toEqual({
      path: "/api/sessions/change_places",
      body: {
        session_id: "p1",
        places: 5,
      },
    });
    expect(number()).toBe("5 at a time");
    await press("Fewer at once");
    await press("Fewer at once");
    expect(sent()).toEqual([
      5,
      4,
      3,
    ]);
    expect(number()).toBe("3 at a time");
  });

  it("is a real button for each press, and the band keeps its name", async () => {
    await draw(
      {
        ...phoneMap(NOW),
        places: 4,
      },
      "own",
    );
    expect(button("Fewer at once")?.type).toBe("button");
    expect(
      host.querySelector('section[aria-label="Now · 4 at a time"] .pk-map__band-head')?.textContent,
    ).toBe("Now ·4 at a time");
  });

  it("stops at 1 and at 8 and sends nothing past them", async () => {
    await draw(
      {
        ...phoneMap(NOW),
        places: 1,
      },
      "own",
    );
    expect(button("Fewer at once")?.getAttribute("aria-disabled")).toBe("true");
    expect(button("More at once")?.getAttribute("aria-disabled")).toBe("false");
    await press("Fewer at once");
    expect(client.posts).toEqual([]);

    await draw(
      {
        ...phoneMap(NOW),
        places: 8,
      },
      "own",
    );
    expect(button("More at once")?.getAttribute("aria-disabled")).toBe("true");
    expect(button("Fewer at once")?.getAttribute("aria-disabled")).toBe("false");
    await press("More at once");
    expect(client.posts).toEqual([]);
  });

  it("puts the number back and says why when Fleet refuses", async () => {
    client.refuse = "Jobs run from 1 to 8 at a time.";
    await draw(
      {
        ...phoneMap(NOW),
        places: 4,
      },
      "own",
    );
    await press("More at once");
    expect(number()).toBe("4 at a time");
    expect(host.textContent).toContain("Jobs run from 1 to 8 at a time.");
  });

  it("draws no stepper on the card of the Job that started this one", async () => {
    await draw(
      {
        ...phoneMap(NOW),
        places: 4,
      },
      "family",
    );
    expect(
      host.querySelector('section[aria-label="Now · 4 at a time"] .pk-map__band-head')?.textContent,
    ).toBe("Now ·4 at a time");
    expect(button("Fewer at once")).toBeNull();
    expect(button("More at once")).toBeNull();
    expect(host.querySelector('[role="status"]')).toBeNull();
  });
});

const family = {
  id: "p1",
  title: "Pocket",
};

/** The tree card: Pocket's map with the Job `c1` boxed in it, and `c1`'s own map. */
async function drawTree(keep: "open" | "closed" = "open") {
  client.maps = {
    p1: phoneMap(NOW),
    c1: childMap(NOW),
  };
  localStorage.setItem(`pocket:${machine.origin}:c1:from:map`, keep);
  const { JobFamilyLine } = await import("./JobMap");
  host = document.createElement("div");
  document.body.replaceChildren(host);
  await act(async () => {
    root = createRoot(host);
    root.render(
      <JobFamilyLine
        machine={machine}
        id="c1"
        title="Build the Draft screen"
        from={family}
        openJob={() => undefined}
      />,
    );
  });
}

describe("one family card for a Job that was started and started Jobs", () => {
  it("is one card, not two, with the path in its head", async () => {
    await drawTree();
    expect(host.querySelectorAll(".pk-map")).toHaveLength(1);
    expect(host.querySelector(".pk-map__path")?.textContent).toBe("PocketBuild the Draft screen");
    expect(host.querySelector(".pk-map__card")?.getAttribute("data-tree")).toBe("true");
    expect(button("Started by Pocket, and the Jobs it started")).not.toBeNull();
  });

  it("keeps the two cards where it started none, and the one family card where nothing started it", async () => {
    client.maps = {
      p1: phoneMap(NOW),
      c1: {
        ...childMap(NOW),
        nodes: [],
      },
    };
    localStorage.setItem(`pocket:${machine.origin}:c1:from:map`, "open");
    const { JobFamilyLine } = await import("./JobMap");
    host = document.createElement("div");
    document.body.replaceChildren(host);
    await act(async () => {
      root = createRoot(host);
      root.render(
        <JobFamilyLine
          machine={machine}
          id="c1"
          title="Build"
          from={family}
          openJob={() => undefined}
        />,
      );
    });
    expect(host.querySelectorAll(".pk-map")).toHaveLength(1);
    expect(host.querySelector(".pk-map__path")).toBeNull();
    expect(host.querySelector(".pk-map__by")?.textContent).toBe("Started by");
    expect(host.querySelector(".pk-map__card")?.hasAttribute("data-tree")).toBe(false);
  });

  it("draws this Job's box first in its band, spanning, with the chip", async () => {
    await drawTree();
    const boxes = [
      ...host.querySelectorAll<HTMLElement>('section[aria-label^="Now"] .pk-map__box'),
    ];
    expect(boxes[0]?.getAttribute("data-node")).toBe("c1");
    expect(boxes[0]?.hasAttribute("data-family")).toBe(true);
    expect(boxes[0]?.querySelector(".pk-map__me")?.textContent).toBe("This Job");
    expect(boxes.filter((one) => one.hasAttribute("data-family"))).toHaveLength(1);
  });

  it("draws its own Jobs inside its box, not in the starter's bands", async () => {
    await drawTree();
    const box = host.querySelector('.pk-map__box[data-node="c1"]')!;
    const titles = [
      ...box.querySelectorAll(".pk-map__own-title"),
    ].map((one) => one.textContent);
    expect(titles).toEqual([
      "Measure on a phone",
      "Cut the sheet's shadows",
      "Check the keyboard on a phone",
      "Draft screen copy",
      "Send button states",
      "Discard confirmation",
      "Wire the Draft types",
      "Spike the keyboard",
    ]);
    expect(
      box.querySelector('section[aria-label^="Jobs it started"] .pk-map__band-name')?.textContent,
    ).toBe("Jobs it started ·");
    // Nothing of its own stands in the starter's grid outside the box.
    expect(host.querySelectorAll(".pk-map__own-row")).toHaveLength(8);
    expect(host.querySelector('.pk-map__inside[data-node="c3"]')).toBeNull();
  });

  it("posts the number for this Job from the stepper in its box", async () => {
    await drawTree();
    expect(number()).toBe("2 at a time");
    await press("More at once");
    expect(client.posts).toEqual([
      {
        path: "/api/sessions/change_places",
        body: {
          session_id: "c1",
          places: 3,
        },
      },
    ]);
    expect(number()).toBe("3 at a time");
    // The starter's own band has no stepper: only the one in the box.
    expect(host.querySelectorAll('[role="status"]')).toHaveLength(1);
  });

  it("leaves its own Jobs and its own box undimmed by the mark that dims the rest", async () => {
    await drawTree();
    expect(host.querySelector('.pk-map__box[data-node="c4"]')?.hasAttribute("data-self")).toBe(
      false,
    );
    expect(host.querySelector('.pk-map__box[data-node="c1"]')?.hasAttribute("data-self")).toBe(
      true,
    );
    expect(host.querySelector(".pk-map__own-row")?.closest(".pk-map__row")).toBeNull();
  });
});

describe("the question on the folded line", () => {
  // happy-dom lays nothing out: stand in for a line where the name is cut short while `clipped` says so.
  const sized = (name: "scrollWidth" | "clientWidth", of: (line: Element) => number) => {
    for (
      let at = Object.getPrototypeOf(document.createElement("div"));
      at !== null;
      at = Object.getPrototypeOf(at)
    ) {
      if (!Object.getOwnPropertyDescriptor(at, name)) continue;
      vi.spyOn(at, name, "get").mockImplementation(function (this: Element) {
        return of(this);
      });
      return;
    }
    throw new Error(`no ${name} to stand in for`);
  };
  const layout = (clipped: () => boolean) => {
    sized("scrollWidth", () => 200);
    sized("clientWidth", (line) =>
      line.classList.contains("pk-map__heading") && clipped() ? 100 : 200,
    );
  };
  const drawStarter = async () => {
    client.maps = {
      p1: phoneMap(NOW),
    };
    localStorage.setItem(`pocket:${machine.origin}:c2:from:map`, "closed");
    const { JobStarterLine } = await import("./JobMap");
    host = document.createElement("div");
    document.body.replaceChildren(host);
    await act(async () => {
      root = createRoot(host);
      root.render(
        <JobStarterLine machine={machine} id="c2" from={family} openJob={() => undefined} />,
      );
    });
  };

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("is drawn whole where the name has room", async () => {
    layout(() => false);
    await drawStarter();
    expect(host.querySelector(".pk-map__asks")?.textContent).toBe("Environments asks you");
    expect(host.querySelector(".pk-map__by")).not.toBeNull();
  });

  it("drops out, and Started by after it, where the name would be cut short, and the name stays complete", async () => {
    layout(() => host.querySelector(".pk-map__asks, .pk-map__by") !== null);
    await drawStarter();
    expect(host.querySelector(".pk-map__asks")).toBeNull();
    expect(host.querySelector(".pk-map__by")).toBeNull();
    expect(button("Started by Pocket, Environments asks you")).not.toBeNull();
  });

  it("drops only the question where Started by still leaves the name its room", async () => {
    layout(() => host.querySelector(".pk-map__asks") !== null);
    await drawStarter();
    expect(host.querySelector(".pk-map__asks")).toBeNull();
    expect(host.querySelector(".pk-map__by")?.textContent).toBe("Started by");
  });
});
