import { SkillLab } from "./skills";
import { Presets, LibraryControl } from "./library";
import { Pace } from "./pace";
import { useState } from "react";
import { ArrowUp, ArrowDown, X, Plus } from "lucide-react";
import { Button } from "../button";
import { Report, roleNames } from "../types";
import {
  Aliases,
  display,
  Member,
  Target,
  Timing,
  Options,
  moveMember,
  findUnits,
  current,
  initialTiming,
  timingFor,
  orderFor,
  speedFor,
  labelTarget,
  initialSquad,
} from "./model";
import { Conditions, Pins, RangeOptions } from "./conditions";
import { Sheet } from "./sheet";
import { BuildInfo, Lookups, Proposed, SearchNotes } from "./planner";
import { Overview } from "./summary";
import { usePlan } from "./usePlan";
import { useLocal } from "./useLocal";

import { Adopt } from "./advice";
import { Apply } from "./model";
export function TeamPage({
  actions,
  account,
  r,
  aliases,
  byId,
  owners,
  library,
  ideal,
  wishes,
  save,
  options,
  change,
}: Lookups & {
  actions: Apply;
  account: string;
  r: Report;
  aliases: Aliases;
  library: (u: Member) => LibraryControl;
  ideal: (u: Member) => void;
  wishes: () => void;
  save: (t: Target) => void;
  options: Options;
  change: (o: Options) => void;
}) {
  const all = r.roster.members;
  const [ids, setIds] = useLocal<string[]>(
    "autosw.rta.squad.v1." + account,
    initialSquad(all),
  );
  const [timing, setTiming] = useLocal<Timing>(
    "autosw.rta.timing.v1." + account,
    initialTiming,
  );
  const [query, search] = useState("");
  const [selected, select] = useState("");
  const squad = ids
    .map((id) => all.find((u) => u.id === id))
    .filter((u): u is Member => !!u);
  const keys = squad.map((u) => u.id);
  const names = squad.map((u) => display(u, aliases));
  const list = squad.map((u) => current(library(u).lib).target);
  const idx = Math.max(0, keys.indexOf(selected));
  const active = squad[idx],
    t = list[idx];
  const request = active
    ? { ...options, ...timingFor(keys, timing), members: list }
    : null;
  function move(i: number, step: 1 | -1) {
    // Preserve the turn order when allocation priority changes.
    setTiming({ ...timing, order: orderFor(keys, timing.order) });
    setIds(moveMember(keys, i, step));
  }
  const { pending, error, plan } = usePlan(
    account,
    r.review.revision,
    request,
    r.marks,
  );
  const b = plan?.team.builds[idx];
  const matches = findUnits(
    all,
    aliases,
    query,
    "全部",
    r.roster.catalog,
  ).filter((u) => !keys.includes(u.id) && u.base && u.style !== 5);
  return (
    <div className="squad">
      <section className="squad-settings">
        <div className="rta-line">
          <h2>核心队伍</h2>
          <button className="rta-link" onClick={wishes}>
            活动自选
          </button>
          <small>按分配优先级 · {keys.length} / 6</small>
          <button
            className="rta-link ml-auto"
            onClick={() => {
              setIds(initialSquad(all));
              select("");
            }}
          >
            用常用魔灵
          </button>
          <button className="rta-link" onClick={() => setIds([])}>
            清空
          </button>
        </div>
        {ids.length !== keys.length && (
          <p className="rta-warn">有魔灵已不在档案，本次已略过。</p>
        )}
        <div className="lineup">
          {squad.map((u, i) => (
            <div className={idx === i ? "active" : ""} key={u.id}>
              <button
                className="squad-member"
                aria-pressed={idx === i}
                onClick={() => select(u.id)}
                title={names[i] + " · " + u.id}
              >
                <span>{i + 1}</span>
                <b>{names[i]}</b>
                <small>
                  {labelTarget(list[i])} · #{u.id.slice(-6)}
                </small>
              </button>
              <div className="rta-line">
                <button
                  disabled={!i}
                  title="提高优先级"
                  onClick={() => move(i, -1)}
                >
                  <ArrowUp />
                </button>
                <button
                  disabled={i === keys.length - 1}
                  title="降低优先级"
                  onClick={() => move(i, 1)}
                >
                  <ArrowDown />
                </button>
                <button
                  title="移出队伍"
                  onClick={() => setIds(keys.filter((id) => id !== u.id))}
                >
                  <X />
                </button>
              </div>
            </div>
          ))}
        </div>
        {squad.length < 6 && (
          <div className="rta-line add-member">
            <Plus />
            <input
              aria-label="搜索队员"
              placeholder="名称或编号"
              value={query}
              onChange={(e) => search(e.target.value)}
            />
            <select
              aria-label="添加队员"
              value=""
              onChange={(e) => {
                if (e.target.value) {
                  setIds([...keys, e.target.value]);
                  select(e.target.value);
                  search("");
                }
              }}
            >
              <option value="">添加魔灵 · {matches.length} 只可选</option>
              {matches.map((u) => (
                <option key={u.id} value={u.id}>
                  {display(u, aliases)} · {u.stars}★ Lv.{u.level} · #
                  {u.id.slice(-6)}
                </option>
              ))}
            </select>
          </div>
        )}
        {active && (
          <>
            <details className="rta-fold">
              <summary>
                调整 {names[idx]} · {roleNames[t.role]} ·{" "}
                {t.sets.join(" + ") || "不限套装"}
                {speedFor(active, t) === "zero"
                  ? " · 速度 +0"
                  : t.min[3]
                    ? " · 速度 ≥ " + t.min[3]
                    : ""}
              </summary>
              <Presets key={active.id} u={active} control={library(active)} />
              <button className="rta-link" onClick={() => ideal(active)}>
                编辑理想面板与权重 →
              </button>
              <Conditions c={r.config} u={active} t={t} save={save} />
              <Pins u={active} t={t} save={save} byId={byId} />
              <label>
                首次行动给队友拉条{" "}
                <input
                  type="number"
                  step={0.1}
                  min={0}
                  max={100}
                  value={t.boost || ""}
                  placeholder="0"
                  onChange={(e) =>
                    save({
                      ...t,
                      boost: Math.min(
                        100,
                        Math.max(0, Math.round(+e.target.value * 10) / 10),
                      ),
                    })
                  }
                />{" "}
                %
              </label>
              <small className="mt-1">
                角色、面板目标与固定符文和单人试配共用。固定同一枚会提示冲突。
              </small>
            </details>
            <Pace
              squad={squad}
              names={names}
              roster={r.roster}
              timing={timing}
              change={setTiming}
            />
            <RangeOptions options={options} change={change} />
          </>
        )}
      </section>
      {active && (
        <section>
          <div className="rta-line">
            <h2>联合方案</h2>
            <small>
              先提高达标人数，再看优先级、顺序、缺口和适配。每枚符文只用一次。
            </small>
          </div>
          {pending && (
            <p className="py-5" role="status">
              正在比较不重复的组合…
            </p>
          )}
          {error && <p className="rta-warn">{error}</p>}
          {plan && (
            <>
              <Overview
                team={plan.team}
                names={names}
                targets={list}
                byId={byId}
                c={r.config}
                timing={timing}
                choose={select}
                active={active.id}
              />
              <div className="rta-line my-3">
                <h2>{names[idx]}</h2>
                <span className="rta-tag">
                  #{active.id} · {roleNames[t.role]}
                </span>
              </div>
              <SearchNotes p={plan.previews[idx]} />
              {b && (
                <>
                  <Sheet
                    rows={[
                      ["当前", active.arena.panel],
                      ["联合", b.panel],
                    ]}
                    baseline={active.arena.panel}
                    need={t.min}
                    zero={speedFor(active, t) === "zero"}
                    compare={1}
                  />
                  <BuildInfo build={b} />
                  <Proposed
                    u={active}
                    t={t}
                    b={b}
                    save={save}
                    byId={byId}
                    owners={owners}
                    c={r.config}
                    finish={options.finish}
                  />
                </>
              )}
              <SkillLab
                u={active}
                t={t}
                save={save}
                build={b}
                account={account}
                r={r}
                byId={byId}
                borrow={options.borrow}
                timing={timing}
                cap={
                  plan.team.leo_team
                    ? Math.min(
                        ...plan.team.speeds
                          .filter((s) => s?.leo)
                          .map((s) => s!.combat),
                      )
                    : undefined
                }
              />
              {request && (
                <Adopt
                  r={r}
                  request={request}
                  plan={plan}
                  actions={actions}
                  owners={owners}
                  byId={byId}
                />
              )}
              <small className="mt-3">
                按单人候选和备选方案联合搜索，可能有更优解。点击队员查看六件装备或固定其中一枚。神器按各方案选择计算，遗物维持原样。预览不会写入游戏。
              </small>
            </>
          )}
        </section>
      )}
      {!active && (
        <section className="empty">
          <p>添加 1 至 6 只魔灵试配。可先选常用魔灵，再逐个调整。</p>
          <Button className="mt-3" onClick={() => setIds(initialSquad(all))}>
            用常用魔灵
          </Button>
        </section>
      )}
    </div>
  );
}
