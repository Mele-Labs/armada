import { describe, expect, it, vi } from "vitest";
import { oneAtATime } from "./fleet";

const held = () => {
  let let_go = () => {};
  const done = new Promise<void>((resolve) => {
    let_go = resolve;
  });
  return {
    done,
    let_go,
  };
};

describe("a Mac's lists read one at a time", () => {
  it("folds a burst of changes during one read into a single read after it", async () => {
    const reads: ReturnType<typeof held>[] = [];
    const read = vi.fn(async () => {
      const one = held();
      reads.push(one);
      await one.done;
    });
    const load = oneAtATime(read);

    const first = load("mac");
    const burst = Array.from(
      {
        length: 5,
      },
      () => load("mac"),
    );
    expect(read).toHaveBeenCalledTimes(1);

    reads[0]?.let_go();
    await vi.waitFor(() => expect(read).toHaveBeenCalledTimes(2));
    reads[1]?.let_go();
    await Promise.all([
      first,
      ...burst,
    ]);
    expect(read).toHaveBeenCalledTimes(2);
  });

  it("reads each Mac on its own, and reads again once the last read ended", async () => {
    const read = vi.fn(async () => {});
    const load = oneAtATime(read);
    await Promise.all([
      load("one"),
      load("two"),
    ]);
    await load("one");
    expect(read.mock.calls).toEqual([
      [
        "one",
      ],
      [
        "two",
      ],
      [
        "one",
      ],
    ]);
  });
});
