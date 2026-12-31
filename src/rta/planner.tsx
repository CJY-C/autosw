import { SkillLab } from "./skills";
import { useLocal } from "./useLocal";
import { useState } from "react";
import { Lock, Unlock } from "lucide-react";
import { Config, Report, Row, roleNames } from "../types";
import { Conditions, Pins, RangeOptions } from "./conditions";
import {
  Build,
  initialTiming,
  timingFor,
  Member,
  Options,
  pin,
  Preview,
  projected,
  source,
  statNames,
  speedFor,
  statsText,
  Target,
  Panel,
} from "./model";
import { Sheet, RuneCard } from "./sheet";
import { Gaps } from "./summary";
import { usePlan } from "./usePlan";

export type Lookups = { byId: Map<string, Row>; owners: Map<string, string> };
export function SearchNotes({ p }: { p: Preview }) {
  return (
    <>
      {p.notes.map((n) => (
        <p className="rta-warn" key={n}>
          {n}
        </p>
      ))}
      <small className="mb-2">
        各号位候选 {p.counts.join(" / ")} · 比较 {p.checked.toLocaleString()} 套
        {p.trimmed ? " · 限量搜索，可能有更优组合" : " · 已穷举"}
      </small>
    </>
  );
}
export function BuildInfo({ build: b }: { build: Build }) {
  return (
    <>
      <div className="rta-line build-info">
        <b>{b.panel.sets.join(" · ") || "散件"}</b>
        <span>换 {b.changes} 枚</span>
        {b.borrowed > 0 && <span className="worse">借 {b.borrowed} 枚</span>}
        {b.upgrades > 0 && <span>预升满 {b.upgrades} 枚</span>}
        <span
          className="ml-auto"
          title="同只魔灵同角色下的相对评分，按属性增量和成套收益比较"
        >
          适配 {b.score.toFixed(1)}
        </span>
      </div>
      {statsText(b.ideal_missing) && (
        <small>距理想面板还差 {statsText(b.ideal_missing)}</small>
      )}
      {b.missing.some(Boolean) && (
        <p className="rta-warn">
          最接近的方案仍差{" "}
          {b.missing
            .map((n, i) => (n > 0 ? statNames[i] + " " + n : ""))
            .filter(Boolean)
            .join("、")}
        </p>
      )}
    </>
  );
}
export function Proposed({
  t,
  save,
  u,
  b,
  byId,
  owners,
  finish,
  c,
}: Lookups & {
  u: Member;
  t: Target;
  save?: (v: Target) => void;
  b: Build;
  finish: boolean;
  c: Config;
}) {
  return (
    <div className="rta-slots">
      {b.ids.map((id, i) => {
        const g = byId.get(id);
        if (!g)
          return (
            <p key={id} className="rta-warn">
              {id} 已不在仓库，请重算。
            </p>
          );
        const preview = projected(g, finish);
        const here = u.arena.runes[i] === id;
        return (
          <RuneCard
            key={id}
            slot={i + 1}
            g={preview}
            c={c}
            active={!here}
            origin={
              source(g, owners, t.id) +
              (preview !== g ? " · 实际 +" + g.level : "")
            }
            action={
              save && (
                <button
                  className="pin-piece"
                  title={t.locks[i] ? "解除 " + id : "固定 " + id}
                  aria-pressed={!!t.locks[i]}
                  onClick={() => save(pin(t, i, id))}
                >
                  {t.locks[i] ? <Lock /> : <Unlock />}
                </button>
              )
            }
          />
        );
      })}
    </div>
  );
}
import { Adopt } from "./advice";
import { Apply } from "./model";
export function Planner({
  actions,
  account,
  r,
  u,
  t,
  save,
  o,
  change,
  byId,
  owners,
}: Lookups & {
  actions: Apply;
  account: string;
  r: Report;
  u: Member;
  t: Target;
  save: (v: Target) => void;
  o: Options;
  change: (v: Options) => void;
}) {
  const [mode, choose] = useState(0);
  const [timing] = useLocal("autosw.rta.timing.v1." + account, initialTiming);
  const request = {
    ...o,
    ...timingFor([t.id], timing),
    members: [t],
    variant: mode,
  };
  const { pending, error, plan, previous } = usePlan(
    account,
    r.review.revision,
    request,
    r.marks,
  );
  const p = plan?.previews[0] ?? previous,
    b = p?.choices[mode];
  const modes = ["综合推荐", statNames[t.focus] + "优先", "少换装"];
  return (
    <>
      <details className="rta-fold" open>
        <summary>
          {roleNames[t.role]} · {t.sets.join(" + ") || "不限套装"} ·{" "}
          {speedFor(u, t) === "zero"
            ? "速度 +0"
            : t.min[3]
              ? "速度 ≥ " + t.min[3]
              : "面板条件"}
        </summary>
        {statsText(t.ideal) && <small>理想 · {statsText(t.ideal)}</small>}
        <Conditions u={u} t={t} save={save} c={r.config} />
        <RangeOptions options={o} change={change} />
      </details>
      <Pins u={u} t={t} save={save} byId={byId} />
      {pending && !previous && (
        <p className="py-4" role="status">
          正在比较可用组合…
        </p>
      )}
      {error && <p className="rta-warn">{error}</p>}
      {p && <SearchNotes p={p} />}
      {plan && (
        <Gaps
          gaps={plan.team.gaps}
          names={[owners.get(u.id) ?? u.name]}
          c={r.config}
        />
      )}
      {p && b && (
        <>
          <div className="rta-line my-2">
            <div className="rta-switch">
              {modes.map((name, i) => (
                <button
                  key={i}
                  aria-pressed={mode === i}
                  onClick={() => choose(i)}
                >
                  {name}
                </button>
              ))}
            </div>
            {pending && <small role="status">更新材料与去留建议…</small>}
            {mode !== 0 && p.choices[0].ids.join(",") === b.ids.join(",") && (
              <small>与综合推荐相同</small>
            )}
          </div>
          <Sheet
            zero={speedFor(u, t) === "zero"}
            rows={[
              ["当前", u.arena.panel],
              ...p.choices.map((x, i): [string, Panel] => [modes[i], x.panel]),
            ]}
            compare={mode + 1}
            baseline={u.arena.panel}
            need={t.min}
          />
          <BuildInfo build={b} />
          <Proposed
            t={t}
            save={save}
            u={u}
            b={b}
            byId={byId}
            owners={owners}
            finish={o.finish}
            c={r.config}
          />
          <small className="mt-3">
            绿色为要更换的号位。点锁可固定建议中的具体符文。神器按本方案选择计算，遗物维持原样。普通装备可用于
            RTA。本地标记及冲突符文不参与。预览不会改变游戏或出售建议。
          </small>
        </>
      )}
      <SkillLab
        key={u.id}
        u={u}
        t={t}
        save={save}
        build={b}
        account={account}
        r={r}
        byId={byId}
        borrow={o.borrow}
        timing={timing}
      />
      {plan && (
        <Adopt
          r={r}
          request={request}
          plan={plan}
          actions={actions}
          owners={owners}
          byId={byId}
        />
      )}
    </>
  );
}
