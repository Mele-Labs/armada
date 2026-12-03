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

/** The figure's fixed inks, as native paints them; `H` takes the first mate's colour from `currentColor`. */
const INK: Record<string, string> = {
  H: "currentColor",
  W: "#E4E9EF",
  A: "#E5A93D",
  S: "#F2C9A0",
  E: "#0F1419",
  M: "#C77D5A",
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
