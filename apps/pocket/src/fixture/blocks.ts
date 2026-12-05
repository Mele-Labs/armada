// Documents written as blocks, as `/api/sessions/artifacts/page/source` serves each revision: the native Bridge's own
// fixtures, read where they are kept so both apps draw the same pages, and one of the phone's own that holds the kinds
// theirs do not.

import checkBay from "../../../../crates/bridge-native/fixtures/blocks-check-bay.json";
import working from "../../../../crates/bridge-native/fixtures/blocks-better-way-of-working.json";

export const CHECK_BAY = "/Users/user/armada/.armada/documents/check-bay.json";
export const WORKING = "/Users/user/armada/.armada/documents/better-way-of-working.json";
export const LAYOUT = "/Users/user/armada/.armada/documents/phone-layout.json";

/** The layouts, surfaces and cards the native fixtures leave out, a live Job's card, and two blocks only the Mac draws. */
const PHONE_LAYOUT = {
  title: "Phone layout",
  kind: "design review",
  theme: {
    density: "regular",
    dividers: "hairline",
  },
  blocks: [
    {
      id: "lead",
      type: "prose",
      size: "lead",
      text: "Every layout a Job writes falls to **one column** on the phone, in the order written.",
    },
    {
      id: "row",
      type: "stack",
      direction: "row",
      gap: "sm",
      blocks: [
        {
          id: "row-card",
          type: "prose",
          surface: "card",
          text: "A card surface.",
        },
        {
          id: "row-sunken",
          type: "prose",
          surface: "sunken",
          text: "A sunken surface.",
        },
        {
          id: "row-tint",
          type: "prose",
          surface: "tint",
          tone: "success",
          text: "A tint in the success tone.",
        },
      ],
    },
    {
      id: "cards",
      type: "heading",
      text: "Cards",
    },
    {
      id: "card-grid",
      type: "grid",
      cols: 12,
      blocks: [
        {
          id: "card-live",
          span: 6,
          type: "job",
          ref: {
            job: "g7",
          },
          snapshot: {
            title: "Retire the old slot colours",
            state: "waiting",
          },
        },
        {
          id: "card-pr",
          span: 6,
          type: "pr",
          ref: {
            pr: 4326,
          },
          snapshot: {
            title: "Draw block documents natively",
            state: "merged",
            line: "armada/session-f429dc0d",
          },
        },
      ],
    },
    {
      id: "mac-only",
      type: "heading",
      text: "On the Mac",
    },
    {
      id: "live-graph",
      type: "chart",
      graph: "queue-depth",
    },
    {
      id: "diagram",
      type: "diagram",
    },
    {
      id: "small",
      type: "prose",
      size: "small",
      text: "Small words, as a footnote reads. [Back to the top](#lead).",
    },
  ],
};

/** Each block document's revisions, oldest first, by its path. */
export function blockSources(): Record<string, unknown[]> {
  const bay: Record<string, unknown> = checkBay;
  // The first revision names no change: what changed is the second's.
  const first = {
    ...bay,
  };
  delete first["changes"];
  return {
    [CHECK_BAY]: [
      first,
      bay,
    ],
    [WORKING]: [
      working,
    ],
    [LAYOUT]: [
      PHONE_LAYOUT,
    ],
  };
}
