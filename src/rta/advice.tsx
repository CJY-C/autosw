import { Button } from "../button";
import { Report, Row, title, label, ranks, roleNames } from "../types";
import {
  Advice,
  Apply,
  Plan,
  Request,
  Tracked,
  statNames,
  delta,
  statsText,
  labelTarget,
  speedFor,
} from "./model";
import { TowerNote } from "./pace";
import type { Lookups } from "./planner";

type Props = Lookups & {
  r: Report;
  advice: Advice;
  active?: Tracked;
  actions?: Apply;
};
const money = (n: number | null) => (n == null ? "未知" : n.toLocaleString());
const rune = (g?: Row) =>
  g
    ? (g.kind === "神器" ? g.group + "神器" : title(g)) +
      " +" +
      g.level +
      " · #" +
      g.id.split("-")[1]
    : "记录缺失";
export function Resources({
  r,
  advice: a,
  owners,
  byId,
  active,
  actions,
}: Props) {
  const trials = a.needs.filter((n) => n.trial);
  const inventory = new Map(r.roster.crafts.map((c) => [c.id, c]));
  const used = new Map<string, number>();
  for (const w of a.work) used.set(w.stack, (used.get(w.stack) ?? 0) + 1);
  const stocked = new Map((r.review.sales ?? []).map((s) => [s.row.id, s]));
  const next = a.next_cost + a.trial_cost;
  return (
    <div className="rta-resources">
      <div className="rta-line budget-row">
        <span>
          入选符文升一档 <b>{money(a.next_cost)}</b>
        </span>
        <span>
          试升 <b>{money(a.trial_cost)}</b>
        </span>
        {a.purchases.length > 0 && (
          <span>
            回购 <b>{money(a.buy_cost)}</b>
          </span>
        )}
        {a.stock_mana != null && (
          <span>
            估算余量{" "}
            <b className={a.stock_mana < next + a.buy_cost ? "unmet" : ""}>
              {money(a.stock_mana - next - a.buy_cost)}
            </b>
          </span>
        )}
      </div>
      <small>
        蓝水按当前方案的下一档和回购价合计，包含受保护的入选符文。回购可能改变方案，石头加工另计。余额以整仓为准。
      </small>
      <details className="rta-fold" open={!!active || trials.length > 0}>
        <summary>
          去留与试升 · {a.needs.length - trials.length} 枚入选 · {trials.length}{" "}
          枚试升
        </summary>
        {!a.needs.length && <p>没有符合条件的符文。请查看号位和套装缺口。</p>}
        {a.needs.map((n) => {
          const g = byId.get(n.id);
          return (
            <div key={n.id} className="use-row">
              <div>
                <b>
                  {owners.get(n.unit) ?? n.unit} · {n.trial ? "试升" : "入选"}
                </b>
                <div>{rune(g)}</div>
                {g && (
                  <small>
                    {label(r.config, g.main)} {g.value} ·{" "}
                    {g.subs
                      .map(
                        (s) =>
                          label(r.config, s.code) + " " + (s.base + s.grind),
                      )
                      .join(" / ")}
                  </small>
                )}
                {(n.trial ||
                  n.reason.includes("尚未配齐") ||
                  n.reason.includes("放宽强化度")) && <small>{n.reason}</small>}
                {active &&
                  g &&
                  (g.action === "复核" || g.action === "保护") && (
                    <small className="need-note">
                      {g.reasons
                        .filter((line) => line !== n.reason)
                        .slice(0, 2)
                        .join(" · ")}
                    </small>
                  )}
              </div>
              <div className="use-actions">
                <b>
                  {active && g
                    ? g.action + (g.target ? " +" + g.target : "")
                    : n.stage
                      ? "下档 +" + n.stage
                      : "成品"}
                </b>
                {n.mana > 0 && <small>{money(n.mana)} 蓝水</small>}
                {actions && active && g?.kind !== "神器" && (
                  <button
                    title="移出目标候选，恢复单枚去留规则"
                    className="rta-link"
                    disabled={actions.saving}
                    onClick={() =>
                      actions.apply({
                        ...active.settings,
                        excluded: [...active.settings.excluded, n.id],
                      })
                    }
                  >
                    排除这枚
                  </button>
                )}
              </div>
            </div>
          );
        })}
      </details>
      <details className="rta-fold" open={a.purchases.length > 0}>
        <summary>
          回购比较 · {a.purchases.length} 枚 · 预算 {money(a.budget)}
        </summary>
        {a.purchases.length > 0 ? (
          <p>
            整组回购后预计配齐 {a.buy_complete} 只，{a.buy_met}{" "}
            只达标。仍需在游戏重新核对价格和可用性。
          </p>
        ) : (
          <p>
            暂无预算内能补缺的已确认组合。在游戏打开回购列表后，助手会按最新记录重算。
          </p>
        )}
        {(a.unknown_prices > 0 || a.over_budget > 0) && (
          <small>
            未核价 {a.unknown_prices} 枚 · 缺少预算或超出预算 {a.over_budget} 枚
          </small>
        )}
        {a.purchases.map((b) => (
          <div className="use-row" key={b.id}>
            <div>
              <b>
                {owners.get(b.unit)} · {rune(stocked.get(b.id)?.row)}
              </b>
              <small>
                {statNames
                  .map((s, i) =>
                    b.before?.[i] === b.after[i]
                      ? null
                      : s +
                        " " +
                        b.after[i] +
                        (b.before
                          ? " (" + delta(b.after[i] - b.before[i]) + ")"
                          : ""),
                  )
                  .filter(Boolean)
                  .join(" · ") || "配齐所需套装"}
              </small>
            </div>
            <b>{money(b.price)} 蓝水</b>
          </div>
        ))}
      </details>
      <details
        className="rta-fold"
        open={!!active || a.work.some((x) => !x.optional)}
      >
        <summary>精炼与宝石 · 已分配 {a.work.length} 颗</summary>
        {a.craft_note && <p className="rta-warn">{a.craft_note}</p>}
        <p>
          按下列顺序试算，面板范围为同一魔灵累计使用后的最低、最高结果。优先补缺，每个堆叠只按库存分配。
        </p>
        {!a.work.length && !a.craft_note && (
          <small>当前库存没有匹配且收益足够的材料。</small>
        )}
        {a.work.map((w, i) => {
          const c = inventory.get(w.stack),
            g = byId.get(w.id);
          if (!c || !g) return null;
          return (
            <div className="work-row" key={i}>
              <div className="rta-line">
                <b>
                  {i + 1} · {owners.get(w.unit)} · {rune(g)}
                </b>
                <span className={w.optional ? "rta-tag" : "met"}>
                  {w.optional ? "可选提升" : "补缺"}
                </span>
              </div>
              <div>
                {ranks[c.quality]}
                {c.ancient ? "远古" : ""}
                {c.group}
                {c.gem ? "宝石" : "精炼石"} · {label(r.config, w.from)}{" "}
                {w.before} →{" "}
                <b>
                  {label(r.config, c.code)} {w.after.join("～")}
                </b>
              </div>
              <small>
                材料 #{w.stack} · 已分 {used.get(w.stack)} / {c.amount} ·{" "}
                {c.gem && w.from !== c.code
                  ? "不同属性转换会替换原词条及精炼。"
                  : ""}
                材料范围 {c.range.join("～")}
              </small>
              <small>
                累计面板　
                {statNames
                  .map(
                    (s, k) =>
                      s +
                      " " +
                      w.low[k] +
                      (w.low[k] === w.high[k] ? "" : "～" + w.high[k]),
                  )
                  .join(" · ")}
              </small>
            </div>
          );
        })}
      </details>
    </div>
  );
}

export function Adopt({
  r,
  plan,
  request,
  actions,
  owners,
  byId,
}: { r: Report; plan: Plan; request: Request; actions: Apply } & Lookups) {
  return (
    <>
      <div className="rta-line adopt-row">
        <Button
          disabled={actions.saving}
          onClick={() => actions.apply({ request, excluded: [] })}
        >
          {r.tracking ? "替换已采用目标" : "采用配装目标"}
        </Button>
        <small>
          {!plan.advice.needs.length && "暂无入选符文，可采用目标等待新装备。"}
          采用后随仓库重算，影响强化与出售建议。仅本机生效。
        </small>
      </div>
      <Resources advice={plan.advice} r={r} byId={byId} owners={owners} />
    </>
  );
}

export function Following({
  r,
  actions,
  byId,
  owners,
}: { r: Report; actions: Apply } & Lookups) {
  const t = r.tracking;
  if (!t)
    return (
      <section className="empty">
        <h2>还没有采用配装目标</h2>
        <p>
          在「试配符文」或「联合配装」里检查需要的符文和材料，然后点「采用配装目标」。
        </p>
      </section>
    );
  const { request: q, excluded } = t.settings;
  return (
    <section>
      <div className="rta-line">
        <h2>
          当前需求 · {t.met} / {q.members.length} 达标
        </h2>
        <Button
          className="ml-auto"
          variant="outline"
          disabled={actions.saving}
          onClick={() => actions.apply(null)}
        >
          停用配装目标
        </Button>
      </div>
      <p>
        每次收到整仓或强化结果都会重算。停用后恢复单枚规则，已装备、回购与其他保护继续有效。
      </p>
      <small>
        {q.arena ? "普通竞技场节奏" : "RTA"} ·{" "}
        <TowerNote timing={q} roster={r.roster} /> · 队长 {q.leader || 0}%{" "}
        {q.spacing ? " · 依次领先 " + q.spacing : ""}{" "}
      </small>
      {t.error && (
        <p className="rta-warn">{t.error} · 当前目标暂停，请重新试配。</p>
      )}
      {t.deferred.length > 0 && (
        <p className="rta-warn">
          配装涉及的 {t.deferred.length}{" "}
          件装备暂缓出售。补齐资料或号位后自动重算。
          <br />
          {t.deferred.join("、")}
        </p>
      )}
      <div className="rta-line my-3">
        {q.members.map((m, i) => (
          <div className="rta-tag" key={m.id}>
            {i + 1} · {owners.get(m.id) ?? m.id} · {roleNames[m.role]} ·{" "}
            {labelTarget(m)}
            {r.roster.members.some(
              (u) => u.id === m.id && speedFor(u, m) === "zero",
            ) && " · 速度 +0"}
            {statsText(m.ideal) && <small>理想 · {statsText(m.ideal)}</small>}
            <small>
              {m.sets.join(" + ") || "不限套装"} ·{" "}
              {m.min
                .map((v, i) => (v ? statNames[i] + " " + v : ""))
                .filter(Boolean)
                .join(" · ") || "无最低面板"}
            </small>
          </div>
        ))}
      </div>
      {excluded.length > 0 && (
        <div className="rta-line my-3">
          <small>已排除，点击恢复</small>
          {excluded.map((id) => (
            <button
              key={id}
              className="rta-pill"
              disabled={actions.saving}
              onClick={() =>
                actions.apply({
                  ...t.settings,
                  excluded: excluded.filter((x) => x !== id),
                })
              }
            >
              {id} ×
            </button>
          ))}
        </div>
      )}
      {!t.error && (
        <Resources
          r={r}
          advice={t.advice}
          byId={byId}
          owners={owners}
          active={t}
          actions={actions}
        />
      )}
    </section>
  );
}
