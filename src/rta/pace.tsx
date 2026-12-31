import {
  elements,
  Member,
  Timing,
  Roster,
  orderFor,
  moveMember,
  towerValue,
  Team,
  Target,
} from "./model";
import { speedLead } from "./damage";
import { ArrowLeft, ArrowRight } from "lucide-react";
export function TowerNote({
  timing: t,
  roster: r,
}: {
  timing: Partial<Timing>;
  roster: Roster;
}) {
  const v = r.speed_tower;
  return (
    <span className={t.tower_auto && !v ? "unmet" : ""}>
      速度塔 {towerValue(t, r)}%
      {t.tower_auto
        ? v
          ? " · 整仓 Lv." +
            v.level +
            (v.level > 0 && v.level < 20 ? "（推算，建议核对）" : "")
          : " · 未读到，按 0% 预演"
        : " · 手填或旧预设"}
    </span>
  );
}
export function Pace({
  squad,
  names,
  timing: t,
  change,
  roster: r,
}: {
  squad: Member[];
  names: string[];
  timing: Timing;
  change: (v: Timing) => void;
  roster: Roster;
}) {
  const ids = squad.map((u) => u.id);
  const order = orderFor(ids, t.order);
  const movable = order.filter((id) => !squad[ids.indexOf(id)].leo);
  const leos = order.filter((id) => !movable.includes(id));
  const update = (v: Partial<Timing>) => change({ ...t, ...v });
  return (
    <div className="pace">
      <div className="rta-line">
        <b>出手顺序</b>
        <div className="rta-switch">
          <button
            aria-pressed={!t.arena}
            onClick={() => update({ arena: false })}
          >
            RTA
          </button>
          <button
            aria-pressed={!!t.arena}
            onClick={() => update({ arena: true })}
          >
            普通竞技场
          </button>
        </div>
        <label className="ml-auto">
          <input
            type="checkbox"
            checked={t.spacing > 0}
            onChange={(e) =>
              update({
                spacing: e.target.checked ? 1 : 0,
                order: order.slice(),
              })
            }
          />{" "}
          按此配速
        </label>
      </div>
      <div className="rta-line turn-order">
        {[...leos, ...movable].map((id, j) => {
          const i = movable.indexOf(id);
          const move = (step: 1 | -1) =>
            update({
              order: [...leos, ...moveMember(movable, i, step)],
              spacing: t.spacing || 1,
            });
          return (
            <span className="pace-node" key={id}>
              {i >= 0 && (
                <button
                  aria-label={names[ids.indexOf(id)] + "提前"}
                  disabled={i < 1}
                  onClick={() => move(-1)}
                >
                  <ArrowLeft size={14} />
                </button>
              )}
              {j + 1} · {names[ids.indexOf(id)]}
              {i < 0 ? "（被动）" : ""}
              {i >= 0 && (
                <button
                  aria-label={names[ids.indexOf(id)] + "延后"}
                  disabled={i === movable.length - 1}
                  onClick={() => move(1)}
                >
                  <ArrowRight size={14} />
                </button>
              )}
            </span>
          );
        })}
        <button className="rta-link" onClick={() => update({ order: ids })}>
          按队伍重排
        </button>
      </div>
      <div className="rta-line speed-controls">
        <label>
          依次领先{" "}
          <input
            aria-label="依次领先"
            type="number"
            value={t.spacing || ""}
            min={0}
            max={100}
            placeholder="0"
            onChange={(e) =>
              update({
                spacing: Math.min(
                  100,
                  Math.max(0, Math.floor(+e.target.value)),
                ),
                order,
              })
            }
          />
        </label>
        {squad.some((u) => speedLead(r.catalog[u.master])) && (
          <select
            aria-label="读取队长技"
            value=""
            onChange={(e) => {
              const u = squad.find((v) => v.id === e.target.value);
              const lead = u && speedLead(r.catalog[u.master]);
              if (lead) update(lead);
            }}
          >
            <option value="">套用队长技</option>
            {squad.map((u, i) => {
              const lead = speedLead(r.catalog[u.master]);
              return (
                lead && (
                  <option key={u.id} value={u.id}>
                    {names[i]} +{lead.leader}%{elements[lead.leader_element]}
                  </option>
                )
              );
            })}
          </select>
        )}
        <label>
          速度队长 %{" "}
          <input
            aria-label="速度队长"
            type="number"
            value={t.leader || ""}
            min={0}
            max={100}
            placeholder="0"
            onChange={(e) =>
              update({
                leader: Math.min(100, Math.max(0, Math.floor(+e.target.value))),
              })
            }
          />
        </label>
        <select
          aria-label="队长技适用属性"
          value={t.leader_element ?? 0}
          onChange={(e) => update({ leader_element: +e.target.value })}
        >
          {elements.map((s, i) => (
            <option key={i} value={i}>
              {s ? "仅" + s + "属性" : "全队"}
            </option>
          ))}
        </select>
        <label>
          <input
            type="checkbox"
            checked={!!t.tower_auto}
            onChange={(e) => {
              const n = towerValue(t, r);
              update({
                tower_auto: e.target.checked,
                tower: Math.floor(n),
                tower_half: n % 1 !== 0,
              });
            }}
          />{" "}
          读取速度塔
        </label>
        {!t.tower_auto && (
          <label>
            速度塔 %{" "}
            <input
              aria-label="速度塔"
              type="number"
              value={towerValue(t, r)}
              step={0.5}
              min={0}
              max={15}
              onChange={(e) => {
                const n = Math.max(
                  0,
                  Math.min(15, Math.round(+e.target.value * 2) / 2),
                );
                update({ tower: Math.floor(n), tower_half: n % 1 !== 0 });
              }}
            />
          </label>
        )}
        <small>
          <TowerNote timing={t} roster={r} />
        </small>
      </div>
      <small>
        领先填 0 仅预览，调整左右顺序会开启配速。
        {leos.length > 0 ? "风龙骑不参与间距，队友按限速前战速比较。" : ""}
        {t.arena ? "普通竞技场仅切换攻击条节奏，仍用当前 RTA 试配和神器。" : ""}
        请按实际队长技和站位输入。
      </small>
    </div>
  );
}
export function Battle({
  team: t,
  timing,
  targets,
  names,
}: {
  team: Team;
  timing: Timing;
  targets: Target[];
  names: string[];
}) {
  const complete = t.complete === names.length;
  return (
    <div className="timing-box">
      <div className="rta-line">
        <b>{timing.arena ? "普通竞技场" : "RTA"} · 首轮出手预估</b>
        {timing.spacing > 0 && (
          <span className={!complete || t.spacing_loss ? "unmet" : "met"}>
            {!complete
              ? "未配齐"
              : t.spacing_loss
                ? "间距还差 " + t.spacing_loss + " 战速"
                : "满足战速间距"}
          </span>
        )}
        <small>
          每刻推进 {timing.arena ? "7%" : "1.5%"} · 速度塔{" "}
          {(t.speeds.find((s) => s)?.tower_tenths ?? 0) / 10}%
        </small>
      </div>
      {complete ? (
        <div className="turns">
          {t.turns.map((turn, i) => (
            <div key={i}>
              <b>
                {i + 1}　{names[targets.findIndex((x) => x.id === turn.id)]}
              </b>
              <span>
                {turn.repeat ? "再动 · " : ""}战速 {turn.speed}
                {turn.effective !== turn.speed ? " → " + turn.effective : ""}
              </span>
              <small>
                第 {turn.tick} 刻 · {turn.bar.toFixed(1)}%
                {turn.tied ? " · 同条待核对" : ""}
              </small>
            </div>
          ))}
        </div>
      ) : (
        <p className="rta-warn">队伍未配齐，暂不预测完整首轮。</p>
      )}
      <div className="speed-breakdown">
        {t.speeds.map(
          (s, i) =>
            s && (
              <div key={i}>
                <b>{names[i]}</b>
                <span>
                  基础 {s.base} ＋ 符文 {s.flat} ＋ 基础 × (迅速 {s.swift}% ＋
                  塔 {s.tower_tenths / 10}% ＋ 队长 {s.leader}%)
                </span>
                <b>
                  {s.combat}
                  {s.effective !== s.combat ? " → " + s.effective : ""}
                </b>
                {s.short > 0 && <span className="unmet">差 {s.short}</span>}
              </div>
            ),
        )}
      </div>
      {t.leo_team && (
        <p className="rta-warn">
          风龙骑限制战速。箭头后为限速值，同条暂按风龙骑优先、限速前战速和队伍站位估算。对方也有风龙骑或存在开场被动时需实测。
        </p>
      )}
      <small>
        速度百分比合计后一次向上取整。仅模拟己方首次拉条，未计对手、额外回合、其他被动和临时加速。战速间距不保证不被插队。
      </small>
    </div>
  );
}
