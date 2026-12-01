// @vitest-environment happy-dom
// Fleet's own asks in To review: a row is drawn with its why and its options, a press posts the row's id and the index of
// the option, a refusal is said on the row, and a pick that started a Job offers to open it.

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { Refused, call } from "./client";
import { FleetAskRow } from "./FleetAskRow";
import type { Mac } from "./fleet";
import { go } from "./router";
import { fleetOf, type FleetEntry } from "./reviewList";
import type { FleetAsk, ToReview } from "./wire";

vi.mock("./client", async (real) => ({
  ...(await real<typeof import("./client")>()),
  call: vi.fn(),
  getJson: vi.fn(async () => ({
    groups: [],
  })),
}));
vi.mock("./fleet", async (real) => ({
  ...(await real<typeof import("./fleet")>()),
  loadLists: vi.fn(async () => {}),
}));
vi.mock("./router", async (real) => ({
  ...(await real<typeof import("./router")>()),
  go: vi.fn(),
}));

(
  globalThis as {
    IS_REACT_ACT_ENVIRONMENT?: boolean;
  }
).IS_REACT_ACT_ENVIRONMENT = true;

const mac = {
  machine: {
    origin: "https://studio.tail0.ts.net",
    name: "Studio",
    deviceId: "phone",
  },
  paired: true,
  needs: [],
  live: [],
} as unknown as Mac;

const asking = (
  kind: FleetAsk["kind"],
  id: string,
  text: string,
  options: string[],
  since = "2026-12-01T10:00:00Z",
): FleetAsk => ({
  kind,
  row: {
    id,
    source: "fleet_ask",
    text,
    since,
    glyph: {
      kind: "question",
      said: text,
    },
    act: {
      kind: "answer",
      options: options.map((label) => ({
        label,
      })),
      other: false,
    },
    dismiss: "none",
  },
  why: "Disk has 12 GB free, under the 20 GB hold.",
  manifest: "armada",
});

const disk = asking("short_disk", "disk:armada", "The disk is short", [
  "Drop them",
  "Leave them",
]);
const red = asking("red_main", "red:armada:3f9c1d2", "Main is red", [
  "Start a fix",
]);

let host: HTMLElement;
let root: Root;

beforeEach(() => {
  host = document.createElement("div");
  document.body.replaceChildren(host);
  vi.mocked(call).mockReset();
  vi.mocked(go).mockReset();
});
afterEach(() => {
  act(() => root.unmount());
});

const draw = async (entry: FleetEntry) => {
  await act(async () => {
    root = createRoot(host);
    root.render(
      <ul>
        <FleetAskRow entry={entry} several={false} />
      </ul>,
    );
  });
};
const press = async (label: string) => {
  const button = Array.from(host.querySelectorAll("button")).find((one) =>
    one.textContent?.includes(label),
  );
  expect(button).toBeTruthy();
  await act(async () => {
    button!.click();
  });
};
const reply = (body: unknown) =>
  ({
    json: async () => body,
  }) as Response;

describe("a Fleet ask", () => {
  it("is drawn with its text, its why and one button for each option", async () => {
    await draw({
      mac,
      ask: disk,
    });
    expect(host.querySelector("article")?.getAttribute("aria-label")).toBe("The disk is short");
    expect(host.querySelector(".pk-rv__why")?.textContent).toBe(
      "Disk has 12 GB free, under the 20 GB hold.",
    );
    expect(
      Array.from(host.querySelectorAll(".pk-choices button")).map((one) => one.textContent),
    ).toEqual([
      "Drop them",
      "Leave them",
    ]);
  });

  it("posts the row's id and the index of the option pressed", async () => {
    vi.mocked(call).mockResolvedValue(reply({}));
    await draw({
      mac,
      ask: disk,
    });
    await press("Leave them");
    expect(call).toHaveBeenCalledWith(mac.machine, "/api/sessions/fleet_asks/answer", {
      method: "POST",
      body: {
        id: "disk:armada",
        choice: 1,
      },
    });
  });

  it("says Fleet's refusal on the row and keeps the options", async () => {
    vi.mocked(call).mockRejectedValue(
      new Refused(
        409,
        JSON.stringify({
          code: "fleet.fleet_ask_not_done",
          message: "Main is no longer red there.",
        }),
      ),
    );
    await draw({
      mac,
      ask: red,
    });
    await press("Start a fix");
    expect(host.querySelector('[role="status"]')?.textContent).toBe("Main is no longer red there.");
    expect(host.querySelectorAll(".pk-choices button")).toHaveLength(1);
  });

  it("offers Open on the Job a pick started, in place of the options", async () => {
    await draw({
      mac,
      ask: red,
      started: "job-fix",
    });
    expect(Array.from(host.querySelectorAll("button")).map((one) => one.textContent)).toEqual([
      "Open",
    ]);
    await press("Open");
    expect(go).toHaveBeenCalledWith(`/jobs/${encodeURIComponent(mac.machine.origin)}/job-fix`);
  });
});

describe("fleetOf", () => {
  const read = (from: Mac, ...fleet: FleetAsk[]) => ({
    mac: from,
    list: {
      groups: [],
      fleet,
    } as ToReview,
  });

  it("lists every Mac's asks oldest first, in no group", () => {
    const laptop = {
      ...mac,
      machine: {
        ...mac.machine,
        origin: "https://laptop.tail0.ts.net",
      },
    } as Mac;
    const older = asking("red_main", "red", "Main is red", [], "2026-12-01T09:00:00Z");
    const newer = asking(
      "new_pull_request",
      "review",
      "New pull request #1",
      [],
      "2026-12-01T11:00:00Z",
    );
    expect(
      fleetOf([
        read(mac, newer),
        read(laptop, older, disk),
      ]).map((one) => [
        one.mac.machine.origin,
        one.ask.row.id,
      ]),
    ).toEqual([
      [
        laptop.machine.origin,
        "red",
      ],
      [
        laptop.machine.origin,
        "disk:armada",
      ],
      [
        mac.machine.origin,
        "review",
      ],
    ]);
  });

  it("is empty where no Mac lists one", () => {
    expect(
      fleetOf([
        {
          mac,
          list: {
            groups: [],
          },
        },
      ]),
    ).toEqual([]);
  });
});
