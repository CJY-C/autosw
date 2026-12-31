import { Lock, X, Unlock } from "lucide-react";
import { Config, label, roles, roleNames, Row } from "../types";
import { groups } from "../batch";
import {
  capacity,
  caps,
  mainOptions,
  Member,
  Options,
  pieces,
  pin,
  statNames,
  Stats,
  speedFor,
  withSpeed,
  fromPanel,
  SpeedMode,
  Target,
} from "./model";

export function Conditions({
  u,
  t,
  save,
  c,
  compact = false,
}: {
  u: Member;
  t: Target;
  save: (t: Target) => void;
  c: Config;
  compact?: boolean;
}) {
  const left = capacity(t.sets);
  const speed = speedFor(u, t);
  const zero = speed === "zero";
  const sets = groups.filter(
    (name) =>
      name !== "无形" && pieces(name) <= left && (!zero || name !== "迅速"),
  );
  function patch(fields: Partial<Target>) {
    save({ ...t, ...fields });
  }
  return (
    <div className="rta-conditions">
      <div className="rta-line">
        <select
          aria-label="配装角色"
          value={t.role}
          onChange={(e) =>
            patch({ role: e.target.value as Target["role"], weights: null })
          }
        >
          {roles.map((key) => (
            <option value={key} key={key}>
              {roleNames[key]}
            </option>
          ))}
        </select>
        {t.sets.map((name, i) => (
          <button
            className="rta-pill"
            key={i}
            onClick={() => patch({ sets: t.sets.filter((_, j) => i !== j) })}
          >
            {name} ×{pieces(name)} <X />
          </button>
        ))}
        {left >= 2 && (
          <select
            aria-label="添加必需套装"
            value=""
            onChange={(e) =>
              e.target.value && patch({ sets: [...t.sets, e.target.value] })
            }
          >
            <option value="">{t.sets.length ? "补选套装" : "不限套装"}</option>
            {sets.map((name) => (
              <option key={name} value={name}>
                {name} · {pieces(name)} 件
              </option>
            ))}
          </select>
        )}
        <select
          className="ml-auto"
          aria-label="速度策略"
          value={t.speed ?? "auto"}
          onChange={(e) => save(withSpeed(u, t, e.target.value as SpeedMode))}
        >
          <option value="auto">自动 · {u.leo ? "速度 +0" : "常规配速"}</option>
          <option value="zero">严格速度 +0</option>
          <option value="floor">速度只追目标</option>
          <option value="normal">常规配速</option>
        </select>
      </div>
      <div className="rta-line mt-2">
        {mainOptions.map((options, i) => (
          <select
            key={i}
            aria-label={i * 2 + 2 + "号主属性"}
            value={t.main[i]}
            onChange={(e) => {
              const main = [...t.main] as Target["main"];
              main[i] = +e.target.value;
              patch({ main });
            }}
          >
            <option value={0}>{i * 2 + 2} 号不限</option>
            {options
              .filter((code) => !(code === 8 && zero && t.main[i] !== 8))
              .map((code) => (
                <option value={code} key={code}>
                  {i * 2 + 2} · {label(c, code)}
                </option>
              ))}
          </select>
        ))}
        <select
          aria-label="优先属性"
          value={t.focus}
          onChange={(e) => patch({ focus: +e.target.value })}
        >
          {statNames.map((name, i) => (
            <option value={i} key={i} disabled={speed !== "normal" && i === 3}>
              优先{name}
            </option>
          ))}
        </select>
      </div>
      <small className="mt-2">
        {u.leo ? "识别到风龙骑限速被动。" : "通用角色按当前套装与类型初选。"}
        {zero
          ? "严格零速，主属性、固有、副属性均不可带速，排除成套迅速。"
          : speed === "floor"
            ? "速度满足目标后不再加分。"
            : "速度按本方案权重计分。"}
        {t.weights && " 当前使用自定义权重。"}
      </small>
      {!compact && (
        <>
          <div className="rta-line mt-3">
            <b>最低面板</b>
            <button
              className="rta-link"
              disabled={!u.arena.panel}
              onClick={() => {
                if (u.arena.panel)
                  patch({
                    min: fromPanel(u, t, u.arena.panel),
                  });
              }}
            >
              套用当前
            </button>
            <button
              className="rta-link"
              onClick={() => patch({ min: [0, 0, 0, 0, 0, 0, 0, 0] })}
            >
              清空
            </button>
          </div>
          <div className="min-stats">
            {statNames.map((name, i) => (
              <label key={name}>
                {name}
                <input
                  aria-label={"最低" + name}
                  disabled={zero && i === 3 && !t.min[i]}
                  type="number"
                  placeholder="—"
                  min={0}
                  max={caps[i]}
                  value={t.min[i] || ""}
                  onChange={(e) => {
                    const min = [...t.min] as Stats;
                    min[i] = Math.max(
                      0,
                      Math.min(
                        caps[i],
                        Math.floor(Number(e.target.value) || 0),
                      ),
                    );
                    patch({ min });
                  }}
                />
              </label>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
export function RangeOptions({
  options: o,
  change,
}: {
  options: Options;
  change: (v: Options) => void;
}) {
  return (
    <div className="rta-line range-options">
      <select
        aria-label="最低强化度"
        value={o.min_level}
        onChange={(e) => change({ ...o, min_level: +e.target.value })}
      >
        {[15, 12, 9, 6, 3, 0].map((level) => (
          <option value={level} key={level}>
            {level === 0
              ? "所有强化度"
              : level === 15
                ? "仅 +15"
                : "+" + level + " 及以上"}
          </option>
        ))}
      </select>
      <label>
        <input
          type="checkbox"
          checked={o.borrow}
          onChange={(e) => change({ ...o, borrow: e.target.checked })}
        />{" "}
        借用其他 RTA 装备
      </label>
      <label title="仅预览 +12 至 +14 的主属性升满，不猜测剩余副属性">
        <input
          type="checkbox"
          checked={o.finish}
          onChange={(e) => change({ ...o, finish: e.target.checked })}
        />{" "}
        +12 起按 +15 预览
      </label>
      <label>
        回购预算{" "}
        <input
          type="number"
          min={0}
          placeholder="整仓余额"
          value={o.budget ?? ""}
          onChange={(e) =>
            change({
              ...o,
              budget:
                e.target.value === ""
                  ? null
                  : Math.min(
                      Number.MAX_SAFE_INTEGER,
                      Math.max(0, Math.floor(+e.target.value)),
                    ),
            })
          }
        />
      </label>
    </div>
  );
}

export function Pins({
  u,
  t,
  save,
  byId,
}: {
  u: Member;
  t: Target;
  save: (v: Target) => void;
  byId: Map<string, Row>;
}) {
  return (
    <div className="rta-line pin-list">
      <small>固定号位</small>
      {t.locks.map((fixed, i) => {
        const id = fixed ?? u.arena.runes[i];
        const g = id && byId.get(id);
        return (
          <button
            key={i}
            disabled={!id}
            aria-pressed={!!fixed}
            title={
              fixed
                ? "解除 " + fixed
                : id
                  ? "固定当前 " + id
                  : "该号位未装备，可从方案中固定"
            }
            onClick={() => save(pin(t, i, id))}
          >
            {fixed ? <Lock /> : <Unlock />}
            {i + 1}
            {fixed && <span> · {g ? g.group : "缺失"}</span>}
          </button>
        );
      })}
      {t.locks.some(Boolean) && (
        <button
          className="rta-link"
          onClick={() => save({ ...t, locks: Array(6).fill(null) })}
        >
          全放开
        </button>
      )}
    </div>
  );
}
