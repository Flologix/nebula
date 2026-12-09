import { useEffect, useRef, useState } from "react";
import { type ProjectWork, type WorkMetric, metricOf, metricText, niceTicks } from "../lib/work";

const projectName = (folder: string) => folder.split(/[\\/]/).pop() ?? folder;

const PAD = { top: 12, bottom: 24, left: 52 };
/** Room on the right for the lines' names at their ends (up to four lines), or just for the last date. */
const LABELS_RIGHT = 112;
const PLAIN_RIGHT = 16;
const HEIGHT = 220;

/**
 * The shown projects' metric a day, one line each in its slot's color (`--series-<slot>`), on one axis. A legend is
 * always there; up to four lines are also named at their ends. Hovering a day shows every line's value that day.
 */
export function WorkChart({
  projects,
  slots,
  metric,
  dayStarts,
}: {
  projects: ProjectWork[];
  slots: Record<string, number>;
  metric: WorkMetric;
  dayStarts: number[];
}) {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(640);
  const [hover, setHover] = useState<number | null>(null);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const watch = new ResizeObserver(([e]) => setWidth(Math.max(320, e.contentRect.width)));
    watch.observe(el);
    return () => watch.disconnect();
  }, []);

  const days = dayStarts.length;
  const max = Math.max(0, ...projects.flatMap((p) => p.days.map((d) => metricOf(d, metric))));
  const ticks = niceTicks(max, metric);
  const top = ticks[ticks.length - 1];
  const named = projects.length <= 4;
  const plotW = width - PAD.left - (named ? LABELS_RIGHT : PLAIN_RIGHT);
  const plotH = HEIGHT - PAD.top - PAD.bottom;
  const x = (i: number) => PAD.left + (days <= 1 ? plotW / 2 : (i / (days - 1)) * plotW);
  const y = (v: number) => PAD.top + plotH - (v / top) * plotH;
  const dayLabel = (i: number, long = false) =>
    new Date(dayStarts[i]).toLocaleDateString(undefined, long ? { weekday: "short", month: "short", day: "numeric" } : { month: "short", day: "numeric" });
  // About one date label per 80px, the last day always.
  const every = Math.max(1, Math.ceil(days / Math.max(2, Math.floor(plotW / 80))));
  const xLabels = dayStarts.map((_, i) => i).filter((i) => (days - 1 - i) % every === 0);

  // End labels for up to four lines, each by its line's last value, pushed apart so they don't overlap and kept
  // inside the plot (lines that all end at 0 stack upwards from the axis).
  const ends = named ? projects.map((p) => ({ p, y: y(metricOf(p.days[days - 1] ?? p.days[0], metric)) })).sort((a, b) => a.y - b.y) : [];
  for (let i = 1; i < ends.length; i++) ends[i].y = Math.max(ends[i].y, ends[i - 1].y + 14);
  const over = ends.length ? ends[ends.length - 1].y - (PAD.top + plotH) : 0;
  if (over > 0) for (const e of ends) e.y -= over;

  function onMove(e: React.MouseEvent<SVGRectElement>) {
    const rect = e.currentTarget.getBoundingClientRect();
    const at = ((e.clientX - rect.left) / rect.width) * (days - 1);
    setHover(Math.max(0, Math.min(days - 1, Math.round(at))));
  }

  const hovered = hover === null ? [] : [...projects].sort((a, b) => metricOf(b.days[hover], metric) - metricOf(a.days[hover], metric));
  const tipLeft = hover !== null && x(hover) > width / 2;

  return (
    <div className="work-chart" ref={box}>
      <svg width={width} height={HEIGHT} role="img" aria-label="Work by project a day">
        {ticks.map((t) => (
          <g key={t}>
            <line className="work-grid" x1={PAD.left} x2={PAD.left + plotW} y1={y(t)} y2={y(t)} />
            <text className="work-axis" x={PAD.left - 8} y={y(t)} dy="0.32em" textAnchor="end">
              {t === 0 ? "0" : metricText(t, metric)}
            </text>
          </g>
        ))}
        {xLabels.map((i) => (
          <text key={i} className="work-axis" x={x(i)} y={HEIGHT - 6} textAnchor={i === days - 1 ? "end" : "middle"}>
            {dayLabel(i)}
          </text>
        ))}
        {hover !== null && <line className="work-crosshair" x1={x(hover)} x2={x(hover)} y1={PAD.top} y2={PAD.top + plotH} />}
        {projects.map((p) => (
          <polyline
            key={p.folder}
            className="work-line"
            style={{ stroke: `var(--series-${slots[p.folder] + 1})` }}
            points={p.days.map((d, i) => `${x(i)},${y(metricOf(d, metric))}`).join(" ")}
          />
        ))}
        {hover !== null &&
          projects.map((p) => (
            <circle
              key={p.folder}
              className="work-dot"
              cx={x(hover)}
              cy={y(metricOf(p.days[hover], metric))}
              r={4}
              style={{ fill: `var(--series-${slots[p.folder] + 1})` }}
            />
          ))}
        {ends.map(({ p, y: ly }) => (
          <g key={p.folder}>
            <line className="work-end-key" x1={PAD.left + plotW + 6} x2={PAD.left + plotW + 16} y1={ly} y2={ly} style={{ stroke: `var(--series-${slots[p.folder] + 1})` }} />
            <text className="work-end" x={PAD.left + plotW + 20} y={ly} dy="0.32em">
              {projectName(p.folder)}
            </text>
          </g>
        ))}
        <rect
          className="work-hit"
          x={PAD.left}
          y={PAD.top}
          width={plotW}
          height={plotH}
          onMouseMove={onMove}
          onMouseLeave={() => setHover(null)}
        />
      </svg>
      {hover !== null && (
        <div className="work-tip" style={tipLeft ? { right: width - x(hover) + 12 } : { left: x(hover) + 12 }}>
          <div className="work-tip-day">{dayLabel(hover, true)}</div>
          {hovered.map((p) => (
            <div key={p.folder} className="work-tip-row">
              <span className="work-swatch" style={{ background: `var(--series-${slots[p.folder] + 1})` }} />
              <span className="work-tip-name">{projectName(p.folder)}</span>
              <span className="work-tip-value">{metricText(metricOf(p.days[hover], metric), metric)}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
