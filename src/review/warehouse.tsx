import { useEffect, useMemo, useState } from "react";
import { Cost } from "./cost";
import { Check, ChevronLeft, ChevronRight, Clock3 } from "lucide-react";
import { Button } from "../button";
import { Report, Row, ranks, originName, title, label } from "../types";
import {
  candidate,
  goals,
  displayKey,
  Filter,
  StatRange,
  initialOrder,
  statHint,
  location,
  noFilter,
  trackable,
  warehouse,
  pageCells,
  pageSignature,
  pageSize,
  cellPage,
  groups as gameGroups,
  Order,
  matchingSchemes,
  distinctSchemes,
  orderLabel,
} from "../batch";
import { Focus, subString } from "./shared";
import { useOrder, Sorter, StatPicker } from "./sort";

type Pick = { id: string; position: number };
type WarehouseProps = {
  account: string;
  r: Report;
  open: boolean;
  busy: boolean;
  plan: (goal: number, picks: Pick[]) => void;
};
const views = [
  "全部",
  "强化",
  "出售",
  "+15 出售",
  "+15 保留",
  "RTA 需求",
  "保护",
  "复核",
] as const;
type View = (typeof views)[number];
function includes(g: Row, key: View) {
  if (key === "全部") return true;
  if (key === "RTA 需求") return !!g.rta;
  if (key.startsWith("+15")) return g.level === 15 && g.action === key.slice(4);
  return g.action === key;
}
function cellLabel(g: Row, marked: boolean) {
  if (marked) return "已标记";
  const grindLabel =
    g.grind?.stock?.verdict === "现有石不足" ? "·缺石" : "·待炼";
  if (g.action === "强化")
    return "升+" + g.target + (g.grind?.required ? grindLabel : "");
  if (g.action === "保留" && g.grind?.required) return "保留" + grindLabel;
  if (g.action === "保护") {
    if (g.protected.includes("已装备")) return "已装备";
    if (g.assessment === "出售") return "保护·未达标";
  }
  return g.action;
}
export function Warehouse({ account, r, open, busy, plan }: WarehouseProps) {
  const c = r.config;
  const [order, setOrder] = useOrder(account, "warehouse", c, initialOrder);
  const [filterState, set] = useState<Filter>(noFilter);
  const [view, highlight] = useState<View>("全部");
  const [choosing, enable] = useState(false);
  const [advanced, expand] = useState(false);
  const [includeMax, keepMax] = useState(true);
  const [keepRta, showRta] = useState(false);
  const f = useMemo(
    () =>
      choosing
        ? {
            ...filterState,
            hideEquipped: true,
            hideRta: !keepRta,
            hideMax: !includeMax,
          }
        : filterState,
    [choosing, includeMax, keepRta, filterState],
  );
  const revision = r.review.revision;
  const marks = useMemo(() => new Set(r.marks), [r.marks]);
  const cells = useMemo(
    () => warehouse(r.items, f, order),
    [r.items, f, order],
  );
  const [prev, compare] = useState<{
    order: Order;
    revision: number;
    ids: Map<number, string>;
  }>();
  const groups = useMemo(() => {
    const seen = new Set(
      r.items.filter((x) => x.kind === "符文").map((x) => x.group),
    );
    return [...gameGroups, "未知"].filter((s) => seen.has(s));
  }, [r.items]);
  const counts = goals.map(
    (n) => cells.filter(({ g }) => candidate(g, n, marks)).length,
  );
  const [goal, setGoal] = useState(
    () => goals[counts.findIndex((n) => n > 0)] ?? 3,
  );
  const [selection, choose] = useState<{ revision: number; ids: string[] }>({
    revision: 0,
    ids: [],
  });
  useEffect(() => {
    if (open) {
      choose({ revision: 0, ids: [] });
      enable(false);
    }
  }, [open]);
  const [pageNo, go] = useState(0);
  const [focus, show] = useState("");
  const eligible = cells.filter(({ g }) => candidate(g, goal, marks));
  const selected = selection.revision === revision ? selection.ids : [];
  const picks = cells.filter(
    ({ g }) => selected.includes(g.id) && trackable(g, goal, marks),
  );
  const last = cells.at(-1)?.position ?? 0;
  const pages = Math.max(1, Math.ceil(last / pageSize));
  const page = Math.min(pageNo, pages - 1);
  const grid = pageCells(cells, page);
  const preview = useMemo(() => {
    // Cache only the visible ID signatures, never a copy of the full warehouse.
    const cache = new Map<string, string>();
    return (o: Order) => {
      if (o.scheme === "custom")
        return pageSignature(warehouse(r.items, f, o), page);
      const key = [o.key, o.desc, o.stat, o.scheme].join("/");
      if (!cache.has(key))
        cache.set(key, pageSignature(warehouse(r.items, f, o), page));
      return cache.get(key)!;
    };
  }, [r.items, f, page]);
  const visible = grid.flatMap((x) => (x ? [x] : []));
  const pageCandidates = visible.filter(({ g }) => candidate(g, goal, marks));
  const active =
    visible.find((x) => x.g.id === focus) ??
    (choosing ? pageCandidates[0] : visible.find((x) => includes(x.g, view))) ??
    visible[0];
  const overrides = picks.filter(({ g }) => !candidate(g, goal, marks)).length;
  const check = (ids: string[]) => choose({ revision, ids: ids.slice(0, 30) });
  const previous = prev?.revision === revision ? prev : undefined;
  const different = (n: number, id?: string) =>
    !!previous && previous.ids.get(n) !== id;
  const diff = grid.filter((x, i) =>
    different(page * pageSize + i + 1, x?.g.id),
  ).length;
  const evidence = useMemo(() => {
    for (const batch of r.review.sessions) {
      const matches = matchingSchemes(batch, r.items, order);
      if (matches !== null) return { number: batch.number, matches };
    }
    return null;
  }, [r, order]);
  const matches = evidence?.matches;
  const similar = distinctSchemes(order, false).filter((s) =>
    matches?.includes(s),
  );
  const next =
    cells.find(
      (x) => x.position > (page + 1) * pageSize && includes(x.g, view),
    ) ?? cells.find((x) => includes(x.g, view));
  function reorder(next: Order) {
    compare({
      revision,
      order,
      ids: new Map(cells.map((x) => [x.position, x.g.id])),
    });
    // Keep the exact physical page and selected IDs when comparing alternatives.
    const n = visible.find((x) => x.g.id === focus)?.position;
    go(page);
    setOrder(next);
    if (n)
      show(
        warehouse(r.items, f, next).find((x) => x.position === n)?.g.id ?? "",
      );
  }
  function selectView(next: View) {
    highlight(next);
    show("");
    if (next !== "全部" && !visible.some(({ g }) => includes(g, next))) {
      go(cellPage(cells.find(({ g }) => includes(g, next))?.position ?? 1));
    }
  }
  function toggle(g: Row) {
    show(g.id);
    if (!choosing || open || !trackable(g, goal, marks)) return;
    check(
      selected.includes(g.id)
        ? selected.filter((id) => id !== g.id)
        : [...selected, g.id],
    );
  }
  function filter(change: Partial<Filter>) {
    compare(undefined);
    check([]);
    go(0);
    show("");
    highlight("全部");
    set({ ...filterState, ...change });
  }
  function extra(i: number, change: Partial<StatRange>) {
    filter({
      extra: f.extra.map((v, j) => (i === j ? { ...v, ...change } : v)),
    });
  }
  return (
    <section className="warehouse">
      <div className="toolbar warehouse-head">
        <Sorter c={c} value={order} change={reorder} preview={preview} />
        <Button
          variant="ghost"
          onClick={() => reorder({ ...initialOrder, scheme: "T" })}
          title="按号位分行，强化度升序。同级依次按星级、远古、原品质、套装和 ID 排序。"
        >
          管理页 T ↑
        </Button>
        <Button
          variant="ghost"
          onClick={() => reorder(initialOrder)}
          title="分号位、强化度升序，组合 A"
        >
          默认
        </Button>
      </div>
      <div className="toolbar my-2">
        <select
          aria-label="套装"
          value={f.group}
          onChange={(e) => filter({ group: e.target.value })}
        >
          <option value="">全部套装</option>
          {groups.map((n) => (
            <option key={n}>{n}</option>
          ))}
        </select>
        <div className="slot-strip" aria-label="多选号位">
          <button
            aria-pressed={!f.slots.length}
            onClick={() => filter({ slots: [] })}
          >
            全号位
          </button>
          {[1, 2, 3, 4, 5, 6].map((n) => (
            <button
              key={n}
              aria-label={n + " 号位"}
              aria-pressed={f.slots.includes(n)}
              onClick={() =>
                filter({
                  slots: f.slots.includes(n)
                    ? f.slots.filter((x) => x !== n)
                    : [...f.slots, n],
                })
              }
            >
              {n}
            </button>
          ))}
        </div>
        <select
          aria-label="符文类型"
          value={f.origin}
          onChange={(e) =>
            filter({ origin: e.target.value as Filter["origin"] })
          }
        >
          <option value="all">普通和远古</option>
          <option value="normal">普通符文</option>
          <option value="ancient">远古符文</option>
        </select>
        <Button
          variant="ghost"
          onClick={() => expand(!advanced)}
          aria-expanded={advanced}
        >
          {advanced ? "收起筛选" : "更多筛选"}
          {!!f.sub || !!f.main || f.hideEquipped ? " · 已启用" : ""}
        </Button>
        <Button
          className="ml-auto"
          variant={choosing ? "outline" : "default"}
          disabled={open}
          onClick={() => {
            enable(!choosing);
            go(0);
            show("");
            compare(undefined);
            highlight("全部");
            check([]);
          }}
        >
          {open ? "上批等待中" : choosing ? "退出选批" : "选批强化"}
        </Button>
      </div>
      {advanced && (
        <div className="filters">
          <div className="toolbar">
            <StatPicker
              c={c}
              name="全部主属性"
              value={f.main}
              change={(main) => filter({ main })}
            />
            <StatPicker
              c={c}
              name="全部副属性"
              value={f.sub}
              change={(sub) => {
                filter({ sub, min: "", max: "", extra: [] });
                if (sub && (order.key === "stat" || order.key === "raw"))
                  setOrder({ ...order, stat: sub });
              }}
            />
            {!!f.sub && (
              <>
                <input
                  aria-label="最低副属性"
                  type="number"
                  min={0}
                  value={f.min}
                  placeholder="最小"
                  onChange={(e) => filter({ min: e.target.value })}
                />
                至
                <input
                  aria-label="最高副属性"
                  type="number"
                  min={0}
                  value={f.max}
                  placeholder="最大"
                  onChange={(e) => filter({ max: e.target.value })}
                />
                <label>
                  <input
                    type="checkbox"
                    checked={f.includeInnate}
                    onChange={(e) =>
                      filter({ includeInnate: e.target.checked })
                    }
                  />{" "}
                  含固有
                </label>
                {f.extra.length < 3 && (
                  <Button
                    variant="ghost"
                    onClick={() =>
                      filter({
                        extra: [...f.extra, { sub: 0, min: "", max: "" }],
                      })
                    }
                  >
                    ＋ 副属性
                  </Button>
                )}
              </>
            )}
            <label>
              <input
                type="checkbox"
                disabled={choosing}
                checked={f.hideEquipped}
                onChange={(e) => filter({ hideEquipped: e.target.checked })}
              />{" "}
              隐藏已装备
            </label>
            <Button variant="ghost" onClick={() => filter(noFilter)}>
              清除筛选
            </Button>
          </div>
          {f.extra.map((v, i) => (
            <div className="toolbar mt-2" key={i}>
              <span>同时满足</span>
              <StatPicker
                c={c}
                name={"副属性 " + (i + 2)}
                value={v.sub}
                change={(sub) => extra(i, { sub, min: "", max: "" })}
              />
              <input
                aria-label={"副属性 " + (i + 2) + " 最小"}
                type="number"
                min={0}
                placeholder="最小"
                value={v.min}
                onChange={(e) => extra(i, { min: e.target.value })}
              />
              至
              <input
                aria-label={"副属性 " + (i + 2) + " 最大"}
                type="number"
                min={0}
                placeholder="最大"
                value={v.max}
                onChange={(e) => extra(i, { max: e.target.value })}
              />
              <Button
                variant="ghost"
                onClick={() =>
                  filter({ extra: f.extra.filter((_, j) => i !== j) })
                }
              >
                移除
              </Button>
            </div>
          ))}
        </div>
      )}
      <div className="inventory-tabs">
        {views
          .filter((k) => k !== "RTA 需求" || r.tracking)
          .map((k) => {
            const count = cells.filter((x) => includes(x.g, k)).length;
            return (
              <button
                key={k}
                aria-pressed={k === view}
                onClick={() => selectView(k)}
                className={k.endsWith("出售") ? "sell" : ""}
                disabled={!count && view !== k}
              >
                {k} <b>{count}</b>
              </button>
            );
          })}
      </div>
      {choosing && !open && (
        <>
          <div className="toolbar batch-visibility">
            <small>选批已隐藏装备中的符文</small>
            <label>
              <input
                type="checkbox"
                checked={keepRta}
                onChange={(e) => {
                  showRta(e.target.checked);
                  filter({});
                }}
              />{" "}
              显示仅 RTA 装备（占位）
            </label>
            <label>
              <input
                type="checkbox"
                checked={includeMax}
                onChange={(e) => {
                  keepMax(e.target.checked);
                  filter({});
                }}
              />{" "}
              显示 +15（占位）
            </label>
          </div>
          <div className="toolbar review-tools">
            <select
              value={goal}
              aria-label="目标强化档位"
              onChange={(e) => {
                check([]);
                setGoal(+e.target.value);
              }}
            >
              {goals.map((n, i) => (
                <option key={n} value={n}>
                  +{n} · 建议 {counts[i]} 枚
                </option>
              ))}
            </select>
            <Button
              variant="outline"
              disabled={!pageCandidates.length || picks.length >= 30}
              onClick={() =>
                check([
                  ...new Set([
                    ...selected,
                    ...pageCandidates.map((x) => x.g.id),
                  ]),
                ])
              }
            >
              选本屏建议
            </Button>
            <Button
              variant="outline"
              disabled={!eligible.length}
              onClick={() => {
                check(eligible.slice(0, 30).map((x) => x.g.id));
                go(cellPage(eligible[0].position));
              }}
            >
              选前 {Math.min(30, eligible.length)} 枚
            </Button>
            <Button
              variant="ghost"
              disabled={!picks.length}
              onClick={() => check([])}
            >
              清空
            </Button>
            <Button
              className="ml-auto"
              disabled={busy || !picks.length}
              onClick={() =>
                plan(
                  goal,
                  picks.map(({ g, position }) => ({ id: g.id, position })),
                )
              }
            >
              <Clock3 /> 等待结果 · {picks.length}/30
            </Button>
          </div>
          <Cost
            roster={r.roster}
            levels={picks.map((x) => x.g.level)}
            goal={goal}
          />
          <p>点格勾选，按 ID 跟踪。改筛选会清空勾选，换排序会重新计算格位。</p>
          {!!selection.ids.length && selection.revision !== revision && (
            <p className="caution">仓库有更新，原勾选已失效。</p>
          )}
          {!!overrides && (
            <p className="caution">
              {overrides} 枚与强化建议或档位不同，请核对。
            </p>
          )}
          {!!picks.length && (
            <div className="picked-list">
              已选{" "}
              {picks.map(({ g, position }) => (
                <button
                  key={g.id}
                  onClick={() => {
                    show(g.id);
                    go(cellPage(position));
                  }}
                >
                  #{position}
                </button>
              ))}
            </div>
          )}
        </>
      )}
      {matches &&
        similar.length > 0 &&
        similar.length < distinctSchemes(order, false).length && (
          <div className="order-hint">
            第 {evidence?.number} 批 · 与 SWEX 提交顺序相符
            {similar.map((s) => (
              <button key={s} onClick={() => reorder({ ...order, scheme: s })}>
                {s}
              </button>
            ))}
            <small>仅在当时按仓库顺序选择时有参考价值。</small>
          </div>
        )}
      <div className="toolbar warehouse-pages">
        <p className="mr-auto">
          {previous ? (
            <button
              title={orderLabel(previous.order, false)}
              onClick={() => reorder(previous.order)}
            >
              与上种相比，本屏 {diff} 格变化 · 切回
            </button>
          ) : (
            "≈ 同值预排，出售前核对属性"
          )}
        </p>
        {view !== "全部" && next && cellPage(next.position) !== page && (
          <Button variant="ghost" onClick={() => go(cellPage(next.position))}>
            下个匹配屏
          </Button>
        )}
        <Button
          variant="ghost"
          disabled={!page}
          aria-label="上一屏"
          onClick={() => go(page - 1)}
        >
          <ChevronLeft />
        </Button>
        <select
          aria-label="跳转到行"
          value={page}
          onChange={(e) => go(+e.target.value)}
        >
          {Array.from({ length: pages }, (_, i) => (
            <option key={i} value={i}>
              第 {i * 5 + 1}–{Math.min(i * 5 + 5, Math.ceil(last / 8)) || 1} 行
            </option>
          ))}
        </select>
        <Button
          variant="ghost"
          disabled={page + 1 >= pages}
          aria-label="下一屏"
          onClick={() => go(page + 1)}
        >
          <ChevronRight />
        </Button>
      </div>
      {!cells.length && <p className="my-5">没有符合条件的符文</p>}
      <div className="rune-board">
        {grid.map((cell, i) => {
          const position = page * pageSize + i + 1;
          if (!cell)
            return (
              <div
                className="slot-gap"
                aria-label={"号位间留空 " + position}
                key={"blank" + i}
              />
            );
          const { g, tie } = cell;
          const on = choosing && !open && selected.includes(g.id);
          const action = marks.has(g.id) ? "保护" : g.action;
          const color = on
            ? "picked"
            : !includes(g, view)
              ? "dim"
              : action === "出售"
                ? "discard"
                : action === "强化"
                  ? choosing && !candidate(g, goal, marks)
                    ? ""
                    : "pickable"
                  : action === "保留"
                    ? "kept"
                    : "neutral";
          return (
            <button
              key={g.id}
              aria-pressed={choosing ? on : undefined}
              className={[
                "rune-cell",
                color,
                g.id === active?.g.id ? "focused" : "",
                different(position, g.id) ? "changed" : "",
              ].join(" ")}
              title={[
                location(position, 8),
                title(g),
                g.id,
                ranks[g.quality],
                label(c, g.main) + " +" + g.value,
                subString(g, c),
                g.reasons.join("，"),
              ].join("　")}
              onClick={() => toggle(g)}
            >
              <span>
                #{position}
                {tie ? "≈" : ""}
                {g.rta && (
                  <i className="wide-only">{g.rta.trial ? "试升" : "RTA"}</i>
                )}
                {on ? (
                  <Check />
                ) : (
                  <i className={g.ancient ? "ancient" : ""}>{originName(g)}</i>
                )}
              </span>
              <b>
                {g.group}
                {g.slot} +{g.level}
                <i className="id-end"> · {g.id.split("-").at(-1)?.slice(-4)}</i>
              </b>
              <small>
                {order.key === "stat" ||
                order.key === "raw" ||
                order.key === "grade"
                  ? displayKey(g, order, c)
                  : statHint(g, order)}
              </small>
              <small>
                {action !== "保护" && (
                  <i className="wide-only">{ranks[g.quality]} · </i>
                )}
                {cellLabel(g, marks.has(g.id))}
              </small>
            </button>
          );
        })}
      </div>
      {active && (
        <Focus
          c={c}
          g={active.g}
          position={
            "#" + active.position + " · " + location(active.position, 8)
          }
        />
      )}
    </section>
  );
}
