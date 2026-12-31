import { SkillLab } from "./skills";
import { useLocal } from "./useLocal";
import { useState } from "react";
import type { Report } from "../types";
import { Button } from "../button";
import { Conditions, Pins, RangeOptions } from "./conditions";
import {
  caps,
  emptyStats,
  initialTiming,
  timingFor,
  fromPanel,
  Member,
  Options,
  setStat,
  speedFor,
  statNames,
  Stats,
  Target,
} from "./model";
import { Lookups } from "./planner";
import { usePlan } from "./usePlan";

export function Ideal({
  account,
  u,
  t,
  r,
  save,
  o,
  change,
  byId,
  preview,
  wishes,
  team,
}: Lookups & {
  account: string;
  u: Member;
  t: Target;
  r: Report;
  save: (t: Target) => void;
  o: Options;
  change: (q: Options) => void;
  preview: () => void;
  wishes: () => void;
  team: () => void;
}) {
  const [plus, extra] = useState(false);
  const [timing] = useLocal("autosw.rta.timing.v1." + account, initialTiming);
  const { plan, pending, error } = usePlan(
    account,
    r.review.revision,
    { ...o, ...timingFor([t.id], timing), members: [t] },
    r.marks,
  );
  const base = u.base;
  if (!base)
    return <p className="rta-warn">该魔灵缺基础属性，请重新导入完整档案。</p>;
  const speed = speedFor(u, t);
  const current = u.arena.panel;
  const b = plan?.team.builds[0];
  const ideal = t.ideal ?? emptyStats();
  const weights = t.weights ?? r.roster.role_weights[t.role];
  const gap = ideal.map((n, i) =>
    b ? Math.max(0, Math.max(t.min[i], n) - b.panel.stats[i]) : 0,
  );
  const satisfied = gap.filter((n) => n > 0).length;
  function shown(v: number | undefined, i: number) {
    if (v === undefined) return "—";
    return plus ? (v >= base![i] ? "+" : "") + (v - base![i]) : v;
  }
  return (
    <>
      <Conditions c={r.config} t={t} u={u} save={save} compact />
      <div className="rta-line ideal-heading">
        <h2>理想面板</h2>
        <div className="rta-switch">
          <button aria-pressed={!plus} onClick={() => extra(false)}>
            总面板
          </button>
          <button aria-pressed={plus} onClick={() => extra(true)}>
            ＋加成
          </button>
        </div>
        <button
          className="rta-link ml-auto"
          disabled={!current}
          onClick={() =>
            current && save({ ...t, ideal: fromPanel(u, t, current) })
          }
        >
          用当前值
        </button>
        <button
          className="rta-link"
          disabled={!b}
          onClick={() => b && save({ ...t, ideal: fromPanel(u, t, b.panel) })}
        >
          用试配值
        </button>
        <button
          className="rta-link"
          onClick={() => save({ ...t, ideal: emptyStats() })}
        >
          清空理想值
        </button>
      </div>
      <small>
        最低线优先。理想值用于比较达标方案，留空则按属性权重继续优化。
        {plus
          ? "本页输入加成值，保存时加上基础值。"
          : "这里填写游戏静态总面板。"}
        战速单独在联合配装里计算。
      </small>
      <div className="ideal-table">
        <table>
          <thead>
            <tr>
              {[
                "属性",
                "基础",
                "RTA 当前",
                "最低线",
                "理想值",
                "仓库试配",
                "还差",
                "权重",
              ].map((x) => (
                <th key={x}>{x}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {statNames.map((name, i) => {
              const zero = i === 3 && speed === "zero";
              const shift = plus ? base[i] : 0;
              const bad = ideal[i] > 0 && ideal[i] < t.min[i];
              return (
                <tr key={i} className={bad ? "ideal-bad" : ""}>
                  <th>{name}</th>
                  <td>{base[i]}</td>
                  <td>{shown(current?.stats[i], i)}</td>
                  {(["min", "ideal"] as const).map((key, k) => {
                    const n = t[key]?.[i] ?? 0;
                    if (zero && n <= base[i])
                      return (
                        <td key={key} className="ideal-ok">
                          +0
                        </td>
                      );
                    return (
                      <td key={key}>
                        <input
                          type="number"
                          aria-label={(k ? "理想" : "最低") + name}
                          min={0}
                          max={caps[i] - shift}
                          aria-invalid={bad}
                          placeholder="—"
                          value={n ? Math.max(0, n - shift) : ""}
                          disabled={caps[i] === shift && n === 0}
                          onChange={(e) =>
                            save(setStat(t, key, i, +e.target.value, shift))
                          }
                        />
                      </td>
                    );
                  })}
                  <td className={!b ? "" : gap[i] ? "ideal-short" : "ideal-ok"}>
                    <b>{shown(b?.panel.stats[i], i)}</b>
                  </td>
                  <td className={!b ? "" : gap[i] ? "ideal-short" : "ideal-ok"}>
                    {!b
                      ? "—"
                      : zero
                        ? "+0"
                        : gap[i] || (ideal[i] || t.min[i] ? "达标" : "—")}
                  </td>
                  <td>
                    <input
                      aria-label={name + "权重"}
                      type="number"
                      min={0}
                      max={5}
                      step={0.1}
                      disabled={i === 3 && speed !== "normal"}
                      value={i === 3 && speed !== "normal" ? 0 : weights[i]}
                      onChange={(e) => {
                        const next = weights.slice() as Stats;
                        next[i] = Math.max(0, Math.min(5, +e.target.value));
                        save({ ...t, weights: next });
                      }}
                    />
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <div className="rta-line my-2">
        {pending ? (
          <span role="status">正在重算整仓…</span>
        ) : error ? (
          <span className="unmet">{error}</span>
        ) : !b ? (
          <button className="unmet" onClick={wishes}>
            尚未配齐六枚，查看自选缺口 →
          </button>
        ) : (
          <span className={satisfied ? "unmet" : "met"}>
            {satisfied
              ? "还有 " + satisfied + " 项未到目标"
              : ideal.some(Boolean) || t.min.some(Boolean)
                ? "已达到填写的目标"
                : "尚未设置数值目标"}{" "}
            · {b.panel.sets.join("＋") || "散件"}
          </span>
        )}
        <button
          className="rta-link ml-auto"
          disabled={!t.weights}
          onClick={() => save({ ...t, weights: null })}
        >
          恢复角色权重
        </button>
        <button
          className="rta-link"
          onClick={() => save({ ...t, min: emptyStats() })}
        >
          清空最低线
        </button>
      </div>
      <details className="rta-fold">
        <summary>候选范围、固定号位与评分依据</summary>
        <RangeOptions options={o} change={change} />
        <Pins u={u} t={t} save={save} byId={byId} />
        <small>
          权重按每次高值强化折算。体力、攻击、防御以基础值的 8%
          为一份，速度和暴率以 6 为一份，暴伤为 7，抵抗和命中为
          8。理想差值按权重折算，明确填写目标但权重为 0 的属性按 1
          补缺，达到理想后不再额外计分。角色自带套装偏好，切换角色恢复该角色的权重。
          {plan?.previews[0].trimmed ? "本次为限量搜索。" : ""}
        </small>
      </details>
      <div className="rta-line mt-3">
        <Button onClick={preview}>查看六枚试配</Button>
        <Button variant="outline" onClick={wishes}>
          查看活动自选
        </Button>
        <button className="rta-link ml-auto" onClick={team}>
          联合配装 →
        </button>
      </div>
      <SkillLab
        u={u}
        t={t}
        save={save}
        build={b}
        account={account}
        r={r}
        byId={byId}
        borrow={o.borrow}
        timing={timing}
        expanded
      />
    </>
  );
}
