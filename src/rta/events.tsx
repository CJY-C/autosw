import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { groups } from "../batch";
import { label, Report } from "../types";
import { Lookups } from "./planner";
import {
  Libraries,
  Member,
  Options,
  Route,
  WishList,
  WishInput,
  Timing,
  initialSquad,
  initialTiming,
  timingFor,
  alternativesFor,
  matchingPreset,
  current,
  labelTarget,
  statsText,
  statNames,
  Target,
  delta,
} from "./model";
import { effect, Match, rankPicks } from "./wishlist";
import { useLocal } from "./useLocal";
import { TowerNote } from "./pace";
import { towerValue } from "./model";
import {
  displayDamage,
  forecast,
  GearPair,
  Entry,
  unavailable,
} from "./damage";
import { rounded } from "./curve";
import { useBattle } from "./useBattle";

export type Scope = "adopted" | "team" | "solo";
function useWishes(account: string, r: Report, input: WishInput | null) {
  const key = input
    ? JSON.stringify({
        account,
        revision: r.review.revision,
        input,
        marks: r.marks,
      })
    : "";
  const [state, set] = useState<{
    key: string;
    list?: WishList;
    error?: string;
  }>();
  useEffect(() => {
    if (!key) return;
    let active = true;
    const timer = setTimeout(async () => {
      const { account, revision, input } = JSON.parse(key);
      try {
        const list = await invoke<WishList>("rta_wishes", {
          account,
          revision,
          input,
        });
        if (active)
          set(
            list.revision === revision
              ? { key, list }
              : { key, error: "仓库已变化，请等待刷新" },
          );
      } catch (e) {
        if (active) set({ key, error: String(e) });
      }
    }, 220);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [key]);
  return state?.key === key ? state : undefined;
}

type Scene = {
  account: string;
  timing: Partial<Timing>;
  tower: number;
};

function PickDamage({
  account,
  timing,
  tower,
  u,
  entry,
  match,
  byId,
}: Scene & {
  u: Member;
  entry: Entry;
  match: Match;
  byId: Lookups["byId"];
}) {
  const { route, wish } = match;
  const { skill, current: c } = useBattle(
    account,
    u.id,
    entry,
    route.speed_cap ?? undefined,
  );
  if (
    !wish.after ||
    wish.combat == null ||
    !skill.terms?.length ||
    skill.passive ||
    skill.hits <= 0
  )
    return null;
  const arts = route.artifacts.map((id) =>
    id ? byId.get(id) : undefined,
  ) as GearPair;
  if (route.artifacts.some((id, i) => id && !arts[i])) return null;
  const scene = { member: u, skill, arts, timing, tower, scenario: c };
  const after = forecast({
    ...scene,
    panel: { stats: wish.after, sets: [] },
    combat: wish.combat,
  });
  const before =
    route.build && forecast({ ...scene, panel: route.build.panel });
  if (!after)
    return (
      <small>
        {skill.slot} 技暂未试算 · {unavailable(skill, c) || "暂不支持该倍率"}
      </small>
    );
  const display = displayDamage(after);
  const diff = before ? Math.round(after.total) - Math.round(before.total) : 0;
  return (
    <small>
      {skill.slot} 技 Lv.{after.level}
      {after.estimated ? "（假设）" : ""} · 预计 {rounded(after.total)} （本体{" "}
      {rounded(display.body)} ＋ 追伤 {rounded(display.extra)}）
      {before && " · 较原试配 " + (diff > 0 ? "+" : "") + rounded(diff)} · 自身{" "}
      {c.hp}% 血 · 目标防御 {c.enemyDef}
      {after.ignore ? " · 无视防御" : c.broken ? " · 破防" : ""}
      {route.speed_cap && !u.leo ? " · 风龙骑限速 " + route.speed_cap : ""}
    </small>
  );
}

function Detail({
  entry: e,
  scene,
  r,
  name,
  byId,
}: {
  entry: Match;
  scene: Scene;
  r: Report;
  name: string;
  byId: Lookups["byId"];
}) {
  const { route: v, wish: w, target: t } = e;
  const u = r.roster.members.find((x) => x.id === v.unit);
  const entry = u && r.roster.catalog[u.master];
  const b = v.build;
  const id = b?.ids[w.slot - 1];
  const old = id ? byId.get(id) : null;
  const gains =
    w.after
      ?.map((n, i) => {
        const before = b?.panel.stats[i];
        const need = Math.max(t.min[i], t.ideal?.[i] || 0);
        if (before != null && n === before) return "";
        if (before == null && !need) return "";
        return (
          statNames[i] +
          " " +
          (before == null ? "" : before + " → ") +
          n +
          (need > n ? "（还差 " + (need - n) + "）" : "")
        );
      })
      .filter(Boolean) ?? [];
  return (
    <div className="event-detail">
      <div className="rta-line">
        <b>
          {name} · {labelTarget(t)}
        </b>
        <span className="rta-tag">{effect(w, t)}</span>
        {v.alternative != null && <span>备选</span>}
        {v.zero && <b className="met">速度 +0</b>}
      </div>
      <div>
        副属性试算　
        {w.subs.map(([c, val]) => label(r.config, c) + " " + val).join(" · ")}
      </div>
      <small>
        同套装、号位和主属性符合条件 {w.available} 枚（含已选） · 队友占用{" "}
        {w.busy} 枚
        {old &&
          " · 替换 " +
            old.group +
            " #" +
            old.id.split("-")[1] +
            " +" +
            old.level}
        {w.below.length > 0 &&
          " · 低于强化门槛 " +
            w.below.length +
            " 枚，可核对 " +
            w.below.slice(0, 3).join("、")}
      </small>
      {w.after && (
        <small>
          换后
          {gains.length ? "　" + gains.join(" · ") : "　" + statsText(w.after)}
          {w.combat != null && " · 限速前战速 " + w.combat}
          {w.order_gap ? " · 相邻间距还差 " + w.order_gap : ""}
          {b && " · 适配 " + delta(Math.round(w.gain * 10) / 10)}
        </small>
      )}
      {u && entry?.skills.length && w.after && (
        <PickDamage
          {...scene}
          key={u.id}
          u={u}
          entry={entry}
          match={e}
          byId={byId}
        />
      )}
      {w.missing > 1 && (
        <small>其余缺件未指定，副属性仅供参考。拿一枚还不能配齐。</small>
      )}
    </div>
  );
}
export function EventPage({
  account,
  r,
  libraries,
  byId,
  owners,
  unit,
  options,
  mode,
  setMode,
  ideal,
  team,
}: Lookups & {
  account: string;
  r: Report;
  libraries: Libraries;
  unit?: Member;
  options: Options;
  mode: Scope;
  setMode: (m: Scope) => void;
  ideal: (u: Member, key?: string, copy?: Target) => void;
  team: () => void;
}) {
  const all = r.roster.members;
  const [ids] = useLocal("autosw.rta.squad.v1." + account, initialSquad(all));
  const [timing] = useLocal<Timing>(
    "autosw.rta.timing.v1." + account,
    initialTiming,
  );
  const [solo, select] = useState(unit?.id ?? "");
  const [group, setGroup] = useState("");
  const [slot, setSlot] = useState(0);
  const [main, setMain] = useState(0);
  const [ancient, origin] = useState(false);
  const [withAlts, compare] = useState(true);
  const [limit, show] = useState(8);
  const active = mode === "adopted" && !r.tracking ? "team" : mode;
  const keys = (active === "solo" ? [solo] : ids).filter((k) => libraries[k]);
  const tracked = active === "adopted" ? r.tracking?.settings : null;
  const request = tracked?.request ?? {
    ...options,
    ...timingFor(keys, timing),
    members: keys.map((k) => current(libraries[k]).target),
  };
  const alts = withAlts ? alternativesFor(all, request.members, libraries) : [];
  const alternatives = alts.map((a) => a.target);
  const input = request.members.length
    ? {
        request,
        excluded: tracked?.excluded ?? [],
        alternatives,
        ancient,
        group: group || null,
      }
    : null;
  const state = useWishes(account, r, input);
  const list = state?.list;
  const routes = list?.routes ?? [];
  const picks = rankPicks(routes, request.members, alternatives, slot, main);
  const target = (route: Route): Target =>
    route.alternative != null
      ? alternatives[route.alternative]
      : request.members.find((x) => x.id === route.unit)!;
  const sources: [Scope, string][] = [
    ["adopted", "已采用目标"],
    ["team", "核心队伍"],
    ["solo", "单只魔灵"],
  ];
  return (
    <div className="event-page">
      <section>
        <div className="rta-line">
          <h2>自选符文优先级</h2>
          <div className="rta-switch">
            {sources.map(([k, label]) => (
              <button
                key={k}
                disabled={k === "adopted" && !r.tracking}
                aria-pressed={active === k}
                onClick={() => setMode(k)}
              >
                {label}
              </button>
            ))}
          </div>
          {active === "solo" && (
            <select
              aria-label="自选魔灵"
              value={solo}
              onChange={(e) => select(e.target.value)}
            >
              {all.map((u) => (
                <option key={u.id} value={u.id}>
                  {owners.get(u.id)} · #{u.id}
                </option>
              ))}
            </select>
          )}
          <button className="rta-link ml-auto" onClick={team}>
            调整核心队伍 →
          </button>
        </div>
        <div className="rta-line event-filters">
          <select
            aria-label="活动套装"
            value={group}
            onChange={(e) => setGroup(e.target.value)}
          >
            <option value="">推荐套装</option>
            {groups
              .filter((s) => s !== "无形")
              .map((s) => (
                <option key={s}>{s}</option>
              ))}
          </select>
          <select
            aria-label="活动号位"
            value={slot}
            onChange={(e) => setSlot(+e.target.value)}
          >
            <option value={0}>全部号位</option>
            {[1, 2, 3, 4, 5, 6].map((s) => (
              <option key={s} value={s}>
                {s} 号位
              </option>
            ))}
          </select>
          <select
            aria-label="活动主属性"
            value={main}
            onChange={(e) => setMain(+e.target.value)}
          >
            <option value={0}>全部主属性</option>
            {[8, 2, 4, 6, 9, 10, 11, 12, 1, 3, 5].map((n) => (
              <option key={n} value={n}>
                {label(r.config, n)}
              </option>
            ))}
          </select>
          <select
            aria-label="活动品质"
            value={Number(ancient)}
            onChange={(e) => origin(!!+e.target.value)}
          >
            <option value={0}>普通传说</option>
            <option value={1}>远古传说</option>
          </select>
          <label>
            <input
              type="checkbox"
              checked={withAlts}
              onChange={(e) => compare(e.target.checked)}
            />{" "}
            比较备选方案
          </label>
          <button
            className="rta-link"
            onClick={() => {
              setGroup("");
              setSlot(0);
              setMain(0);
              origin(false);
            }}
          >
            重置筛选
          </button>
        </div>
        <small>
          按{tracked ? "已采用的目标与排除名单" : "试配草稿"}分析 ·{" "}
          {request.members.length} 只魔灵 · {alts.length} 套备选 · 最低 +
          {request.min_level} · <TowerNote timing={request} roster={r.roster} />{" "}
          · 不更改仓库去留
        </small>
      </section>
      {!input ? (
        <section className="empty">
          请先选择有完整档案的魔灵，或在联合配装中添加核心队员。
        </section>
      ) : !state ? (
        <section role="status">正在核对成套缺件、队友占用与理想面板…</section>
      ) : state.error ? (
        <p className="rta-warn">{state.error}</p>
      ) : (
        <>
          <section>
            <div className="rta-line">
              <h2>
                {picks.length
                  ? picks[0].entries[0].wish.fallback
                    ? "先查现有资源"
                    : "优先考虑"
                  : "当前筛选下没有合适的自选件"}
              </h2>
              <small>共 {picks.length} 种主属性选择 · 点击展开对比</small>
            </div>
            {!picks.length && (
              <small>
                检查下方方案状态，或调整活动范围。没有提升时可以暂留选择机会。
              </small>
            )}
            {picks.slice(0, limit).map((p, i) => {
              const { wish: w, route: v } = p.entries[0];
              const names = [
                ...new Set(p.entries.map((e) => e.route.unit)),
              ].map((id) => owners.get(id) || id);
              const lines = p.common.length ? p.common : w.subs.map(([k]) => k);
              return (
                <details
                  key={p.key}
                  className={"event-pick" + (i === 0 ? " first" : "")}
                >
                  <summary>
                    <span className="pick-num">{i + 1}</span>
                    <div>
                      <b>
                        {w.group} · {w.slot} 号 · {label(r.config, w.main)}
                      </b>
                      <small>
                        {names.join("、")} · {p.users} 只 / {p.entries.length}{" "}
                        套方案
                      </small>
                    </div>
                    <div>
                      <b>
                        {w.fallback
                          ? "先查库存"
                          : effect(w, p.entries[0].target)}
                      </b>
                      <small>
                        {p.entries.length > 1 && p.common.length
                          ? "共同副属性"
                          : "优选副属性"}
                        　{lines.map((c) => label(r.config, c)).join("、")}
                        {p.entries.every((e) => e.route.zero)
                          ? " · 速度 +0"
                          : ""}
                      </small>
                    </div>
                    <span className="rta-tag">
                      {v.alternative != null
                        ? "备选方案"
                        : w.busy
                          ? "队友占用"
                          : w.below.length
                            ? "可查低强化"
                            : "对比详情"}
                    </span>
                  </summary>
                  {p.entries.map((e) => (
                    <Detail
                      key={e.route.unit + "-" + e.route.alternative}
                      entry={e}
                      scene={{
                        account,
                        timing: request,
                        tower: towerValue(request, r.roster),
                      }}
                      r={r}
                      name={owners.get(e.route.unit) ?? e.route.unit}
                      byId={byId}
                    />
                  ))}
                </details>
              );
            })}
            {picks.length > limit && (
              <button
                className="rta-link mt-3"
                onClick={() => show(limit + 12)}
              >
                再看 {Math.min(12, picks.length - limit)} 项
              </button>
            )}
            <details className="rta-fold">
              <summary>排序与试算依据</summary>
              <p>
                先补最后一件，再看最低线、战速间距、理想面板、多件缺口和额外提升。有试升、材料或回购替代时降低优先级。相同档次优先当前方案、受益魔灵多的选择，再比较队员优先级、收益、库存和号位。同一实例的备选只算一位，按同套装、号位和主属性合并。副属性可能不同，一枚不能同时装备给多人。
              </p>
              <p>
                伤害沿用理想面板中所选技能、战斗条件和该方案神器。仅作比较，不参与自选排序。
              </p>
              <p>
                按六星传说 +15 试算，初值和每跳取对应上限减
                1，四跳在四条合法副属性间分配，每条最多两跳，不含固有、精炼或转换。这里给出一种有用的强化结果，实际获取和强化有随机性。缺件方案按可用代表符文组合估计，已成套时固定其他五枚。未限定套装时默认比较当前、角色偏好、暴走及意志，其他套装可手选。请核对当期活动可选范围。
              </p>
            </details>
          </section>
          <section>
            <h2>方案与仓库替代</h2>
            {routes.map((v, i) => {
              const u = all.find((u) => u.id === v.unit);
              const t = target(v);
              const key =
                v.alternative != null
                  ? alts[v.alternative].key
                  : u && tracked
                    ? matchingPreset(u, libraries[u.id], t)?.key
                    : undefined;
              const detached = !!tracked && !key;
              const canCopy = detached && u && libraries[u.id].items.length < 6;
              return (
                <div key={i} className="event-route">
                  <div className="rta-line">
                    <b>
                      {owners.get(v.unit)} · {labelTarget(t)}
                    </b>
                    <span>
                      {v.alternative != null ? "备选" : "当前"}
                      {v.zero ? " · 速度 +0" : ""} ·{" "}
                      {v.build ? "已配齐" : "未配齐"}
                    </span>
                    {v.trimmed && <small>限量搜索</small>}
                    {u && (
                      <button
                        className="rta-link ml-auto"
                        onClick={() => ideal(u, key, canCopy ? t : undefined)}
                      >
                        {detached
                          ? canCopy
                            ? "复制已采用条件 →"
                            : "管理草稿（已满） →"
                          : "编辑理想面板 →"}
                      </button>
                    )}
                  </div>
                  {detached && (
                    <small>
                      已采用的条件与本地草稿不同。
                      {canCopy
                        ? "可另存一套再编辑。"
                        : "每只最多 6 套，需先在理想面板腾出位置。"}
                    </small>
                  )}
                  {v.build && (
                    <small>
                      {statsText(v.build.panel.stats)}
                      {v.combat != null ? " · 战速 " + v.combat : ""}
                    </small>
                  )}
                  {v.note && <small>{v.note}</small>}
                  {v.remedies.map((x, i) => (
                    <small key={i}>
                      {x.kind} · {x.id} · {x.reason}
                    </small>
                  ))}
                </div>
              );
            })}
            <small>
              备选按同一只魔灵换方案比较，其他已配齐队员的符文固定。每种方案的材料和回购预算独立，不能累加。
              {tracked && "编辑草稿后需重新采用，才会改变已采用的目标。"}
            </small>
          </section>
        </>
      )}
    </div>
  );
}
