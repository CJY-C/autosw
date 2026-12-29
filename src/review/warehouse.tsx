import { useEffect, useMemo, useState } from "react";
import {
  ArrowRightLeft,
  Check,
  ChevronLeft,
  ChevronRight,
  Clock3,
} from "lucide-react";
import { Button } from "../button";
import { Report, Row, ranks } from "../types";
import {
  candidate,
  goals,
  displayKey,
  Filter,
  StatRange,
  initialOrder,
  location,
  noFilter,
  trackable,
  warehouse,
} from "../batch";
import { useOrder, Focus, Sorter, StatPicker, subString } from "./shared";

type Pick = { id: string; position: number };
type WarehouseProps = {
  account: string;
  r: Report;
  open: boolean;
  busy: boolean;
  plan: (goal: number, picks: Pick[]) => void;
};
export function Warehouse({ account, r, open, busy, plan }: WarehouseProps) {
  const c = r.config;
  const [order, setOrder] = useOrder(account, "warehouse", c, initialOrder);
  const [f, set] = useState<Filter>(noFilter);
  const marks = useMemo(() => new Set(r.marks), [r.marks]);
  const [swaps, adjust] = useState<[string, string][]>([]);
  const [editing, calibrate] = useState(false);
  const [from, grab] = useState("");
  const [highlight, highlightSales] = useState(false);
  useEffect(() => {
    adjust([]);
    grab("");
    calibrate(false);
  }, [r.review.revision]);
  const cells = useMemo(
    () => warehouse(r.items, f, order, swaps),
    [r.items, f, order, swaps],
  );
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
  const [pageNo, go] = useState(0);
  const [focus, show] = useState("");
  const groups = useMemo(
    () => [
      ...new Set(r.items.filter((x) => x.kind === "符文").map((x) => x.group)),
    ],
    [r.items],
  );
  const eligible = cells.filter(({ g }) => candidate(g, goal, marks));
  const revision = r.review.revision;
  const selected = selection.revision === revision ? selection.ids : [];
  const picks = cells.filter(
    ({ g }) => selected.includes(g.id) && trackable(g, goal, marks),
  );
  const page = Math.min(pageNo, Math.max(0, Math.ceil(cells.length / 40) - 1));
  const visible = cells.slice(page * 40, page * 40 + 40);
  const pageCandidates = visible.filter(({ g }) => candidate(g, goal, marks));
  const active =
    visible.find((x) => x.g.id === focus) ?? pageCandidates[0] ?? visible[0];
  const overrides = picks.filter(({ g }) => !candidate(g, goal, marks)).length;
  const check = (ids: string[]) => choose({ revision, ids: ids.slice(0, 30) });
  function toggle(g: Row) {
    show(g.id);
    if (editing) {
      if (!from) grab(g.id);
      else {
        if (from !== g.id) adjust([...swaps, [from, g.id]]);
        grab("");
      }
      return;
    }
    if (open || highlight || !trackable(g, goal, marks)) return;
    check(
      selected.includes(g.id)
        ? selected.filter((id) => id !== g.id)
        : [...selected, g.id],
    );
  }
  function reset() {
    adjust([]);
    grab("");
    calibrate(false);
    check([]);
    go(0);
    show("");
  }
  function extra(i: number, change: Partial<StatRange>) {
    filter({
      extra: f.extra.map((v, j) => (i === j ? { ...v, ...change } : v)),
    });
  }
  function filter(change: Partial<Filter>) {
    reset();
    set({ ...f, ...change });
  }
  return (
    <>
      <section>
        <div className="toolbar">
          <h2>对照游戏仓库</h2>
          <b className="mr-auto">{cells.length.toLocaleString()} 枚</b>
          <Sorter
            c={c}
            value={order}
            change={(o) => {
              reset();
              setOrder(o);
            }}
          />
        </div>
        <div className="toolbar mt-3">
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
          <select
            aria-label="号位"
            value={f.slot}
            onChange={(e) => filter({ slot: +e.target.value })}
          >
            <option value={0}>全部号位</option>
            {[1, 2, 3, 4, 5, 6].map((n) => (
              <option value={n} key={n}>
                {n} 号位
              </option>
            ))}
          </select>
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
                  onChange={(e) => filter({ includeInnate: e.target.checked })}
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
        <p className="my-3">
          先在游戏选相同筛选、排序和方向，核对总数与首行。
          {order.key === "acquired"
            ? "获得顺序按符文 ID 推算。"
            : "标有 ≈ 的同值格按 ID 预排，游戏次序可能不同。"}{" "}
          每行 8 枚，包含不可选格。更改条件将清空勾选。
        </p>
        <div className="toolbar review-tools">
          <b>目标</b>
          <select
            value={goal}
            aria-label="目标强化档位"
            onChange={(e) => {
              reset();
              setGoal(+e.target.value);
            }}
          >
            {goals.map((n, i) => (
              <option value={n} key={n}>
                +{n} · 建议 {counts[i]} 枚
              </option>
            ))}
          </select>
          <Button
            variant="outline"
            disabled={
              open ||
              editing ||
              highlight ||
              !pageCandidates.length ||
              picks.length >= 30
            }
            onClick={() =>
              check([
                ...new Set([...selected, ...pageCandidates.map((x) => x.g.id)]),
              ])
            }
          >
            勾选本屏建议
          </Button>
          <Button
            variant="outline"
            disabled={open || editing || highlight || !eligible.length}
            onClick={() => {
              check(eligible.slice(0, 30).map((x) => x.g.id));
              go(Math.floor((eligible[0].position - 1) / 40));
            }}
          >
            选前 {Math.min(30, eligible.length)} 枚建议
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
            disabled={open || busy || editing || highlight || !picks.length}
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
        <p className="mt-2">
          {c.high_standard.enabled ? "高标准" : "基础评分"} ·
          金色为建议强化到本档。点格勾选或取消，需在游戏内自行强化。
          {goal === 15 && " +12 之后只提升主属性。"}
        </p>
        {open && (
          <p className="caution">上批仍在等待，结束后才能建立新批次。</p>
        )}
        {selection.ids.length > 0 && selection.revision !== revision && (
          <p className="caution">仓库已更新，原勾选已失效，请重新核对。</p>
        )}
        {overrides > 0 && (
          <p className="caution">
            手选中有 {overrides} 枚与当前建议或目标档位不同，请核对消耗。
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
                  go(Math.floor((position - 1) / 40));
                }}
              >
                #{position}
              </button>
            ))}
          </div>
        )}
        <div className="toolbar mt-3">
          <b className="mr-auto">
            {cells.length
              ? "第 " +
                (page * 40 + 1) +
                "–" +
                (page * 40 + visible.length) +
                " 格"
              : "没有符合条件的符文"}
          </b>
          <Button
            variant={highlight ? "default" : "ghost"}
            onClick={() => highlightSales(!highlight)}
          >
            {highlight ? "返回选批" : "标出出售"}
          </Button>
          <Button
            variant={editing ? "default" : "outline"}
            onClick={() => {
              calibrate(!editing);
              grab("");
            }}
          >
            <ArrowRightLeft />
            {editing ? "完成校序" : "仓库校序"}
          </Button>
          {!!swaps.length && (
            <Button
              variant="ghost"
              onClick={() => {
                grab("");
                adjust([]);
              }}
            >
              恢复排序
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
            {Array.from(
              { length: Math.max(1, Math.ceil(cells.length / 40)) },
              (_, i) => (
                <option value={i} key={i}>
                  第 {i * 5 + 1}–
                  {Math.min(i * 5 + 5, Math.ceil(cells.length / 8)) || 1} 行
                </option>
              ),
            )}
          </select>
          <Button
            variant="ghost"
            disabled={(page + 1) * 40 >= cells.length}
            aria-label="下一屏"
            onClick={() => go(page + 1)}
          >
            <ChevronRight />
          </Button>
        </div>
        {editing ? (
          <p>
            依次点击两格交换顺序，可跨屏操作。
            {from && "已选 " + from + "，请选择另一格。"}
          </p>
        ) : (
          highlight && (
            <p className="caution">
              红色为本屏建议出售的{" "}
              {
                visible.filter(
                  ({ g }) => g.action === "出售" && !marks.has(g.id),
                ).length
              }{" "}
              枚，保留原格序。请对照属性核实，尤其是同值格。
            </p>
          )
        )}
        <div className="rune-board">
          {visible.map(({ g, position, tie }) => {
            const on = selected.includes(g.id);
            const can = trackable(g, goal, marks);
            return (
              <button
                key={g.id}
                aria-pressed={on}
                className={[
                  "rune-cell",
                  g.id === from
                    ? "picked"
                    : highlight
                      ? g.action === "出售" && !marks.has(g.id)
                        ? "discard"
                        : "dim"
                      : on
                        ? "picked"
                        : candidate(g, goal, marks)
                          ? "pickable"
                          : can
                            ? ""
                            : "dim",
                  g.id === active?.g.id ? "focused" : "",
                ].join(" ")}
                onFocus={() => show(g.id)}
                title={
                  location(position, 8) +
                  "  " +
                  g.id +
                  "  " +
                  subString(g, c) +
                  "  " +
                  g.reasons.join("，")
                }
                onClick={() => toggle(g)}
              >
                <span>
                  #{position}
                  {tie ? " ≈" : ""}
                  {on && <Check />}
                </span>
                <b>
                  {g.group}
                  {g.slot} +{g.level}
                </b>
                <small>{displayKey(g, order, c)}</small>
                <small>
                  <i className="wide-only not-italic">{ranks[g.quality]} · </i>
                  {marks.has(g.id)
                    ? "已标记"
                    : g.action === "强化"
                      ? "强化+" + g.target
                      : g.action}
                </small>
              </button>
            );
          })}
        </div>
        {active && (
          <Focus c={c} g={active.g} position={location(active.position, 8)} />
        )}
      </section>
    </>
  );
}
