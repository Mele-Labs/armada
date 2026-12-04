// What a picture is fitted to, and when it is fitted again.

import { describe, expect, it } from "vitest";

import { fitKeyOf } from "./aspect";

describe("the extent a sketch is fitted to", () => {
  it("a picture is fitted again when its mock grows by a few pixels", () => {
    expect(
      fitKeyOf(
        [
          0,
          0,
          360,
          382,
        ],
        true,
      ),
    ).not.toBe(
      fitKeyOf(
        [
          0,
          0,
          360,
          386,
        ],
        true,
      ),
    );
  });

  it("a canvas the owner works in ignores a pixel's change", () => {
    expect(
      fitKeyOf(
        [
          0,
          0,
          360,
          382,
        ],
        false,
      ),
    ).toBe(
      fitKeyOf(
        [
          0,
          0,
          360,
          386,
        ],
        false,
      ),
    );
  });
});
