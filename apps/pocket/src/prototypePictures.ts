// A prototype part drawn on the Mac as one picture per state, for a phone that cannot run its scene. The first read
// starts the drawing; while it is `drawing` the phone asks again every 2 s, then reads each state's PNG signed.

import { useEffect, useState } from "react";

import { call, getJson, refusal } from "./client";
import type { Machine } from "./machines";

// TODO(wire): these come from `./wire` once `cargo xtask verify-wire --write` carries Fleet's prototype routes.
/** One state of a prototype, drawn as a picture of `width` by `height`. */
export type PrototypeState = {
  id: string;
  title: string;
  says?: string;
  width: number;
  height: number;
};

/** `GET /api/sessions/artifacts/prototype`: how the drawing of a prototype's states stands. */
export type PrototypePictures = {
  drawn: "drawing" | "drawn" | "trouble";
  states: PrototypeState[];
  trouble?: string;
};

/** Which prototype part, at which revision. */
export type PrototypeAt = {
  session: string;
  artifact: string;
  part: string;
  revision: number;
};

/** One state's picture: still on its way, read as an address the page can show, or refused. */
export type StatePicture =
  | {
      kind: "waiting";
    }
  | {
      kind: "drawn";
      url: string;
    }
  | {
      kind: "refused";
      says: string;
    };

export type PrototypeRead =
  | {
      drawn: "drawing";
    }
  | {
      drawn: "drawn";
      states: readonly PrototypeState[];
      pictures: Readonly<Record<string, StatePicture>>;
    }
  | {
      drawn: "trouble";
      says: string;
    };

export const AGAIN_MS = 2_000;

const query = (at: PrototypeAt) =>
  `session_id=${encodeURIComponent(at.session)}&artifact=${encodeURIComponent(at.artifact)}&part=${encodeURIComponent(at.part)}&revision=${String(at.revision)}`;

/** The prototype's states as drawn, read again while the Mac is drawing them. */
export function usePrototypePictures(machine: Machine | undefined, at: PrototypeAt): PrototypeRead {
  const [read, setRead] = useState<PrototypeRead>({
    drawn: "drawing",
  });
  useEffect(() => {
    setRead({
      drawn: "drawing",
    });
    if (machine === undefined) return;
    let gone = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const made: string[] = [];
    const picture = async (state: PrototypeState): Promise<StatePicture> => {
      try {
        const response = await call(
          machine,
          `/api/sessions/artifacts/prototype/picture?${query(at)}&state=${encodeURIComponent(state.id)}`,
        );
        const url = URL.createObjectURL(await response.blob());
        if (gone) URL.revokeObjectURL(url);
        else made.push(url);
        return {
          kind: "drawn",
          url,
        };
      } catch (why) {
        return {
          kind: "refused",
          says: refusal(why, machine),
        };
      }
    };
    const ask = async () => {
      let said: PrototypePictures;
      try {
        said = await getJson<PrototypePictures>(
          machine,
          `/api/sessions/artifacts/prototype?${query(at)}`,
        );
      } catch (why) {
        if (!gone)
          setRead({
            drawn: "trouble",
            says: refusal(why, machine),
          });
        return;
      }
      if (gone) return;
      if (said.drawn === "drawing") {
        setRead({
          drawn: "drawing",
        });
        timer = setTimeout(() => void ask(), AGAIN_MS);
        return;
      }
      if (said.drawn === "trouble") {
        setRead({
          drawn: "trouble",
          says: said.trouble ?? "",
        });
        return;
      }
      const pictures: Record<string, StatePicture> = Object.fromEntries(
        said.states.map((state) => [
          state.id,
          {
            kind: "waiting",
          },
        ]),
      );
      setRead({
        drawn: "drawn",
        states: said.states,
        pictures,
      });
      for (const state of said.states)
        void picture(state).then((one) => {
          if (gone) return;
          setRead((was) =>
            was.drawn !== "drawn"
              ? was
              : {
                  ...was,
                  pictures: {
                    ...was.pictures,
                    [state.id]: one,
                  },
                },
          );
        });
    };
    void ask();
    return () => {
      gone = true;
      if (timer !== undefined) clearTimeout(timer);
      made.forEach((url) => URL.revokeObjectURL(url));
    };
  }, [
    machine?.origin,
    at.session,
    at.artifact,
    at.part,
    at.revision,
  ]);
  return read;
}
