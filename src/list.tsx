import { RollPanel, rollSummary } from "./rolls";
import { initialOrder, warehouse, noFilter, orderLabel } from "./batch";
import { useOrder } from "./review/sort";
import { useState, useMemo } from "react";
import {
  Search,
  Download,
  X,
  Bookmark,
  ChevronLeft,
  ChevronRight,
} from "lucide-react";
import { Button } from "./button";
import {
  Config,
  Row,
  Report,
  ranks,
  actions,
  label,
  title,
  desc,
  fmt,
  csv,
  assessmentText,
} from "./types";
export const badge = (a: string) => (
  <span className={"badge a" + actions.indexOf(a)}>{a}</span>
);
function Detail({ g, c, close }: { g: Row; c: Config; close: () => void }) {
  return (
    <div className="shade" onClick={close}>
      <article onClick={(e) => e.stopPropagation()}>
        <div className="toolbar">
          <h2 className="mr-auto">
            {title(g)} +{g.level}
          </h2>
          <Button variant="ghost" aria-label="关闭" onClick={close}>
            <X />
          </Button>
        </div>
        <p>
          {g.id}　{g.stars ? g.stars + "★ " : ""}
          {ranks[g.quality]}　{label(c, g.main)} +{g.value}
        </p>
        {g.innate && (
          <p>
            固有属性　{label(c, g.innate[0])} +{g.innate[1]}
          </p>
        )}
        <div className="summary my-6">
          <div>
            {badge(g.action)}{" "}
            {g.kind === "符文" &&
              g.assessment &&
              "品质评估 · " + assessmentText(g)}
            <h1 className="mt-2">
              {fmt(g.score)} <small> / 评分线 {g.cut}</small>
            </h1>
          </div>
          {c.high_standard.enabled && g.effective_pct != null && (
            <div>
              多属性效率 {g.effective_pct.toFixed(1)}%
              <small>高标准 · 精炼前</small>
            </div>
          )}
          {(g.potential != null || g.action === "强化") && (
            <div>
              {g.potential != null && "强化上限 " + fmt(g.potential)}
              {g.action === "强化" && <small>建议强化至 +{g.target}</small>}
            </div>
          )}
        </div>
        {g.reasons.map((r, i) => (
          <p key={i}>• {r}</p>
        ))}
        <RollPanel g={g} c={c} />
        <h2 className="mt-6">得分明细</h2>
        {g.subs.map((s, i) => {
          const m = c.metrics[s.code];
          return (
            <div key={i} className="breakdown">
              <b>
                {label(c, s.code)} {s.converted ? "· 已转换" : ""}
              </b>
              <strong>{fmt(g.parts[i])}</strong>
              <small>
                ({Number(s.base.toFixed(2))} + {s.grind} 精炼) ÷ {m?.avg ?? "?"}{" "}
                × {m?.weight ?? "?"}
              </small>
            </div>
          );
        })}
        {g.potential != null && (
          <p className="mt-5">
            潜力按剩余强化次数和最高单次得分估算。请在游戏中核对装备。
          </p>
        )}
      </article>
    </div>
  );
}
export function Items({
  report: r,
  page,
  mark,
  download,
  initial,
  account,
}: {
  report: Report;
  page: number;
  mark: (ids: string[]) => void;
  download: (s: string) => void;
  initial: string;
  account: string;
}) {
  const [q, query] = useState(""),
    [group, setGroup] = useState(""),
    [action, choose] = useState(initial),
    [sort, order] = useState(page === 2 ? "高分优先" : "仓库顺序"),
    [origin, pickOrigin] = useState(""),
    [level, setLevel] = useState(""),
    [marked, only] = useState(false),
    [rollFilter, setRollFilter] = useState(""),
    [pageNo, go] = useState(0);
  const [selected, check] = useState<string[]>([]),
    [focus, show] = useState("");
  const c = r.config,
    marks = new Set(r.marks),
    sel = new Set(selected);
  const [scheme] = useOrder(account, "warehouse", r.config, initialOrder);
  const positions = useMemo(
    () =>
      new Map(
        warehouse(r.items, noFilter, scheme).map((x) => [x.g.id, x.position]),
      ),
    [r.items, scheme],
  );
  const base = r.items.filter((g) =>
    page === 1
      ? g.kind === "符文"
      : page === 2
        ? g.kind === "神器"
        : page === 3
          ? g.action === "强化"
          : page === 4
            ? g.action === "出售"
            : true,
  );
  const groups = [...new Set(base.map((g) => g.group))];
  const rows = base.filter(
    (g) =>
      (!marked || marks.has(g.id)) &&
      (!origin ||
        (g.kind === "符文" && !!g.ancient === (origin === "ancient"))) &&
      (!level || (g.kind === "符文" && g.level === +level)) &&
      (!rollFilter ||
        (!!g.rolls &&
          (rollFilter === "full"
            ? g.rolls.maxed[0] > 0
            : rollFilter === "none"
              ? g.rolls.hits > 0 && g.rolls.maxed[1] === 0
              : rollFilter === "spread"
                ? g.rolls.hits >= 2 && g.rolls.chain[1] === 1
                : g.rolls.chain[0] >= +rollFilter))) &&
      (!group || g.group === group) &&
      (!action || g.action === action) &&
      (!q ||
        [
          title(g),
          g.id,
          ranks[g.quality],
          label(c, g.main),
          desc(g, c),
          "+" + g.level,
        ]
          .join(" ")
          .includes(q.trim())),
  );
  const by = (g: Row) =>
    sort === "多属性效率优先"
      ? (g.effective_pct ?? -1)
      : sort === "满跳优先"
        ? (g.rolls?.maxed[0] ?? -1)
        : sort === "连跳优先"
          ? (g.rolls?.chain[0] ?? -1)
          : sort === "速度优先"
            ? (g.subs.find((s) => s.code === 8)?.base ?? -1)
            : sort === "强化度降序" || sort === "强化度升序"
              ? g.level
              : sort === "潜力优先"
                ? (g.potential ?? -1)
                : (g.score ?? -1);
  const pos = (g: Row) => positions.get(g.id) ?? Number.MAX_SAFE_INTEGER;
  rows.sort((a, b) =>
    sort === "仓库顺序"
      ? pos(a) - pos(b)
      : sort === "满精炼得分"
        ? (b.grind?.max_score ?? -1) - (a.grind?.max_score ?? -1)
        : (by(b) - by(a)) *
          (sort === "低分优先" || sort === "强化度升序" ? -1 : 1),
  );
  const max = Math.max(0, Math.ceil(rows.length / 40) - 1),
    idx = Math.min(max, pageNo),
    slice = rows.slice(idx * 40, idx * 40 + 40);
  const detail = r.items.find((g) => g.id === focus);
  const active = rows.filter((g) => sel.has(g.id));
  function tag(add: boolean) {
    for (const g of active) {
      if (add) marks.add(g.id);
      else marks.delete(g.id);
    }
    mark([...marks]);
    check([]);
  }
  return (
    <section className="list">
      <div className="toolbar mb-4" onChange={() => go(0)}>
        <label className="search">
          <Search />
          <input
            placeholder="搜索词条、位置、编号…"
            value={q}
            onChange={(e) => query(e.target.value)}
          />
        </label>
        <select value={group} onChange={(e) => setGroup(e.target.value)}>
          <option value="">全部类别</option>
          {groups.map((g) => (
            <option key={g}>{g}</option>
          ))}
        </select>
        {page < 3 && (
          <select value={action} onChange={(e) => choose(e.target.value)}>
            <option value="">全部建议</option>
            {actions.map((a) => (
              <option key={a}>{a}</option>
            ))}
          </select>
        )}
        <select value={sort} onChange={(e) => order(e.target.value)}>
          {[
            ...(page === 2 ? [] : ["仓库顺序", "满精炼得分"]),
            "高分优先",
            "低分优先",
            "强化度升序",
            "强化度降序",
            "潜力优先",
            ...(page === 2
              ? []
              : ["满跳优先", "连跳优先", "速度优先", "多属性效率优先"]),
          ].map((x) => (
            <option key={x}>{x}</option>
          ))}
        </select>
        {page !== 2 && (
          <>
            <select
              aria-label="筛选符文类型"
              value={origin}
              onChange={(e) => pickOrigin(e.target.value)}
            >
              <option value="">全部类型</option>
              <option value="normal">普通符文</option>
              <option value="ancient">远古符文</option>
            </select>
            <select
              aria-label="筛选符文强化度"
              value={level}
              onChange={(e) => setLevel(e.target.value)}
            >
              <option value="">全部强化度</option>
              {Array.from({ length: 16 }, (_, i) => (
                <option key={i} value={i}>
                  +{i}
                </option>
              ))}
            </select>
            <select
              aria-label="筛选强化表现"
              value={rollFilter}
              onChange={(e) => setRollFilter(e.target.value)}
            >
              <option value="">全部强化表现</option>
              <option value="full">至少 1 次满跳</option>
              <option value="none">确定无满跳</option>
              <option value="2">至少 2 连跳</option>
              <option value="3">至少 3 连跳</option>
              <option value="4">4 连跳</option>
              <option value="spread">多跳但没有连跳</option>
            </select>
          </>
        )}
        <Button
          variant={marked ? "default" : "outline"}
          onClick={() => {
            only(!marked);
            go(0);
          }}
        >
          <Bookmark />
          已标记
        </Button>
        <Button
          className="ml-auto"
          variant="outline"
          disabled={!rows.length}
          onClick={() =>
            download(csv(active.length ? active : rows, c, positions))
          }
        >
          <Download />
          导出 {active.length || rows.length} 件
        </Button>
      </div>
      {sort === "仓库顺序" && (
        <small>
          全仓预排 · {orderLabel(scheme, false)}
          。格位按未筛选的全仓计算，出售前请核对属性。
        </small>
      )}
      {!!active.length && (
        <div className="toolbar mb-3">
          已选 {active.length} 件
          <Button variant="outline" onClick={() => tag(true)}>
            批量标记
          </Button>
          <Button variant="outline" onClick={() => tag(false)}>
            取消标记
          </Button>
          <Button variant="ghost" onClick={() => check(rows.map((g) => g.id))}>
            选择全部结果
          </Button>
          <Button variant="ghost" onClick={() => check([])}>
            清空选择
          </Button>
        </div>
      )}
      <table>
        <thead>
          <tr>
            <th>
              <input
                type="checkbox"
                aria-label="选择本页"
                checked={!!slice.length && slice.every((g) => sel.has(g.id))}
                onChange={(e) => {
                  slice.forEach((g) =>
                    e.target.checked ? sel.add(g.id) : sel.delete(g.id),
                  );
                  check([...sel]);
                }}
              />
            </th>
            <th>装备 / 品质</th>
            <th>主属性</th>
            <th>副属性</th>
            <th>得分</th>
            <th>建议</th>
          </tr>
        </thead>
        <tbody>
          {slice.map((g) => (
            <tr key={g.id} onClick={() => show(g.id)}>
              <td onClick={(e) => e.stopPropagation()}>
                <input
                  type="checkbox"
                  aria-label={g.id}
                  checked={sel.has(g.id)}
                  onChange={(e) => {
                    if (e.target.checked) sel.add(g.id);
                    else sel.delete(g.id);
                    check([...sel]);
                  }}
                />
              </td>
              <td className="whitespace-nowrap">
                <b>
                  {marks.has(g.id) && "★ "}
                  {title(g)} +{g.level}
                </b>
                <small>
                  {sort === "仓库顺序" &&
                    positions.has(g.id) &&
                    "#" + positions.get(g.id) + " · "}
                  {ranks[g.quality]} · {g.id.split("-")[1]}
                </small>
              </td>
              <td>
                {label(c, g.main)} +{g.value}
              </td>
              <td className="max-w-72 text-xs text-[#64746d]">
                {desc(g, c)}
                {g.rolls && (
                  <small className="hit-note">{rollSummary(g, c)}</small>
                )}
              </td>
              <td>
                <b>{fmt(g.score)}</b>
                {g.grind && <small>满炼 {fmt(g.grind.max_score)}</small>}
                {(c.high_standard.enabled || sort === "多属性效率优先") &&
                  g.effective_pct != null && (
                    <small title="多属性效率">
                      {g.effective_pct.toFixed(1)}%
                    </small>
                  )}
              </td>
              <td>
                {badge(g.action)}
                {g.action === "强化" && " +" + g.target}
                {g.rta && (
                  <small className="strong-hit" title={g.rta.reason}>
                    {g.rta.trial ? "RTA 试升" : "RTA 入选"}
                  </small>
                )}
                {g.assessment && g.kind === "符文" && (
                  <small>{assessmentText(g)}</small>
                )}
                {g.grind?.required && (
                  <small>{g.grind.stock?.verdict ?? "需精炼"}</small>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {!slice.length && <p className="text-center py-14">没有符合条件的装备</p>}
      <div className="toolbar mt-4">
        <p className="mr-auto">共 {rows.length} 件 · 点击装备查看得分明细</p>
        <Button variant="outline" disabled={!idx} onClick={() => go(idx - 1)}>
          <ChevronLeft />
        </Button>
        {idx + 1} / {max + 1}
        <Button
          variant="outline"
          disabled={idx >= max}
          onClick={() => go(idx + 1)}
        >
          <ChevronRight />
        </Button>
      </div>
      {detail && <Detail g={detail} c={c} close={() => show("")} />}
    </section>
  );
}
