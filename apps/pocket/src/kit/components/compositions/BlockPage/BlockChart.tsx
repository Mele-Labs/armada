// A chart block on the phone: one series of rows the spec holds inline, as lines, areas, bars or points, each layer over
// the last. What the phone does not draw, a live graph, a feed, a colour split, a pie, an aggregate or text marks,
// is left to the Mac, and `drawable` says so by giving nothing.

import type { Channel, Mark, Row, Spec } from "../../../../wire";

type Kind = "line" | "area" | "bar" | "point";
type Axis = {
  field: string;
  title: string;
  band: boolean;
};
type Layer = {
  kind: Kind;
  opacity: number | undefined;
};
export type Drawable = {
  title: string;
  x: Axis;
  y: Axis;
  layers: Layer[];
  rows: Row[];
};

const KINDS: readonly string[] = [
  "line",
  "area",
  "bar",
  "point",
];

const kindOf = (mark: Mark | undefined): Layer | undefined => {
  const kind = typeof mark === "string" ? mark : mark?.type;
  if (kind === undefined || !KINDS.includes(kind)) return undefined;
  return {
    kind: kind as Kind,
    opacity: typeof mark === "object" ? mark.opacity : undefined,
  };
};

const axisOf = (channel: Channel | undefined): Axis | undefined =>
  channel?.field === undefined || channel.aggregate !== undefined
    ? undefined
    : {
        field: channel.field,
        title: channel.title ?? channel.field,
        band: channel.type === "nominal" || channel.type === "ordinal",
      };

/** The chart as the phone draws it, or nothing where only the Mac draws it. */
export function drawable(spec: Spec | undefined): Drawable | undefined {
  const rows = spec?.data?.values;
  if (spec === undefined || rows === undefined || rows.length === 0) return undefined;
  const parts = spec.layer ?? [
    spec,
  ];
  let x: Axis | undefined;
  let y: Axis | undefined;
  const layers: Layer[] = [];
  for (const part of parts) {
    if (part.data !== undefined && part !== spec) return undefined;
    const encoding = part.encoding ?? spec.encoding;
    const layer = kindOf(part.mark);
    if (layer === undefined || encoding === undefined) return undefined;
    if (
      encoding.color?.field !== undefined ||
      encoding.theta !== undefined ||
      encoding.text !== undefined ||
      encoding.strokeDash?.field !== undefined
    )
      return undefined;
    const across = axisOf(encoding.x);
    const up = axisOf(encoding.y);
    if (across === undefined || up === undefined || up.band) return undefined;
    if ((x !== undefined && x.field !== across.field) || (y !== undefined && y.field !== up.field))
      return undefined;
    x = across;
    y = up;
    layers.push(layer);
  }
  if (x === undefined || y === undefined) return undefined;
  const title =
    spec.title === undefined ? "" : typeof spec.title === "string" ? spec.title : spec.title.text;
  return {
    title,
    x,
    y,
    layers,
    rows,
  };
}

const W = 320;
const H = 168;
const LEFT = 32;
const RIGHT = 8;
const TOP = 12;
const BOTTOM = 22;

const numberOf = (value: unknown): number => {
  if (typeof value === "number") return value;
  const read = Number(value);
  if (!Number.isNaN(read)) return read;
  const day = Date.parse(String(value));
  return Number.isNaN(day) ? 0 : day;
};

const said = (value: number): string =>
  Math.abs(value) >= 1000
    ? `${String(Math.round(value / 100) / 10)}k`
    : String(Math.round(value * 10) / 10);

export function BlockChart({ chart }: { chart: Drawable }) {
  const { x, y, rows, layers } = chart;
  const ys = rows.map((row) => numberOf(row[y.field]));
  const low = Math.min(0, ...ys);
  const high = Math.max(...ys, low + 1);
  const keys = rows.map((row) => String(row[x.field]));
  const banded = x.band || layers.some((one) => one.kind === "bar");
  const xs = rows.map((row) => numberOf(row[x.field]));
  const left = Math.min(...xs);
  const right = Math.max(...xs, left + 1);
  const wide = W - LEFT - RIGHT;
  const tall = H - TOP - BOTTOM;
  const step = wide / Math.max(rows.length, 1);
  const at = (n: number) =>
    banded ? LEFT + step * (n + 0.5) : LEFT + ((xs[n]! - left) / (right - left)) * wide;
  const up = (value: number) => TOP + (1 - (value - low) / (high - low)) * tall;
  const points = ys.map((value, n) => `${String(at(n))},${String(up(value))}`);
  const floor = up(Math.max(low, 0));
  const named = `${y.title} by ${x.title}`;
  return (
    <svg
      className="pk-blk__plot"
      viewBox={`0 0 ${String(W)} ${String(H)}`}
      role="img"
      aria-label={chart.title === "" ? named : `${chart.title}: ${named}`}
    >
      <line className="pk-blk__rule" x1={LEFT} x2={W - RIGHT} y1={up(high)} y2={up(high)} />
      <line className="pk-blk__axis" x1={LEFT} x2={W - RIGHT} y1={floor} y2={floor} />
      <text className="pk-blk__tick" x={LEFT - 4} y={up(high) + 3} textAnchor="end">
        {said(high)}
      </text>
      <text className="pk-blk__tick" x={LEFT - 4} y={floor + 3} textAnchor="end">
        {said(Math.max(low, 0))}
      </text>
      <text className="pk-blk__tick" x={at(0)} y={H - 6} textAnchor={banded ? "middle" : "start"}>
        {keys[0]}
      </text>
      {rows.length < 2 ? null : (
        <text
          className="pk-blk__tick"
          x={at(rows.length - 1)}
          y={H - 6}
          textAnchor={banded ? "middle" : "end"}
        >
          {keys[rows.length - 1]}
        </text>
      )}
      {layers.map((layer, n) => {
        const key = String(n);
        if (layer.kind === "area")
          return (
            <polygon
              key={key}
              className="pk-blk__area"
              fillOpacity={layer.opacity}
              points={`${String(at(0))},${String(floor)} ${points.join(" ")} ${String(at(rows.length - 1))},${String(floor)}`}
            />
          );
        if (layer.kind === "line")
          return <polyline key={key} className="pk-blk__line" points={points.join(" ")} />;
        if (layer.kind === "bar")
          return (
            <g key={key}>
              {ys.map((value, row) => (
                <rect
                  key={String(row)}
                  className="pk-blk__bar"
                  x={at(row) - step * 0.35}
                  width={step * 0.7}
                  y={Math.min(up(value), floor)}
                  height={Math.abs(floor - up(value))}
                />
              ))}
            </g>
          );
        return (
          <g key={key}>
            {ys.map((value, row) => (
              <circle
                key={String(row)}
                className="pk-blk__point"
                cx={at(row)}
                cy={up(value)}
                r={3}
              />
            ))}
          </g>
        );
      })}
    </svg>
  );
}
