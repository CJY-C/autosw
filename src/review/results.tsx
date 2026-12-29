import { useState } from "react";
import { ArrowRightLeft, Info } from "lucide-react";
import { Button } from "../button";
import { rollSummary } from "../rolls";
import {
  Batch,
  Config,
  Row,
  fmt,
  label,
  stamp,
  actions,
  interval,
} from "../types";
import {
  changes,
  batchStage,
  carryOptions,
  displayKey,
  location,
  goals,
  Order,
  orderResults,
  ready,
  received,
  summary,
  swapOrder,
  scanOrder,
  verdict,
} from "../batch";
import { useOrder, Focus, Sorter, subString } from "./shared";

const resultDefault: Order = { key: "stat", stat: 8, desc: true };
const shortId = (id: string) => id.split("-").at(-1);
const cls = (action: string) =>
  "a" + (actions.includes(action) ? actions.indexOf(action) : 5);
type ResultProps = {
  account: string;
  seen: Row[];
  batch: Batch;
  c: Config;
  latest: boolean;
  stop: () => void;
  busy: boolean;
  advance: (picks: { id: string; position: number }[]) => void;
  selectBatch: () => void;
};
export function Results({
  account,
  batch: b,
  c,
  latest,
  stop,
  busy,
  seen,
  advance,
  selectBatch,
}: ResultProps) {
  const [order, sort] = useOrder(account, "results", c, resultDefault);
  const [manual, adjust] = useState<string[]>([]);
  const [edit, calibrate] = useState(false);
  const [from, grab] = useState("");
  const [checked, confirm] = useState("");
  const [only, filter] = useState(false);
  const [focus, show] = useState("");
  const [adjusting, setAdjusting] = useState(false);
  const [overrides, setOverrides] = useState(new Map<string, boolean>());
  const estimated = b.entries.filter((e) => e.screen).length;
  const { count, total } = summary(b);
  const aligned = latest && ready(b);
  const scanned = aligned ? scanOrder(b, seen) : null;
  const effective =
    ready(b) || (!b.open && count === total && !b.unexpected)
      ? order
      : { ...order, key: "sequence" as const };
  const sorted = orderResults(b, effective, manual);
  const { goal, options, picks } = carryOptions(b, sorted, overrides);
  const added = new Set(
    picks
      .filter((p) => verdict(sorted[p.position - 1].entry) === "出售")
      .map((p) => p.id),
  );
  // A manual upgrade must disappear from every positional sale hint.
  // The user's rules and the saved evaluation stay unchanged.
  const cells = sorted.map((cell) => {
    const { entry } = cell;
    if (!added.has(entry.id) || !entry.after) return cell;
    return {
      ...cell,
      entry: {
        ...entry,
        after: {
          ...entry.after,
          action: "强化",
          target: goal,
          reasons: ["本批手动改为强化，原建议出售", ...entry.after.reasons],
        },
      },
    };
  });
  const stage = batchStage(b);
  const complete = latest && !b.open && total <= 30 && !b.unexpected;
  const list = cells.map((x) => x.entry.id);
  const sales = cells.filter(({ entry }) => verdict(entry) === "出售");
  const sell = sales.length;
  const proof = JSON.stringify([
    b.number,
    effective,
    list,
    sales.map((s) => s.entry.id),
  ]);
  const verified = aligned && checked === proof && !edit && !adjusting;
  const active =
    cells.find(({ entry }) => entry.id === focus) ??
    sales[0] ??
    cells.find(({ entry }) => entry.after) ??
    cells[0];
  const tied = cells.filter((x) => x.start !== x.end).length;
  const table = only ? sales : cells;
  const resultNote = b.unexpected
    ? "实收符文或档位与预选不一致，请根据属性核对，已停用按格提示。"
    : total > 30
      ? "本次变动超过游戏一批的数量，请按属性核对。"
      : !latest
        ? "历史批次仅用于查看前后变化。"
        : estimated
          ? "含屏读估算，请逐枚核对属性。收到 SWEX 结果后自动核实。"
          : !ready(b)
            ? b.open
              ? "等待完整结果。按选批顺序占位，集齐后按强化后的属性排序。"
              : "未集齐结果，请按属性核对。"
            : edit
              ? from
                ? "再点另一格进行交换。"
                : "依次点击要交换的两个格子。"
              : verified
                ? "已核对。请保持游戏排序和筛选不变，已售格仍占位。"
                : "对照游戏结果窗口的总数、排序方向和每一格。" +
                  (tied
                    ? "有 " + tied + " 枚同值，按 ID 预排，可用校序交换格位。"
                    : "");
  function reorder(next: Order) {
    sort(next);
    confirm("");
    grab("");
    calibrate(false);
    adjust([]);
  }
  function click(id: string) {
    show(id);
    if (adjusting && !edit) {
      const option = options.find((o) => o.id === id);
      if (option) setOverrides(new Map(overrides).set(id, !option.picked));
      return;
    }
    if (!edit) return;
    if (!from) {
      grab(id);
      return;
    }
    if (from !== id) {
      adjust(swapOrder(list, from, id));
      sort({ ...order, key: "manual" });
    }
    grab("");
  }
  const counts = ["出售", "强化", "保留", "复核", "保护", "忽略", "已售出"]
    .map((action) => ({
      action,
      count: cells.filter((x) => verdict(x.entry) === action).length,
    }))
    .filter(
      ({ action, count }) =>
        count ||
        action === "出售" ||
        action === "复核" ||
        action === (stage === 15 ? "保留" : "强化"),
    );
  const columns = 5;
  return (
    <section
      className={
        "stage-results" + (total > 20 && total <= 30 ? " large-batch" : "")
      }
    >
      <div className="toolbar">
        <h2>
          第 {b.number} 批 {stage ? "· +" + stage : ""}
        </h2>
        <p className="mr-auto">
          {c.high_standard.enabled ? "高标准" : "基础评分"} ·{" "}
          <span className="wide-only">{stamp(b.time)} · </span>
          {b.previous ? "接第 " + b.previous + " 批 · " : ""}
          {estimated ? "屏读 " + estimated + " 枚待核实" : b.source}
        </p>
        {b.open && (
          <Button variant="outline" onClick={stop} disabled={busy}>
            结束等待
          </Button>
        )}
        {complete && (!goal || !picks.length) && !adjusting && (
          <Button variant="outline" onClick={selectBatch}>
            选下一批
          </Button>
        )}
      </div>
      {latest && !!stage && goals.includes(stage) && (
        <div className="stage-strip" aria-label="当前强化档位">
          {goals.map((n) => (
            <span key={n} className={n === stage ? "now" : ""}>
              +{n}
              {n === stage && (b.open ? " 等待" : n === 15 ? " 终档" : " 复评")}
            </span>
          ))}
        </div>
      )}
      <div className="batch-counts" aria-live="polite">
        <div>
          <small>{estimated ? "已读结果" : "收到结果"}</small>
          <strong>
            {count} / {total}
          </strong>
        </div>
        {counts.map(({ action, count }) => (
          <div className={cls(action)} key={action}>
            <small>
              {action === "强化" && goal
                ? "强化 +" + goal
                : action === "保留"
                  ? "+15 保留"
                  : action === "出售"
                    ? "建议出售"
                    : action}
            </small>
            <strong>{count}</strong>
          </div>
        ))}
      </div>
      {b.open && (
        <div className="progress-line">
          <i style={{ width: (count / total) * 100 + "%" }} />
        </div>
      )}
      {latest && goal && !!options.length && (
        <div className="stage-next">
          <div className="toolbar">
            <b className="mr-auto">
              选入 {picks.length} / {total} 枚
            </b>
            <Button
              variant="outline"
              disabled={edit}
              onClick={() => {
                confirm("");
                setAdjusting(!adjusting);
              }}
            >
              {adjusting ? "完成调整" : "调整去留"}
            </Button>
            <Button
              disabled={busy || !picks.length || edit || adjusting}
              onClick={() => advance(picks)}
            >
              跟踪 +{goal} · {picks.length} 枚
            </Button>
          </div>
          <p>
            {adjusting ? (
              "点格子调整是否带入下一档。灰色格不可选。"
            ) : (
              <span className={goal === 15 && total <= 20 ? "" : "wide-only"}>
                {goal === 15
                  ? "+12 副属性已定型。升 +15 只提升主属性。"
                  : "默认带入建议强化的符文。请在游戏中处理出售，再跟踪下一档。"}
              </span>
            )}
            {!!added.size && (
              <b className="caution">
                {" "}
                已手动改为强化 {added.size} 枚，已从本批出售清单移除。
              </b>
            )}
          </p>
        </div>
      )}
      {complete &&
        stage === 15 &&
        count > 0 &&
        b.entries.every((e) => e.sold || e.after?.level === 15) && (
          <p className="my-2">已到 +15。按下方建议处理后可选下一批。</p>
        )}
      {total <= 30 && (
        <>
          {!b.open && (
            <div className="toolbar result-sort">
              <b className="wide-only">游戏结果排序</b>
              <Sorter c={c} result value={order} change={reorder} />
              {scanned && (
                <Button
                  variant="outline"
                  onClick={() => {
                    reorder({ ...order, key: "manual" });
                    adjust(scanned);
                  }}
                >
                  采用读取顺序
                </Button>
              )}
              {aligned && (
                <Button
                  disabled={adjusting}
                  variant={edit ? "default" : "outline"}
                  onClick={() => {
                    calibrate(!edit);
                    confirm("");
                    grab("");
                  }}
                >
                  <ArrowRightLeft />
                  {edit ? "完成校序" : "校序"}
                </Button>
              )}
              {aligned && !edit && !adjusting && (
                <label className="check-order ml-auto">
                  <input
                    type="checkbox"
                    checked={verified}
                    onChange={(e) => confirm(e.target.checked ? proof : "")}
                  />{" "}
                  已核对<span className="wide-only">数量与</span>格序
                </label>
              )}
            </div>
          )}
          <p className={"my-2 " + (aligned && !edit ? "wide-only" : "")}>
            {resultNote}
          </p>
          {aligned && order.key === "acquired" && <p>获得顺序按 ID 推算。</p>}
          {aligned && order.key === "sequence" && (
            <p>按预选或文件中的记录顺序展示，请确认与游戏一致。</p>
          )}
          {!b.open && (sell > 0 || verified) && (
            <div className={"sale-guide " + (verified ? "verified" : "")}>
              {verified ? (
                sell ? (
                  <>
                    <b>建议出售</b>
                    {sales.map(({ entry, position }) => (
                      <button
                        onClick={() => show(entry.id)}
                        key={entry.id}
                        title={location(position, columns)}
                      >
                        #{position}
                        <span className="sale-location">
                          {" "}
                          · {location(position, columns)}
                        </span>
                      </button>
                    ))}
                  </>
                ) : (
                  "本批没有待出售符文"
                )
              ) : (
                <>
                  <Info />{" "}
                  <span className="wide-only">
                    {sell
                      ? "下方有 " + sell + " 枚出售建议。"
                      : "暂无出售建议。"}
                  </span>
                  {estimated
                    ? "屏读估算请按属性核对，未启用按格出售提示。"
                    : "未确认格序前请按属性核对，勿按预排格号出售。"}
                </>
              )}
            </div>
          )}
          <div className="result-board">
            {cells.map(({ entry: e, position, start, end }) => {
              const g = (e.after ?? e.before)!;
              const action = verdict(e);
              const option = latest && options.find((o) => o.id === e.id);
              const tie = start !== end && !verified;
              return (
                <button
                  key={g.id}
                  title={
                    g.id +
                    "　" +
                    subString(g, c) +
                    "　" +
                    (e.issue ?? g.reasons.join("、"))
                  }
                  className={[
                    "result-cell",
                    cls(action),
                    active?.entry.id === g.id ? "focused" : "",
                    e.sold ? "sold" : "",
                    from === g.id ? "swapping" : "",
                    option && option.picked ? "next-pick" : "",
                    adjusting && !option ? "inactive" : "",
                  ].join(" ")}
                  onClick={() => click(g.id)}
                  aria-pressed={adjusting && option ? option.picked : undefined}
                >
                  <span>
                    <b>
                      {verified
                        ? "#" + position
                        : tie
                          ? "≈" + start + "–" + end
                          : ready(b)
                            ? "预 " + position
                            : "序 " + position}
                    </b>
                    <strong>
                      {added.has(g.id)
                        ? "手选"
                        : action === "等待" && b.goal
                          ? "待+" + b.goal
                          : action}
                      {action === "强化" && (
                        <i className={goal ? "same-target" : ""}>
                          {" "}
                          +{g.target}
                        </i>
                      )}
                    </strong>
                  </span>
                  <b>
                    {e.screen && "≈"}
                    {g.group}
                    {g.slot} +{g.level}
                  </b>
                  {option && (adjusting || overrides.size > 0) && (
                    <small className="carry-choice">
                      {option.picked ? "✓ 带入 +" + goal : "不带入"}
                    </small>
                  )}
                  <small>{displayKey(g, effective, c)}</small>
                  {!received(e, b.goal) &&
                    !e.sold &&
                    seen.some((x) => x.id === e.id) && (
                      <small>
                        屏读预估 · {seen.find((x) => x.id === e.id)?.action}
                      </small>
                    )}
                  {g.rolls && received(e, b.goal) && (
                    <small className="brief-roll">
                      满{interval(g.rolls.maxed)} 连{interval(g.rolls.chain)}
                    </small>
                  )}
                  <small>
                    {received(e, b.goal)
                      ? rollSummary(g, c) || "跳数未知"
                      : e.sold
                        ? "保留格位"
                        : e.position
                          ? (b.previous ? "上批 #" : "仓库 #") + e.position
                          : "等待读取"}
                  </small>
                  {e.screen && <small className="caution">屏读估算</small>}
                </button>
              );
            })}
          </div>
        </>
      )}
      {active && (
        <Focus
          c={c}
          g={(active.entry.after ?? active.entry.before)!}
          entry={active.entry}
          position={
            verified
              ? location(active.position, columns)
              : active.entry.position
                ? (b.previous ? "上批 #" : "原仓库 #") + active.entry.position
                : ""
          }
        />
      )}
      <div className="toolbar mt-5">
        <h2 className="mr-auto">强化前后</h2>
        <Button
          variant={!only ? "default" : "outline"}
          onClick={() => filter(false)}
        >
          全部 {total}
        </Button>
        <Button
          variant={only ? "default" : "outline"}
          onClick={() => filter(true)}
        >
          只看出售 {sell}
        </Button>
      </div>
      {total > 30 && <p>{resultNote}</p>}
      <table className="change-table">
        <thead>
          <tr>
            <th>格位 / 编号</th>
            <th>符文 / 主属性</th>
            <th>属性变化</th>
            <th>得分</th>
            <th>当前建议</th>
          </tr>
        </thead>
        <tbody>
          {table.map(({ entry: e, position }) => {
            const g = (e.after ?? e.before)!;
            const action = verdict(e);
            return (
              <tr
                key={e.id}
                className={active?.entry.id === e.id ? "viewing" : ""}
                onClick={() => show(e.id)}
              >
                <td>
                  <button onClick={() => show(e.id)}>
                    {verified
                      ? "#" + position + " · " + location(position, columns)
                      : e.position
                        ? (b.previous ? "上批 #" : "仓库 #") + e.position
                        : "按属性核对"}
                  </button>
                  <small>{shortId(e.id)}</small>
                </td>
                <td>
                  <b>
                    {g.group} {g.slot} 号
                  </b>{" "}
                  {e.before ? "+" + e.before.level : "?"} →{" "}
                  {e.after ? "+" + e.after.level : "…"}
                  <small>
                    {label(c, g.main)} +{g.value}
                  </small>
                </td>
                <td>
                  {changes(e, c) || "—"}
                  <small className="hit-note">
                    {e.after && rollSummary(g, c)}
                  </small>
                </td>
                <td>
                  {fmt(e.before?.score ?? null)} → {fmt(e.after?.score ?? null)}
                </td>
                <td>
                  <b className={"badge " + cls(action)}>
                    {action}
                    {action === "强化" ? " +" + g.target : ""}
                  </b>
                  <small>
                    {e.sold
                      ? "已售格保留"
                      : (e.issue ?? e.after?.reasons.join("、"))}
                  </small>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {!table.length && <p className="my-4">没有符合条件的记录</p>}
    </section>
  );
}
