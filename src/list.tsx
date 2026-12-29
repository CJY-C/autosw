import { RollPanel, rollSummary } from "./rolls";
import { eligible } from "./automation";
import { useState } from "react";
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
            {badge(g.action)}
            <h1 className="mt-2">
              {fmt(g.score)} <small> / 评分线 {g.cut}</small>
            </h1>
          </div>
          {c.high_standard.enabled && g.effective_pct != null && (
            <div>
              多属性效率 {g.effective_pct.toFixed(1)}%
              <small>高标准 · 研磨前</small>
            </div>
          )}
          {(g.potential != null || g.action === "强化") && (
            <div>
              {g.potential != null && "潜力上限 " + fmt(g.potential)}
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
                ({Number(s.base.toFixed(2))} + {s.grind} 研磨) ÷ {m?.avg ?? "?"}{" "}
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
  enqueue,
}: {
  report: Report;
  page: number;
  mark: (ids: string[]) => void;
  download: (s: string) => void;
  initial: string;
  enqueue: (ids: string[]) => void;
}) {
  const [q, query] = useState(""),
    [group, setGroup] = useState(""),
    [action, choose] = useState(initial),
    [sort, order] = useState("高分优先"),
    [marked, only] = useState(false),
    [rollFilter, setRollFilter] = useState(""),
    [pageNo, go] = useState(0);
  const [selected, check] = useState<string[]>([]),
    [focus, show] = useState("");
  const c = r.config,
    marks = new Set(r.marks),
    sel = new Set(selected);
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
            : sort === "强化等级"
              ? g.level
              : sort === "潜力优先"
                ? (g.potential ?? -1)
                : (g.score ?? -1);
  rows.sort((a, b) => (by(b) - by(a)) * (sort === "低分优先" ? -1 : 1));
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
            "高分优先",
            "低分优先",
            "强化等级",
            "潜力优先",
            ...(page === 2
              ? []
              : ["满跳优先", "连跳优先", "速度优先", "多属性效率优先"]),
          ].map((x) => (
            <option key={x}>{x}</option>
          ))}
        </select>
        {page !== 2 && (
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
          onClick={() => download(csv(active.length ? active : rows, c))}
        >
          <Download />
          导出 {active.length || rows.length} 件
        </Button>
      </div>
      {!!active.length && (
        <div className="toolbar mb-3">
          已选 {active.length} 件
          {page !== 2 && (
            <Button
              disabled={active.length > 3 || !active.every(eligible)}
              title="仅限 1 至 3 枚低于 +12、未研磨的强化候选。+15 可在批量复评中跟踪"
              onClick={() => enqueue(active.map((g) => g.id))}
            >
              加入自动化
            </Button>
          )}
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
