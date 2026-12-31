import { useState } from "react";
import { BattleInput, forecast, Scenario } from "./damage";
export type Trace = { name: string; input: BattleInput; color: string };
export const rounded = (n: number | undefined) =>
  n == null ? "—" : Math.round(n).toLocaleString();
const axes = {
  hp: { name: "自身血量", min: 1, max: 100, step: 1, unit: "%" },
  enemyLeft: { name: "目标血量", min: 1, max: 100, step: 1, unit: "%" },
  enemyDef: { name: "目标防御", min: 0, max: 4000, step: 20, unit: "" },
};
type Axis = keyof typeof axes;
const px = (v: number) => Math.round(v * 10) / 10;
export function Curve({
  lines,
  change,
}: {
  lines: Trace[];
  change: (s: Scenario) => void;
}) {
  const main = lines.at(-1)!.input;
  const [axis, pick] = useState<Axis>(
    main.skill.id === 7808 ? "hp" : "enemyDef",
  );
  const a = axes[axis];
  const { min, step, unit } = a,
    max = Math.max(a.max, main.scenario[axis]);
  const sampled = Array.from(
    { length: Math.floor((max - min) / step) + 1 },
    (_, i) => min + i * step,
  );
  if (sampled.at(-1) !== max) sampled.push(max);
  const threshold =
    axis === "hp" && main.skill.id === 7808 && main.scenario.pierce === "auto";
  if (threshold) sampled.splice(sampled.indexOf(30), 0, 29.999);
  const at = (t: Trace, k: number) =>
    forecast({ ...t.input, scenario: { ...t.input.scenario, [axis]: k } })
      ?.total;
  const data = lines.map((t) => ({
    ...t,
    points: sampled.map((k) => at(t, k)),
    now: at(t, main.scenario[axis]),
  }));
  const peak = Math.max(1, ...data.flatMap((t) => t.points.map((v) => v ?? 0)));
  const top =
    peak < 500 ? Math.ceil(peak / 50) * 50 : Math.ceil(peak / 500) * 500;
  const x = (v: number) => px(80 + ((v - min) / (max - min)) * 568);
  const y = (v: number) => px(180 - (150 * v) / top);
  return (
    <div className="rta-curve">
      <div className="rta-line">
        <b>伤害曲线</b>
        <div className="rta-switch">
          {(Object.keys(axes) as Axis[]).map((k) => (
            <button key={k} aria-pressed={axis === k} onClick={() => pick(k)}>
              {axes[k].name}
            </button>
          ))}
        </div>
      </div>
      <div className="chart-legend">
        {data.map((t) => (
          <span key={t.name} style={{ color: t.color }}>
            {t.name} <b>{rounded(t.now)}</b>
          </span>
        ))}
      </div>
      <svg
        viewBox="0 0 684 213"
        role="img"
        aria-label={a.name + "对单目标总伤害的影响"}
        onPointerDown={(e) => {
          const rect = e.currentTarget.getBoundingClientRect();
          const pos = (((e.clientX - rect.left) * 684) / rect.width - 80) / 568;
          change({
            ...main.scenario,
            [axis]: Math.min(
              max,
              Math.max(
                min,
                Math.round((min + pos * (max - min)) / step) * step,
              ),
            ),
          });
        }}
      >
        {threshold && (
          <rect x={80} y={30} width={x(30) - 80} height={150} fill="#fff2da" />
        )}
        {[0, 0.25, 0.5, 0.75, 1].map((k) => (
          <g key={k}>
            <line
              x1={80}
              x2={648}
              y1={y(k * top)}
              y2={y(k * top)}
              stroke="#d9e6df"
            />
            <text x={71} y={y(k * top) + 4} textAnchor="end">
              {rounded(k * top)}
            </text>
          </g>
        ))}
        {[min, ...[0.2, 0.4, 0.6, 0.8, 1].map((f) => Math.round(max * f))].map(
          (v) => (
            <text key={v} x={x(v)} y={201} textAnchor="middle">
              {v}
              {unit}
            </text>
          ),
        )}
        {threshold && (
          <>
            <text x={89} y={21} fill="#99611c">
              低于 30% 无视防御
            </text>
            <line
              x1={x(30)}
              x2={x(30)}
              y1={26}
              y2={180}
              stroke="#c38f32"
              strokeDasharray="4 4"
            />
          </>
        )}
        <line
          x1={x(main.scenario[axis])}
          x2={x(main.scenario[axis])}
          y1={30}
          y2={180}
          stroke="#639582"
          strokeDasharray="4 3"
        />
        {data.map((t, j) => (
          <g key={t.name}>
            <path
              d={t.points
                .map((v, i) =>
                  v == null
                    ? ""
                    : (i === 0 || t.points[i - 1] == null ? "M" : "L") +
                      x(sampled[i]) +
                      " " +
                      y(v),
                )
                .join(" ")}
              strokeWidth="2.6"
              fill="none"
              stroke={t.color}
              strokeDasharray={j === 0 && lines.length > 1 ? "6 4" : undefined}
            />
            {t.now != null && (
              <circle
                cx={x(main.scenario[axis])}
                cy={y(t.now)}
                r={4}
                fill={t.color}
                stroke="white"
              />
            )}
          </g>
        ))}
      </svg>
      <label className="curve-control">
        {a.name}{" "}
        <input
          aria-label={"曲线" + a.name}
          type="range"
          value={main.scenario[axis]}
          min={min}
          max={max}
          step={step}
          onChange={(e) =>
            change({ ...main.scenario, [axis]: +e.target.value })
          }
        />
        <b>
          {main.scenario[axis]}
          {unit}
        </b>
      </label>
    </div>
  );
}
