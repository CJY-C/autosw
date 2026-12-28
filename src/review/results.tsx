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
  displayKey,
  location,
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
};
export function Results({
  account,
  batch: b,
  c,
  latest,
  stop,
  busy,
  seen,
}: ResultProps) {
  const [order, sort] = useOrder(account, "results", c, resultDefault);
  const [manual, adjust] = useState<string[]>([]);
  const [edit, calibrate] = useState(false);
  const [from, grab] = useState("");
  const [checked, confirm] = useState("");
  const [only, filter] = useState(false);
  const [focus, show] = useState("");
  const { count, total, sell } = summary(b);
  const aligned = latest && ready(b);
  const scanned = aligned ? scanOrder(b, seen) : null;
  const effective = ready(b) ? order : { ...order, key: "sequence" as const };
  const cells = orderResults(b, effective, manual);
  const list = cells.map((x) => x.entry.id);
  const proof = JSON.stringify([b.number, effective, list]);
  const verified = aligned && checked === proof && !edit;
  const sales = cells.filter(({ entry }) => verdict(entry) === "出售");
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
  const counts = actions.map(
    (action) => cells.filter((x) => verdict(x.entry) === action).length,
  );
  const columns = 5;
  return (
    <section>
      <div className="toolbar">
        <h2>
          第 {b.number} 批 {b.goal ? "· +" + b.goal : ""}
        </h2>
        <p className="mr-auto">
          {stamp(b.time)} · {b.source}
        </p>
        {b.open && (
          <Button variant="outline" onClick={stop} disabled={busy}>
            结束等待
          </Button>
        )}
      </div>
      <div className="batch-counts" aria-live="polite">
        <div>
          <small>收到结果</small>
          <strong>
            {count} / {total}
          </strong>
        </div>
        {["出售", "强化", "保留", "复核"].map((k, i) => (
          <div className={cls(k)} key={k}>
            <small>{["建议出售", "继续强化", "建议保留", "需复核"][i]}</small>
            <strong>{counts[actions.indexOf(k)]}</strong>
          </div>
        ))}
      </div>
      {b.open && (
        <div className="progress-line">
          <i style={{ width: (count / total) * 100 + "%" }} />
        </div>
      )}
      {b.open && (
        <p className="mb-3">
          已收到 {count} 枚。等待同一账号的 SWEX 结果或新整仓
          JSON，关掉本页后仍会在导入时复评。
        </p>
      )}
      {total <= 30 && (
        <>
          <div className="toolbar">
            <b>游戏结果排序</b>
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
            {aligned && !edit && (
              <label className="check-order ml-auto">
                <input
                  type="checkbox"
                  checked={verified}
                  onChange={(e) => confirm(e.target.checked ? proof : "")}
                />{" "}
                已核对数量与格序
              </label>
            )}
          </div>
          <p className="my-2">{resultNote}</p>
          {aligned && order.key === "acquired" && <p>获得顺序按 ID 推算。</p>}
          {aligned && order.key === "sequence" && (
            <p>按预选或文件中的记录顺序展示，请确认与游戏一致。</p>
          )}
          <div className={"sale-guide " + (verified ? "verified" : "")}>
            {verified ? (
              sell ? (
                <>
                  <b>建议出售</b>
                  {sales.map(({ entry, position }) => (
                    <button onClick={() => show(entry.id)} key={entry.id}>
                      #{position} · {location(position, columns)}
                    </button>
                  ))}
                </>
              ) : (
                "本批没有待出售符文"
              )
            ) : (
              <>
                <Info />{" "}
                {sell ? "下方有 " + sell + " 枚出售建议。" : "暂无出售建议。"}
                未确认格序前请按属性核对，勿按预排格号出售。
              </>
            )}
          </div>
          <div className="result-board">
            {cells.map(({ entry: e, position, start, end }) => {
              const g = (e.after ?? e.before)!;
              const action = verdict(e);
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
                  ].join(" ")}
                  onClick={() => click(g.id)}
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
                      {action}
                      {action === "强化" ? " +" + g.target : ""}
                    </strong>
                  </span>
                  <b>
                    {g.group}
                    {g.slot} +{g.level}
                  </b>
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
                          ? "仓库 #" + e.position
                          : "等待读取"}
                  </small>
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
                ? "原仓库 #" + active.entry.position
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
            <th>副属性变化</th>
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
                        ? "仓库 #" + e.position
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
                  <b className={"badge " + cls(action)}>{action}</b>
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
