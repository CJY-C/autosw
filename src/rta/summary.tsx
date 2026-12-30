import { Config, label, Row } from "../types";
import { Gap, shortfall, Team, Target, Timing } from "./model";
export function Gaps({
  gaps,
  names,
  c,
}: {
  gaps: Gap[];
  names: string[];
  c: Config;
}) {
  if (!gaps.length) return null;
  return (
    <div className="gap-panel">
      <h2>
        仓库缺口 <span className="rta-tag">{gaps.length}</span>
      </h2>
      {gaps.map((g, i) => (
        <div className="gap-row" key={i}>
          <span>
            <b>{names[g.member]}</b>
            <small>
              {g.slot
                ? g.slot +
                  " 号位 · " +
                  (g.group || "不限套装") +
                  " · " +
                  (g.main ? label(c, g.main) : "不限主属性")
                : "调整配装条件"}
            </small>
          </span>
          <span>
            {shortfall(g)}
            {g.kind === "pin" || !g.slot ? null : (
              <small>
                {g.available > 0
                  ? "有 " + g.available + " 枚符合单项条件，需核对其他属性"
                  : g.busy
                    ? "符合条件的 " + g.busy + " 枚均被队友占用"
                    : "没有空余匹配件"}
              </small>
            )}
          </span>
        </div>
      ))}
      <small className="mt-2">
        属性缺口按其他五件维持原样估算，百分比向上取整。不同缺口可能涉及同一件，需重新试配核对总面板。
      </small>
    </div>
  );
}
export function Overview({
  team: t,
  names,
  targets,
  byId,
  c,
  timing,
  choose,
  active,
}: {
  team: Team;
  names: string[];
  targets: Target[];
  byId: Map<string, Row>;
  c: Config;
  timing: Timing;
  choose: (id: string) => void;
  active: string;
}) {
  const { turns, contests } = t;
  return (
    <>
      <div className="team-totals">
        <span>
          <b>
            {t.met} / {names.length}
          </b>{" "}
          达到面板
        </span>
        <span>配齐 {t.complete} 只</span>
        <span>
          调整 {t.builds.reduce((n, x) => n + (x?.changes || 0), 0)} 枚
        </span>
        <span>争用 {contests.length} 枚</span>
        <span className="ml-auto">
          {t.compared.toLocaleString()} 次组合比较
        </span>
      </div>
      <div className="team-picks">
        {targets.map((m, i) => {
          const b = t.builds[i],
            pass = b && !b.missing.some(Boolean);
          return (
            <button
              key={m.id}
              aria-pressed={active === m.id}
              onClick={() => choose(m.id)}
            >
              <b>{names[i]}</b>
              <span className={pass ? "met" : "unmet"}>
                {b ? (pass ? "达标" : "有缺口") : "缺件"}
              </span>
              <small>
                {b
                  ? "速度 " + b.panel.stats[3] + " · 换 " + b.changes + " 枚"
                  : "无法配齐"}
              </small>
              <small>{b?.panel.sets.join(" + ") || (b ? "散件" : "—")}</small>
            </button>
          );
        })}
      </div>
      <Gaps names={names} c={c} gaps={t.gaps} />
      {turns.length > 0 && (
        <div className="timing-box">
          <div className="rta-line">
            <b>首轮出手预估</b>
            <small>
              速度队长 {timing.leader}% · 速度加成 {timing.tower}%
            </small>
            {timing.spacing > 0 && (
              <span
                className={
                  t.spacing_loss || t.complete < names.length ? "unmet" : "met"
                }
              >
                {t.complete < names.length
                  ? "成员缺件"
                  : t.spacing_loss
                    ? "顺序速度差合计还缺 " + t.spacing_loss
                    : "满足顺序和间距"}
              </span>
            )}
          </div>
          <div className="turns">
            {turns.map((turn, i) => (
              <div key={i}>
                <b>
                  {i + 1}　{names[targets.findIndex((x) => x.id === turn.id)]}
                </b>
                <span>
                  {turn.repeat
                    ? "再动"
                    : turn.tied
                      ? "同条待核对"
                      : "战速 " + turn.speed}
                </span>
                <small>
                  第 {turn.tick} 刻 · {turn.bar.toFixed(1)}%
                </small>
              </div>
            ))}
          </div>
          <small>
            按 RTA 每刻战速 × 1.5%
            推进。首次行动后按所填数值给其他队员拉条。只模拟己方，未计对手、随机效果、加速与被动。
            {turns.some((x) => x.tied) ? "同条暂按列表顺序。" : ""}
          </small>
        </div>
      )}
      {contests.length > 0 && (
        <details className="rta-fold">
          <summary>查看争用分配 · {contests.length} 枚</summary>
          {contests.map((x) => {
            const g = byId.get(x.rune);
            return (
              <div className="contest" key={x.rune}>
                <b>
                  {g?.group} {g?.slot} 号 #{x.rune.split("-")[1]}
                </b>
                <span>{x.members.map((i) => names[i]).join("、")}</span>
                <span>
                  → {x.assigned == null ? "未使用" : names[x.assigned]}
                </span>
              </div>
            );
          })}
        </details>
      )}
    </>
  );
}
