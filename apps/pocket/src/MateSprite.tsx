// The first mate as a small pixel figure in its cap and striped shirt, pointing to its right: it stands in the margin beside the
// answer it picked. Native's `jobs/mate_sprite.rs`, approved 3 Dec 2026: the same grid and inks, the cap and shirt in its colour.

/** Each row, left to right: `H` cap and shirt, `W` white, `A` the cap's badge, `S` skin, `E` eyes, `M` mouth. */
const GRID = [
  "..HHHH......",
  ".HHHHHH.....",
  "WWWWAWWW....",
  ".SSSSSS.....",
  ".SSSESE.....",
  ".SSSSSS.....",
  ".SSSMMS.....",
  "..SSSS......",
  ".HHHHHHHHSSS",
  "HWWWWWWH....",
  "HHHHHHHH....",
] as const;

/** The figure's inks, as native paints them, spelt with tokens; `H` takes the first mate's colour from `currentColor`. */
const INK: Record<string, string> = {
  H: "currentColor",
  W: "var(--fg-default)",
  A: "var(--status-awaiting-review)",
  S: "var(--mate-skin)",
  E: "var(--bg-base)",
  M: "var(--mate-mouth)",
};

export function MateSprite({ each = 2 }: { each?: number }) {
  return (
    <svg
      className="pk-mate-sprite"
      width={12 * each}
      height={GRID.length * each}
      viewBox={`0 0 12 ${GRID.length}`}
      shapeRendering="crispEdges"
      aria-hidden="true"
    >
      {GRID.flatMap((row, y) =>
        [
          ...row,
        ].map((cell, x) =>
          cell === "." ? null : (
            <rect key={`${x} ${y}`} x={x} y={y} width={1} height={1} fill={INK[cell]} />
          ),
        ),
      )}
    </svg>
  );
}
