import { RollPanel } from "../rolls";
import { badge } from "../list";
import {
  Config,
  ResultEntry,
  Row,
  desc,
  fmt,
  label,
  ranks,
  title,
  actions,
  assessmentText,
} from "../types";
import { changes, verdict } from "../batch";

export const subString = (g: Row, c: Config) =>
  [
    g.innate ? "固有 " + label(c, g.innate[0]) + " " + g.innate[1] : "",
    desc(g, c),
  ]
    .filter(Boolean)
    .join("　");
export function Focus({
  g,
  c,
  entry,
  position,
}: {
  g: Row;
  c: Config;
  entry?: ResultEntry;
  position?: string;
}) {
  const action = entry ? verdict(entry) : g.action;
  const before = entry?.before;
  return (
    <div className="review-focus">
      <div>
        <div className="toolbar">
          {actions.includes(action) ? badge(action) : <b>{action}</b>}
          {g.assessment && <b>品质评估 · {assessmentText(g)}</b>}
          <h2>
            {title(g)} +{g.level}
          </h2>
          <small>{position}</small>
        </div>
        <p>
          {g.id}　{g.stars}★ {ranks[g.quality]}　{label(c, g.main)} +{g.value}
        </p>
        <p>{subString(g, c)}</p>
        {entry?.after && <b className="review-change">{changes(entry, c)}</b>}
        <div className="score-line">
          <div>
            综合得分
            <b>
              {before && entry?.after && fmt(before.score) + " → "}
              {fmt(g.score)}
            </b>
          </div>
          <div>
            评分线<b>{g.cut}</b>
          </div>
          {g.potential != null && (
            <div>
              强化上限<b>{fmt(g.potential)}</b>
            </div>
          )}
          {c.high_standard.enabled && g.effective_pct != null && (
            <div>
              精炼前效率<b>{g.effective_pct.toFixed(1)}%</b>
            </div>
          )}
        </div>
        {entry?.sold ? (
          <p>
            {entry.repurchased
              ? "已售后回购，当前属性见仓库。"
              : "已收到出售记录，保留原格位。"}
          </p>
        ) : entry?.issue ? (
          <p className="caution">{entry.issue}</p>
        ) : entry?.pending && entry.after ? (
          <p>已收到 +{entry.after.level}，等待目标档位后再复评。</p>
        ) : (
          <>
            {entry && !entry.after && <p>等待实测结果，当前为强化前属性。</p>}
            <p>
              {g.reasons.join(" · ")}
              {action === "强化" ? "，建议到 +" + g.target : ""}
            </p>
          </>
        )}
      </div>
      <RollPanel g={g} c={c} />
    </div>
  );
}
