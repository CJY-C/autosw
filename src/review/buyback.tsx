import { useState } from "react";
import { Button } from "../button";
import { type Report, type Sale, stamp, title, label, desc } from "../types";
import { Focus } from "./shared";

export function Buyback({
  r,
  busy,
  release,
}: {
  r: Report;
  busy: boolean;
  release: (id: string) => void;
}) {
  const receipts = r.review.sales ?? [];
  const offers = new Map(r.tracking?.advice.purchases.map((x) => [x.id, x]));
  const [filter, set] = useState("all");
  const [id, pick] = useState("");
  const [text, find] = useState("");
  const tags = [
    ["all", "出售记录"],
    ["available", "可回购"],
    ...(offers.size ? [["rta", "RTA 补缺"]] : []),
    ["returned", "已回购"],
    ["conflict", "待核对"],
  ];
  const eligible = (s: Sale) => !!s.listed && !s.restored && !s.conflict;
  const status = (s: Sale) =>
    s.conflict
      ? "conflict"
      : s.restored
        ? "returned"
        : eligible(s)
          ? "available"
          : "unconfirmed";
  const scope = filter === "rta" && !offers.size ? "all" : filter;
  const rows = receipts.filter(
    (s) =>
      (scope === "all" ||
        status(s) === scope ||
        (scope === "rta" && offers.has(s.row.id))) &&
      [s.row.id, title(s.row), label(r.config, s.row.main)]
        .join(" ")
        .includes(text.trim()),
  );
  const selected = rows.find((s) => s.row.id === id) ?? rows[0];
  const active = selected?.restored
    ? r.items.find((g) => g.id === selected.row.id)
    : undefined;
  return (
    <section className="buyback">
      <div className="toolbar">
        <h2 className="mr-auto">出售与回购</h2>
        <input
          type="search"
          aria-label="查找出售记录"
          placeholder="套装、主属性或编号"
          value={text}
          onChange={(e) => find(e.target.value)}
        />
      </div>
      <div className="toolbar my-3">
        {tags.map(([k, label]) => (
          <Button
            key={k}
            variant={scope === k ? "default" : "outline"}
            onClick={() => {
              set(k);
              pick("");
            }}
          >
            {label}{" "}
            {
              receipts.filter(
                (s) =>
                  k === "all" ||
                  status(s) === k ||
                  (k === "rta" && offers.has(s.row.id)),
              ).length
            }
          </Button>
        ))}
      </div>
      <p>
        请在游戏打开回购列表更新可用性。仅显示最近已确认的记录，价格和剩余时间以游戏为准。回购防误售持续到成功强化或手动解除。
      </p>
      <div className="receipt-list my-3">
        {rows.slice(0, 650).map((s) => (
          <button
            key={s.row.id}
            aria-pressed={selected === s}
            onClick={() => pick(s.row.id)}
          >
            <span>
              <b>
                {title(s.row)} +{s.row.level}
              </b>
              　{label(r.config, s.row.main)} {s.row.value}
              <small>
                {s.row.id}　{s.at ? stamp(s.at / 1000) : "出售时间未知"}
              </small>
            </span>
            <span>
              <b>
                {s.conflict
                  ? "待核对"
                  : s.restored
                    ? s.guard
                      ? "回购保护中"
                      : "已回购"
                    : s.listed
                      ? offers.has(s.row.id)
                        ? "RTA 补缺"
                        : "可回购"
                      : "未确认"}
              </b>
              <small>
                {s.listed && s.price != null
                  ? s.price.toLocaleString() + " 魔力石"
                  : s.count > 1
                    ? "已售 " + s.count + " 次"
                    : ""}
              </small>
            </span>
          </button>
        ))}
        {!rows.length && (
          <p className="my-4">暂无匹配记录。旧版插件不会写出回购事件。</p>
        )}
      </div>
      {selected && (
        <>
          <div className="toolbar">
            <h2 className="mr-auto">{active ? "当前仓库" : "出售时属性"}</h2>
            {selected.guard && active && (
              <Button
                disabled={busy}
                variant="outline"
                onClick={() => release(selected.row.id)}
              >
                解除回购防误售
              </Button>
            )}
          </div>
          <p className="my-1">出售时　{selected.advice}</p>
          {selected.listed && <p>列表确认　{stamp(selected.listed / 1000)}</p>}
          {offers.has(selected.row.id) && r.tracking && (
            <p className="strong-hit">
              RTA 补缺 ·{" "}
              {
                r.roster.members.find(
                  (m) => m.id === offers.get(selected.row.id)?.unit,
                )?.name
              }{" "}
              · 建议组合共 {offers.size} 枚，合计{" "}
              {r.tracking.advice.buy_cost.toLocaleString()} 蓝水。
              面板按整组买回估算，完整方案请在「RTA 配装 → 当前需求」核对。
            </p>
          )}
          {selected.conflict && <p className="caution">{selected.conflict}</p>}
          {active && (
            <p>
              买回前　+{selected.row.level}　{desc(selected.row, r.config)}
            </p>
          )}
          <Focus
            g={active ?? selected.row}
            c={r.config}
            position={
              active
                ? "回购于 " + stamp(selected.restored! / 1000)
                : "原属性按当前规则复评"
            }
          />
        </>
      )}
    </section>
  );
}
