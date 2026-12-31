import { Config, Row, Report, label, originName } from "../types";
import { delta, statNames, Member, Panel, realmName } from "./model";
import { useState } from "react";

export function Sheet({
  rows,
  baseline,
  compare = -1,
  need,
  zero = false,
}: {
  rows: [string, Panel | null][];
  baseline?: Panel | null;
  compare?: number;
  need?: number[];
  zero?: boolean;
}) {
  return (
    <div className="rta-stats">
      <table>
        <thead>
          <tr>
            <th>面板</th>
            {statNames.map((name, i) => (
              <th key={name} className={i === 3 ? "speed-cell" : ""}>
                {name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map(([name, panel], index) => (
            <tr key={name} className={index === compare ? "chosen-row" : ""}>
              <th>{name}</th>
              {statNames.map((key, i) => {
                const v = panel?.stats[i];
                return (
                  <td
                    key={key}
                    className={
                      v != null && need && v < need[i]
                        ? "miss"
                        : i === 3
                          ? "speed-cell"
                          : ""
                    }
                  >
                    {v ?? "—"}
                  </td>
                );
              })}
            </tr>
          ))}
          {baseline && rows.at(compare)?.[1] && (
            <tr className="delta-row">
              <th>变化</th>
              {baseline.stats.map((v, i) => {
                const d = rows.at(compare)![1]!.stats[i] - v;
                return (
                  <td
                    key={i}
                    className={
                      zero && i === 3
                        ? d < 0
                          ? "better"
                          : ""
                        : d > 0
                          ? "better"
                          : d < 0
                            ? "worse"
                            : ""
                    }
                  >
                    {delta(d)}
                  </td>
                );
              })}
            </tr>
          )}
          {need?.some(Boolean) && (
            <tr className="need-row">
              <th>目标</th>
              {need.map((v, i) => (
                <td key={i}>{v || "—"}</td>
              ))}
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}

export function RuneCard({
  slot,
  g,
  c,
  origin,
  active,
  action,
  missing = false,
}: {
  slot: number;
  g?: Row;
  c: Config;
  origin?: string;
  active?: boolean;
  action?: React.ReactNode;
  missing?: boolean;
}) {
  return (
    <div className={"rta-rune" + (active ? " changed" : "")}>
      <div className="rta-line">
        <b className="slot-number">{slot}</b>
        {g ? (
          <>
            <b>{g.group}</b>
            <span>
              {label(c, g.main)} {g.value}
            </span>
            <span className="rta-grade">
              {originName(g)} +{g.level}
            </span>
          </>
        ) : (
          <span className="muted">{missing ? "归属未知" : "空位"}</span>
        )}
        {action}
      </div>
      {g && (
        <>
          <div className="rta-sub">
            {g.innate && (
              <span>
                固有 {label(c, g.innate[0])} {g.innate[1]} ·{" "}
              </span>
            )}
            {g.subs.map((s, i) => (
              <span className="rta-attr" key={i}>
                {label(c, s.code)} {s.base}
                {s.grind > 0 && <em>+{s.grind}</em>}
                {s.converted ? " 转" : ""}
              </span>
            ))}
          </div>
          <small>
            #{g.id.split("-")[1]}
            {origin && " · " + origin}
          </small>
        </>
      )}
    </div>
  );
}
export function Current({
  u,
  r,
  byId,
  owners,
}: {
  u: Member;
  r: Report;
  byId: Map<string, Row>;
  owners: Map<string, string>;
}) {
  const [arena, setArena] = useState(true);
  const eq = arena ? u.arena : u.normal;
  const missing = arena && !r.roster.runes_known;
  const partial = missing || (arena && !r.roster.artifacts_known);
  const equipped = eq.artifacts
    .map((id) => byId.get(id))
    .filter((g): g is Row => !!g);
  return (
    <>
      <div className="rta-line my-3">
        <div className="rta-switch">
          {[true, false].map((a) => (
            <button
              key={String(a)}
              aria-pressed={a === arena}
              onClick={() => setArena(a)}
            >
              {realmName(a)}装备
            </button>
          ))}
        </div>
        <span className="rta-tag">{eq.runes.filter(Boolean).length} / 6</span>
        <b>{eq.panel?.sets.join(" · ") || "未成套"}</b>
      </div>
      {!u.base && (
        <p className="rta-warn">
          缺少基础属性，无法计算面板。可重新导入含完整 unit_list 的档案。
        </p>
      )}
      {eq.conflict && (
        <p className="rta-warn">
          同一号位有多件装备或属性无效，已暂停面板计算。请同步最新整仓。
        </p>
      )}
      {partial && (
        <p className="rta-warn">
          RTA {!r.roster.runes_known && "符文 "}
          {!r.roster.artifacts_known && "神器 "}归属不完整，以下仅计算已知加成。
        </p>
      )}
      <Sheet
        rows={[
          ["基础", u.base ? { stats: u.base, sets: [] } : null],
          [realmName(arena) + (partial ? "*" : ""), eq.panel],
        ]}
      />
      <div className="rta-line accessory">
        {equipped.map((g) => (
          <span key={g.id}>
            {g.group}神器 · {label(r.config, g.main)} +{g.value}
          </span>
        ))}
        {u.relic && (
          <span>
            遗物 · {label(r.config, u.relic[0])} +{u.relic[1]}%
          </span>
        )}
        {!equipped.length && !u.relic && <span>未读取到神器或遗物加成</span>}
      </div>
      <div className="rta-slots">
        {eq.runes.map((id, i) => {
          const g = id ? byId.get(id) : undefined;
          return (
            <RuneCard
              key={i}
              slot={i + 1}
              g={g}
              c={r.config}
              missing={missing}
              origin={
                g && arena && g.owner
                  ? "普通 · " + (owners.get(g.owner) ?? "#" + g.owner)
                  : g && !arena && g.arena_owner
                    ? "RTA · " +
                      (owners.get(g.arena_owner) ?? "#" + g.arena_owner)
                    : undefined
              }
            />
          );
        })}
      </div>
      <small className="mt-3">
        静态面板计入精炼、神器及遗物主属性，不含队长技、建筑、战斗效果和全队套装。百分比显示原值。
      </small>
    </>
  );
}
