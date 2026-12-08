import { describe, expect, it } from "vitest";

import { message } from "./fixture/wire";
import { walksJob } from "./fixture/walks";
import { sessionOfThread } from "./thread";
import {
  approvedText,
  askedOf,
  askedText,
  readOf,
  sameWalk,
  takeApprovedText,
  walkCardsOf,
  walkCarded,
  walkRowOf,
} from "./walks";
import type { TakeShots, WaitingItem, WalkBuild, WalkShot } from "./wire";

const built = (more: Partial<WalkBuild>): WalkBuild => ({
  state: "ready",
  commit: "3f9c2ab",
  at: "2026-12-04T09:00:00Z",
  ...more,
});
const noted = (on: string, changing: boolean) => ({
  noted: {
    at: "2026-12-04T09:00:00Z",
    on,
    changing,
  },
});

describe("where a walk stands", () => {
  it("reads as native's read_of does", () => {
    expect(readOf(undefined)).toBe("ready");
    expect(readOf(built({}))).toBe("ready");
    expect(
      readOf(
        built({
          state: "building",
        }),
      ),
    ).toBe("building");
    expect(
      readOf(
        built({
          state: "failed",
        }),
      ),
    ).toBe("failed");
    expect(
      readOf(
        built({
          state: "building",
          ...noted("1a2b3c4", false),
        }),
      ),
    ).toBe("building_changes");
    expect(readOf(built(noted("3f9c2ab", true)))).toBe("changing");
    expect(readOf(built(noted("1a2b3c4", false)))).toBe("ready_again");
    expect(readOf(built(noted("3f9c2ab", false)))).toBe("no_change");
  });

  it("knows his Ask for changes, and one walk under two addresses", () => {
    expect(askedOf("Changes asked on the walk armada://walk/keys:\n\nMake it one line.")).toEqual({
      url: "armada://walk/keys",
      note: "Make it one line.",
    });
    expect(askedOf("Changes asked on the walk two words:\n\nNo.")).toBeUndefined();
    expect(sameWalk("armada://walk/keys", "http://127.0.0.1:5173/?walk=keys")).toBe(true);
    expect(sameWalk("armada://walk/keys", "armada://walk/band")).toBe(false);
  });
});

describe("the cards a thread ends in", () => {
  const session = sessionOfThread(walksJob(Date.parse("2026-12-04T12:00:00Z")).thread);

  it("draws one card a walk from its newest showing, and none for a walk asked on since, failed, ended or a page", () => {
    const cards = walkCardsOf(session);
    expect(cards.map((one) => (one.kind === "walk" ? one.title : one.kind))).toEqual([
      "Needs you band",
      "Job rail",
      "Waiting card",
      "Account page",
      "Side chat",
      "Pane split",
      "Toggle row",
    ]);
    expect(cards[0]).toMatchObject({
      form: "card",
      read: "ready",
      folded: false,
    });
  });

  it("stands for the walk's waiting item, and not for a page's or an ended walk's", () => {
    const item = (target: string) =>
      ({
        id: `walk:${target}`,
        text: "",
        since: "",
        source: "walk",
        act: {
          kind: "walk",
          target,
        },
      }) as WaitingItem;
    expect(walkCarded(session, item("armada://walk/needs-band"))).toBe(true);
    expect(walkCarded(session, item("http://127.0.0.1:5173/?walk=phone-home"))).toBe(false);
    expect(walkCarded(session, item("armada://walk/slot-pool"))).toBe(false);
  });
});

describe("a walk's answers", () => {
  const NOW = Date.parse("2026-12-04T12:00:00Z");
  const BAND = "armada://walk/needs-band";
  const later = (...words: string[]) => {
    const job = walksJob(NOW);
    words.forEach((text, at) => {
      job.thread.rows.push(message(`late-${String(at)}`, "2026-12-04T11:59:00Z", "you", text));
    });
    return sessionOfThread(job.thread);
  };
  const card = (session: ReturnType<typeof later>, title: string) => {
    const found = walkCardsOf(session).find((one) => one.kind === "walk" && one.title === title);
    expect(found?.kind === "walk" && found.form === "card").toBe(true);
    return found as Extract<
      NonNullable<typeof found>,
      {
        kind: "walk";
      }
    > & {
      form: "card";
    };
  };

  it("sends the lines the Mac sends, which Fleet and his thread read back", () => {
    expect(approvedText(BAND)).toBe("Approved: armada://walk/needs-band");
    expect(askedText(BAND, "Make it one line.")).toBe(
      "Changes asked on the walk armada://walk/needs-band:\n\nMake it one line.",
    );
    expect(askedOf(askedText(BAND, "Make it one line."))).toEqual({
      url: BAND,
      note: "Make it one line.",
    });
  });

  it("takes a press on a built walk nobody has answered, and not on one still building or changing", () => {
    const session = later();
    for (const [title, answerable] of [
      [
        "Needs you band",
        true,
      ],
      [
        "Side chat",
        true,
      ],
      [
        "Pane split",
        true,
      ],
      [
        "Job rail",
        false,
      ],
      [
        "Waiting card",
        false,
      ],
      [
        "Account page",
        false,
      ],
    ] as const)
      expect(card(session, title), title).toMatchObject({
        answerable,
      });
  });

  it("folds a walk he approved to its Approved line, with no press, until Fleet closes it", () => {
    const approved = card(later(approvedText(BAND)), "Needs you band");
    expect(approved).toMatchObject({
      folded: true,
      answered: "Approved",
      answerable: false,
    });
    const shipped = card(later(`Shipped: ${BAND}`), "Needs you band");
    expect(shipped).toMatchObject({
      folded: true,
      answered: "Shipped",
      answerable: false,
    });
    // The Approve in the fixture's thread already stands for Toggle row.
    expect(card(later(), "Toggle row")).toMatchObject({
      folded: true,
      answered: "Approved",
      answerable: false,
    });
  });

  it("leaves a walk he asked changes on to his line, and stands the new card under it once the Job shows it again", () => {
    const rows = later(askedText(BAND, "Make it one line.")).rows;
    const asked = rows.at(-1)!;
    expect(walkRowOf(asked, rows)).toMatchObject({
      form: "asked",
      title: "Needs you band",
      note: "Make it one line.",
    });
    expect(
      walkCardsOf(later(askedText(BAND, "Make it one line."))).some(
        (one) => one.kind === "walk" && one.title === "Needs you band",
      ),
    ).toBe(false);
    // The fixture's Needs you band was asked on, then shown again: its card stands, unanswered.
    expect(card(later(), "Needs you band")).toMatchObject({
      answerable: true,
    });
  });

  describe("a walk with takes", () => {
    const withPictures = (take_shots: TakeShots[] | undefined, ...words: string[]) => {
      const job = walksJob(NOW);
      const shown = job.thread.rows.find((one) => one.kind === "window" && one.id === "w1-18")!;
      if (take_shots !== undefined && shown.kind === "window")
        Object.assign(shown, {
          build: {
            ...shown.build!,
            take_shots,
          },
        });
      Object.assign(shown, {
        variations: [
          {
            name: "Week bar",
            url: "armada://walk/needs-band?take=A",
          },
          {
            name: "Week curve",
            url: "armada://walk/needs-band?take=B",
          },
        ],
      });
      words.forEach((text, at) => {
        job.thread.rows.push(message(`late-${String(at)}`, "2026-12-04T11:59:00Z", "you", text));
      });
      return sessionOfThread(job.thread);
    };
    const withTakes = (...words: string[]) => withPictures(undefined, ...words);
    const step = (take: string, say: string): WalkShot => ({
      say,
      picture: `/walk-builds/armada/shots/3f9c2ab/${take}/1.png`,
    });
    const pictured: TakeShots[] = [
      {
        take: "Week bar",
        shots: [
          step("week-bar", "The bar"),
        ],
      },
      {
        take: "Week curve",
        shots: [
          step("week-curve", "The curve"),
          step("week-curve", "The curve, held"),
        ],
      },
    ];

    it("takes a press, with an Approve for each take", () => {
      expect(card(withTakes(), "Needs you band")).toMatchObject({
        answerable: true,
        takes: [
          "Week bar",
          "Week curve",
        ],
      });
    });

    it("carries each take's own pictures under its name, in the takes' order, in place of the first walk's", () => {
      const found = card(withPictures(pictured), "Needs you band");
      expect(found.takeShots).toEqual(pictured);
      expect(found.shots).toBeUndefined();
    });

    it("pairs a take's pictures by its name, and leaves a take with none empty", () => {
      const found = card(
        withPictures([
          pictured[1]!,
        ]),
        "Needs you band",
      );
      expect(
        found.takeShots?.map((one) => [
          one.take,
          one.shots.length,
        ]),
      ).toEqual([
        [
          "Week bar",
          0,
        ],
        [
          "Week curve",
          2,
        ],
      ]);
    });

    it("keeps the first walk's pictures where no take has any", () => {
      const found = card(withPictures([]), "Needs you band");
      expect(found.takeShots).toBeUndefined();
      expect(found.shots?.length).toBeGreaterThan(0);
    });

    it("draws no take's pictures on a card that is not built", () => {
      const job = walksJob(NOW);
      const shown = job.thread.rows.find((one) => one.kind === "window" && one.id === "w1-18")!;
      Object.assign(shown, {
        variations: [
          {
            name: "Week bar",
            url: "armada://walk/needs-band?take=A",
          },
        ],
        build: {
          ...(shown.kind === "window" ? shown.build! : {}),
          state: "building",
          take_shots: pictured,
        },
      });
      expect(card(sessionOfThread(job.thread), "Needs you band").takeShots).toBeUndefined();
    });

    it("sends the line Fleet's take_pressed reads: the letter by place, the name, the walk's address", () => {
      expect(takeApprovedText(BAND, 0, "Week bar")).toBe(
        "Approved A, Week bar: armada://walk/needs-band",
      );
      expect(takeApprovedText(BAND, 1, "Week curve")).toBe(
        "Approved B, Week curve: armada://walk/needs-band",
      );
    });

    it("folds the card to its Approved line, naming the take", () => {
      const session = withTakes(takeApprovedText(BAND, 1, "Week curve"));
      expect(card(session, "Needs you band")).toMatchObject({
        folded: true,
        answered: "Approved",
      });
      // The fixture's thread holds an earlier Approved line of another walk: his answer just now is the last.
      const line = session.rows
        .map((row) => walkRowOf(row, session.rows))
        .filter((one) => one?.kind === "walk" && one.form === "did")
        .at(-1);
      expect(line).toMatchObject({
        form: "did",
        word: "Approved",
        title: "Needs you band · Week curve",
      });
    });
  });
});
