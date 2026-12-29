import { useState } from "react";
import { ArrowDown, ArrowUp } from "lucide-react";
import { Button } from "../button";
import { RollPanel } from "../rolls";
import { badge } from "../list";
import {
  Config,
  ResultEntry,
  Row,
  desc,
  fmt,
  label,
  ranks,
  title,
  actions,
} from "../types";
import { changes, Order, verdict } from "../batch";

const keys = {
  acquired: "获得顺序",
  stat: "副属性",
  raw: "精炼前副属性",
  grade: "进化顺序",
  level: "强化度",
  sequence: "本批记录顺序",
  manual: "手动校序",
};
const statCodes = (c: Config) =>
  Object.keys(c.metrics)
    .map(Number)
    .filter((n) => n < 100);
const orderOptions: Order["key"][] = [
  "acquired",
  "stat",
  "raw",
  "level",
  "grade",
];
// Persist only a sort preference. A manual order or user confirmation is
// unique to its batch and must never carry over to the next results.
export function useOrder(
  account: string,
  kind: "warehouse" | "results",
  c: Config,
  initial: Order,
) {
  const key = "autosw.sort." + account + "." + kind;
  const [value, update] = useState<Order>(() => {
    try {
      const o = JSON.parse(localStorage.getItem(key) ?? "null") as Order | null;
      if (
        o &&
        (orderOptions.includes(o.key) ||
          (kind === "results" && o.key === "sequence")) &&
        typeof o.desc === "boolean" &&
        statCodes(c).includes(o.stat)
      )
        return o;
    } catch {
      /* Local storage can be disabled by the WebView host. */
    }
    return initial;
  });
  function save(next: Order) {
    update(next);
    if (next.key !== "manual") {
      try {
        localStorage.setItem(key, JSON.stringify(next));
      } catch {
        /* Memory only. */
      }
    }
  }
  return [value, save] as const;
}
export const subString = (g: Row, c: Config) =>
  [
    g.innate ? "固有 " + label(c, g.innate[0]) + " " + g.innate[1] : "",
    desc(g, c),
  ]
    .filter(Boolean)
    .join("　");
export function StatPicker({
  c,
  name,
  value,
  change,
  optional = true,
}: {
  c: Config;
  name: string;
  value: number;
  change: (v: number) => void;
  optional?: boolean;
}) {
  return (
    <select
      aria-label={name}
      value={value}
      onChange={(e) => change(+e.target.value)}
    >
      {optional && <option value={0}>{name}</option>}
      {statCodes(c).map((k) => (
        <option key={k} value={k}>
          {label(c, k)}
        </option>
      ))}
    </select>
  );
}
export function Sorter({
  value: o,
  change,
  c,
  result = false,
}: {
  value: Order;
  change: (o: Order) => void;
  c: Config;
  result?: boolean;
}) {
  const manual = o.key === "manual" || o.key === "sequence";
  const options = [...orderOptions];
  if (result) options.push("sequence");
  if (o.key === "manual") options.push("manual");
  return (
    <>
      <select
        aria-label={result ? "结果排序" : "仓库排序"}
        value={o.key}
        onChange={(e) => change({ ...o, key: e.target.value as Order["key"] })}
      >
        {options.map((k) => (
          <option key={k} value={k}>
            {keys[k]}
          </option>
        ))}
      </select>
      {["stat", "raw"].includes(o.key) && (
        <StatPicker
          name="排序副属性"
          value={o.stat}
          change={(stat) => change({ ...o, stat })}
          c={c}
          optional={false}
        />
      )}
      {!manual && (
        <Button
          variant="outline"
          onClick={() => change({ ...o, desc: !o.desc })}
        >
          {o.desc ? <ArrowDown /> : <ArrowUp />}
          {o.desc ? "降序" : "升序"}
        </Button>
      )}
    </>
  );
}

export function Focus({
  g,
  c,
  entry,
  position,
}: {
  g: Row;
  c: Config;
  entry?: ResultEntry;
  position?: string;
}) {
  const action = entry ? verdict(entry) : g.action;
  const before = entry?.before;
  return (
    <div className="review-focus">
      <div>
        <div className="toolbar">
          {actions.includes(action) ? badge(action) : <b>{action}</b>}
          <h2>
            {title(g)} +{g.level}
          </h2>
          <small>{position}</small>
        </div>
        <p>
          {g.id}　{g.stars}★ {ranks[g.quality]}　{label(c, g.main)} +{g.value}
        </p>
        <p>{subString(g, c)}</p>
        {entry?.after && <b className="review-change">{changes(entry, c)}</b>}
        <div className="score-line">
          <div>
            综合得分
            <b>
              {before && entry?.after && fmt(before.score) + " → "}
              {fmt(g.score)}
            </b>
          </div>
          <div>
            评分线<b>{g.cut}</b>
          </div>
          {g.potential != null && (
            <div>
              潜力上限<b>{fmt(g.potential)}</b>
            </div>
          )}
          {c.high_standard.enabled && g.effective_pct != null && (
            <div>
              多属性效率<b>{g.effective_pct.toFixed(1)}%</b>
            </div>
          )}
        </div>
        {entry?.sold ? (
          <p>已收到出售记录，保留原格位。</p>
        ) : entry?.issue ? (
          <p className="caution">{entry.issue}</p>
        ) : entry?.pending && entry.after ? (
          <p>已收到 +{entry.after.level}，等待目标档位后再复评。</p>
        ) : (
          <>
            {entry && !entry.after && <p>等待实测结果，当前为强化前属性。</p>}
            <p>
              {g.reasons.join(" · ")}
              {action === "强化" ? "，建议到 +" + g.target : ""}
            </p>
          </>
        )}
      </div>
      <RollPanel g={g} c={c} />
    </div>
  );
}
