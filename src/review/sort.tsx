import { useState, useEffect } from "react";
import { ArrowDown, ArrowUp, ChevronLeft, ChevronRight, X } from "lucide-react";
import { Button } from "../button";
import { Config, label } from "../types";
import {
  Order,
  Field,
  SortPlan,
  cycleScheme,
  keys,
  fields,
  planFor,
  validOrder,
  restoredResultOrder,
  orderLabel,
  directOrder,
  distinctSchemes,
} from "../batch";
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
export function useOrder(
  account: string,
  kind: "warehouse" | "results",
  c: Config,
  initial: Order,
) {
  const key = "autosw.sort.v2." + account + "." + kind;
  const [value, update] = useState<Order>(() => {
    try {
      const o = JSON.parse(localStorage.getItem(key) ?? "null") as Order | null;
      if (o && validOrder(o, kind === "results", statCodes(c)))
        return kind === "results" ? restoredResultOrder(o) : o;
    } catch {
      /* Local storage can be disabled by the WebView host. */
    }
    return initial;
  });
  function save(next: Order) {
    update(next);

    try {
      localStorage.setItem(key, JSON.stringify(next));
    } catch {
      /* Memory only. */
    }
  }
  return [value, save] as const;
}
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
type Props = {
  value: Order;
  change: (v: Order) => void;
  c: Config;
  result?: boolean;
  hasSubmission?: boolean;
  preview: (o: Order) => string;
};
function CustomOrder({ value: o, change, result }: Props) {
  const p = planFor(o);
  const steps = p.steps;
  const save = (patch: Partial<SortPlan>) =>
    change({ ...o, scheme: "custom", custom: { ...p, ...patch } });
  function move(i: number) {
    const next = [...steps];
    [next[i - 1], next[i]] = [steps[i], steps[i - 1]];
    save({ steps: next });
  }
  const available = (Object.keys(fields) as Field[]).filter(
    (f) =>
      f !== "id" &&
      f !== "source" &&
      !steps.some((s) => s.field === f) &&
      (result || p.layout === "mixed" || f !== "slot"),
  );
  return (
    <div className="custom-order">
      {!result && (
        <select
          aria-label="号位布局"
          value={p.layout}
          onChange={(e) =>
            save({
              layout: e.target.value as SortPlan["layout"],
              steps:
                e.target.value === "mixed"
                  ? steps
                  : steps.filter((s) => s.field !== "slot"),
            })
          }
        >
          <option value="rows">分号位 · 换行</option>
          <option value="packed">分号位 · 连排</option>
          <option value="mixed">全仓混排</option>
        </select>
      )}
      {steps.map((s, i) => {
        const end = i === steps.length - 1;
        const name = s.field === "primary" ? keys[o.key] : fields[s.field];
        const desc = s.field === "primary" ? o.desc : s.desc;
        return (
          <span key={s.field}>
            {!end && i > 0 && (
              <button title={"提前" + name} onClick={() => move(i)}>
                <ChevronLeft />
              </button>
            )}
            {end && (
              <select
                aria-label="最终同值顺序"
                value={s.field}
                onChange={(e) =>
                  save({
                    steps: [
                      ...steps.slice(0, -1),
                      { ...s, field: e.target.value as Field },
                    ],
                  })
                }
              >
                <option value="id">ID</option>
                <option value="source">{result ? "记录" : "导入"}</option>
              </select>
            )}
            <button
              title={"切换" + name + "方向"}
              onClick={() =>
                s.field === "primary"
                  ? change({ ...o, desc: !o.desc })
                  : save({
                      steps: steps.map((item, j) =>
                        j === i ? { ...s, desc: !desc } : item,
                      ),
                    })
              }
            >
              {!end && name}
              {desc ? "↓" : "↑"}
            </button>
            {!end && s.field !== "primary" && (
              <button
                title={"移除" + name}
                onClick={() => save({ steps: steps.filter((_, j) => i !== j) })}
              >
                <X />
              </button>
            )}
          </span>
        );
      })}
      {!!available.length && (
        <select
          aria-label="添加排序条件"
          value=""
          onChange={(e) => {
            const field = e.target.value as Field;
            if (field)
              save({
                steps: [
                  ...steps.slice(0, -1),
                  { field, desc: false },
                  steps.at(-1)!,
                ],
              });
          }}
        >
          <option value="">＋ 条件</option>
          {available.map((k) => (
            <option key={k} value={k}>
              {fields[k]}
            </option>
          ))}
        </select>
      )}
    </div>
  );
}
export function Sorter(props: Props) {
  const { value: o, change, c, result = false, hasSubmission = false } = props;
  const options = [...orderOptions];
  if (result) options.push("submitted", "sequence");
  const alternatives = distinctSchemes(o, result);
  const [same, setSame] = useState(false);
  useEffect(() => {
    setSame(false);
  }, [o, props.preview]);
  const cycle = (by: 1 | -1) => {
    const next = cycleScheme(o, result, by, props.preview);
    if (next) change(next);
    else setSame(true);
  };
  return (
    <>
      <div className="toolbar sorter">
        <select
          aria-label={result ? "结果排序" : "仓库排序"}
          value={o.key}
          onChange={(e) =>
            change({ ...o, key: e.target.value as Order["key"] })
          }
        >
          {options.map((k) => (
            <option key={k} value={k}>
              {k === "submitted" && !hasSubmission
                ? "提交顺序（缺失，用记录）"
                : keys[k]}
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
        {!directOrder(o) && (
          <>
            <Button
              variant="outline"
              onClick={() => change({ ...o, desc: !o.desc })}
            >
              {o.desc ? <ArrowDown /> : <ArrowUp />}
              {o.desc ? "降序" : "升序"}
            </Button>
            <div className="scheme-selector">
              <button
                aria-label="上一种组合"
                title="上个不同的排列，自动跳过本屏相同的组合"
                onClick={() => cycle(-1)}
              >
                <ChevronLeft />
              </button>
              <select
                aria-label="组合排序"
                value={o.scheme}
                onChange={(e) =>
                  change({
                    ...o,
                    scheme: e.target.value,
                    custom:
                      e.target.value === "custom"
                        ? (o.custom ?? planFor(o))
                        : o.custom,
                  })
                }
              >
                {alternatives.map((s) => (
                  <option key={s} value={s}>
                    {s}　{orderLabel({ ...o, scheme: s }, result)}
                  </option>
                ))}
                <option value="custom">自定义组合</option>
              </select>
              <button
                aria-label="下一种组合"
                title="下个不同的排列，自动跳过本屏相同的组合"
                onClick={() => cycle(1)}
              >
                <ChevronRight />
              </button>
            </div>
            {same && <small role="status">本屏各预设顺序相同</small>}
          </>
        )}
      </div>
      {!directOrder(o) && o.scheme === "custom" && <CustomOrder {...props} />}
    </>
  );
}
