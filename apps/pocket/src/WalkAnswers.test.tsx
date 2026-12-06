// @vitest-environment happy-dom
// A walk card's answers where the walk has takes: each take is a group, its name, its pictures and its own Approve, and Ask for
// changes stays once, last. A walk whose takes took no pictures keeps the row of named buttons.

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { WalkAnswers } from "./WalkAnswers";

(
  globalThis as {
    IS_REACT_ACT_ENVIRONMENT?: boolean;
  }
).IS_REACT_ACT_ENVIRONMENT = true;

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

const draw = (strips: boolean, approve = vi.fn(async (_take?: number) => true)) => {
  act(() =>
    root.render(
      <WalkAnswers
        title="Needs you band"
        keep="walk:test"
        takes={[
          "Week bar",
          "Week curve",
        ]}
        {...(strips
          ? {
              strips: [
                <p key="a" className="strip">
                  bar pictures
                </p>,
                <p key="b" className="strip">
                  curve pictures
                </p>,
              ],
            }
          : {})}
        approve={approve}
        ask={async () => true}
      />,
    ),
  );
  return approve;
};

describe("a walk card's answers with takes", () => {
  it("draws each take as a group: its name, its pictures, then its own Approve", () => {
    draw(true);
    const groups = [
      ...host.querySelectorAll(".pk-walk__take"),
    ];
    expect(groups.map((one) => one.querySelector("h4")?.textContent)).toEqual([
      "Week bar",
      "Week curve",
    ]);
    expect(groups.map((one) => one.querySelector(".strip")?.textContent)).toEqual([
      "bar pictures",
      "curve pictures",
    ]);
    expect(groups.map((one) => one.querySelector("button")?.getAttribute("aria-label"))).toEqual([
      "Approve take Week bar",
      "Approve take Week curve",
    ]);
    const order = [
      ...host.querySelectorAll("button"),
    ].map((one) => one.getAttribute("aria-label"));
    expect(order.at(-1)).toBe("Ask for changes Needs you band");
    expect(order.filter((one) => one?.startsWith("Ask for changes"))).toHaveLength(1);
  });

  it("sends the press of a take's Approve with that take's place", async () => {
    const approve = draw(true);
    const press = host.querySelectorAll<HTMLButtonElement>(".pk-walk__take button")[1]!;
    await act(async () => press.click());
    expect(approve).toHaveBeenCalledWith(1);
  });

  it("keeps the row of named buttons where no take has pictures", () => {
    draw(false);
    expect(host.querySelector(".pk-walk__take")).toBeNull();
    expect(
      [
        ...host.querySelectorAll("button"),
      ].map((one) => one.textContent),
    ).toEqual([
      "Week bar",
      "Week curve",
      "Ask for changes",
    ]);
  });
});
