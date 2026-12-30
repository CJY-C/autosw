import {
  Config,
  Row,
  interval,
  label,
  fullStats,
  ownedGrinds,
  roleNames,
} from "./types";

export function rollSummary(g: Row, c: Config) {
  const a = g.rolls;
  if (!a) return "";
  if (!a.hits)
    return a.remaining ? "可强化已有词条 " + a.remaining + " 次" : "仅开新词条";
  if (g.split?.certain && a.hits >= 2)
    return (
      g.split.pattern +
      " · " +
      g.split.strength.toFixed(0) +
      "% " +
      roleNames[g.split.role]
    );
  const best = a.lines.find(
    (x) => x.chain[0] >= 2 && x.chain[0] === a.chain[0],
  );
  return (
    "满跳 " +
    interval(a.maxed) +
    "/" +
    a.hits +
    " · " +
    (best
      ? label(c, best.code) + " " + interval(best.chain) + " 连跳"
      : a.chain[1] < 2
        ? a.hits === 1
          ? a.order[0] == null
            ? "命中未定"
            : label(c, a.order[0])
          : "无连跳"
        : "最长连跳 " + interval(a.chain))
  );
}

function StockInfo({ g, c }: { g: Row; c: Config }) {
  const stock = g.grind?.stock;
  if (!stock) return null;
  const [low, high] = stock.scores;
  return (
    <small className="owned-grinds">
      现有精炼石 · {ownedGrinds(g, c)}
      {high > (g.score ?? 0) && (
        <>
          　评分 {low.toFixed(2)}～{high.toFixed(2)}，按本枚独占估算
        </>
      )}
    </small>
  );
}
export function RollPanel({ g, c }: { g: Row; c: Config }) {
  if (g.kind !== "符文") return null;
  const a = g.rolls;
  if (!a)
    return (
      <p className="mt-4">
        此符文有转换、属性异常或资料不全，无法可靠推算跳数。
        {g.grind && (
          <small>
            现值 → 满精炼　{fullStats(g, c)}　满精炼评分{" "}
            {g.grind.max_score.toFixed(2)}
          </small>
        )}
        <StockInfo g={g} c={c} />
      </p>
    );
  const single = a.lines.find((s) => s.hits[0] === a.hits);
  const uncertain = [
    a.maxed,
    a.chain,
    ...a.lines.flatMap((x) => [x.hits, x.maxed, x.chain]),
  ].some(([lo, hi]) => lo !== hi);
  return (
    <div className="roll-panel">
      <div className="roll-head">
        <b>
          {g.ancient ? "远古 · " : "普通 · "}满跳{" "}
          <strong>{interval(a.maxed)}</strong> / {a.hits}
        </b>
        <b>
          最长连跳 <strong>{interval(a.chain)}</strong>
        </b>
        <small>
          {g.level >= 12
            ? g.level === 15
              ? "+15 已满级 · 副属性已定型"
              : "副属性已定型 · +15 只提升主属性"
            : `到 +12 还可跳 ${a.remaining} 次 · 新开 ${a.reveals} 条`}
        </small>
      </div>
      {g.split && (
        <div className="split-metric">
          <b>
            {roleNames[g.split.role]} · {g.split.pattern}
          </b>
          　{g.split.stats.map((k) => label(c, k)).join("、")}　
          {g.split.certain ? "" : "可能最高 "}
          {g.split.strength.toFixed(1)}%
          {c.high_standard.use_split && g.split.passes ? " · 达到组合线" : ""}
        </div>
      )}
      {!!g.fits?.length && (
        <div className="fit-points" aria-label="角色适配分">
          {g.fits.map((f) => (
            <span key={f.role}>
              {roleNames[f.role]} <b>{f.points}</b>
            </span>
          ))}
        </div>
      )}
      {a.hits > 1 && (
        <small className="hit-note">
          {single
            ? "全部 " + a.hits + " 跳都命中" + label(c, single.code)
            : g.split?.certain
              ? g.split.pattern + " · " + a.hits + " 跳"
              : a.chain[1] < a.hits
                ? "已分散到不同属性"
                : a.chain[0] === a.hits
                  ? "全部命中同一属性，词条未定"
                  : "无法确定是否全中同一属性"}
        </small>
      )}
      {!!a.order.length && (
        <div className="roll-trace">
          {a.order.map((code, i) => {
            const line = a.lines.find((x) => x.code === code);
            const inferred =
              a.gains[i] == null && line && line.maxed[0] === line.hits[1];
            const gain = inferred ? line.cap : a.gains[i];
            const full = gain != null && gain === line?.cap;
            return (
              <span key={i} className={full ? "full" : ""}>
                <i>+{(i + 1) * 3}</i>{" "}
                {code === null ? "顺序未定" : label(c, code)}{" "}
                {gain != null ? "+" + gain : ""}
                {full ? (inferred ? " 满（推算）" : " 满") : ""}
              </span>
            );
          })}
        </div>
      )}
      {!!a.lines.length && (
        <table aria-label="副属性强化明细">
          <thead>
            <tr>
              {[
                "词条",
                "单跳",
                "命中",
                "满跳",
                "连跳",
                "裸值上限",
                "现值 → 满精炼",
              ].map((k) => (
                <th key={k}>{k}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {a.lines.map((s, i) => (
              <tr key={s.code}>
                <td>
                  <b>{label(c, s.code)}</b>
                </td>
                <td>+{s.cap}</td>
                <td>{interval(s.hits)}</td>
                <td className={s.maxed[0] > 0 ? "strong-hit" : ""}>
                  {interval(s.maxed)}
                </td>
                <td className={s.chain[0] >= 2 ? "strong-hit" : ""}>
                  {interval(s.chain)}
                </td>
                <td>{s.ceiling}</td>
                <td
                  title={
                    "基础 " + g.subs[i].base + "，已有精炼 +" + g.subs[i].grind
                  }
                >
                  {g.subs[i].base + g.subs[i].grind}
                  {!!g.grind?.caps[i] && (
                    <>
                      {" "}
                      → <b>{g.subs[i].base + g.grind.caps[i]}</b>
                    </>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {g.grind && (
        <p className="grind-info">
          现值 → 满精炼　评分 {g.score?.toFixed(2)} →{" "}
          <b>{g.grind.max_score.toFixed(2)}</b>
          {c.high_standard.enabled && (
            <>
              　效率 {g.grind.current_pct.toFixed(1)}% →{" "}
              <b>{g.grind.max_pct.toFixed(1)}%</b>
            </>
          )}
        </p>
      )}
      <StockInfo g={g} c={c} />
      <small>
        裸值上限假设剩余每跳都满且只加该条。精炼不计入跳数，满精炼按当前副属性计算。
        {uncertain && "区间表示存在多种可能。"}
      </small>
    </div>
  );
}
