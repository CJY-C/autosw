import { useState } from "react";
import { label, ranks, Report } from "../types";
import { groups } from "../batch";
import { Craft } from "./model";

const total = (a: Craft[]) => a.reduce((n, x) => n + x.amount, 0);
export function Inventory({ r }: { r: Report }) {
  const { crafts, crafts_known, skipped_crafts, used, crafts_uncertain } =
    r.roster;
  const [gem, setGem] = useState(false),
    [type, setType] = useState(""),
    [code, setCode] = useState(0),
    [group, setGroup] = useState(""),
    [rank, setRank] = useState(0);
  const items = crafts
    .filter(
      (x) =>
        x.gem === gem &&
        (!type ||
          (x.ancient ? "远古" : x.universal ? "万能" : "普通") === type) &&
        (!group || x.group === group || x.universal) &&
        (!code || x.code === code) &&
        x.quality >= rank,
    )
    .sort(
      (a, b) =>
        b.quality - a.quality ||
        Number(b.universal) - Number(a.universal) ||
        groups.indexOf(a.group) - groups.indexOf(b.group) ||
        a.code - b.code,
    );
  return (
    <section>
      <div className="rta-line mb-3">
        <div className="rta-switch">
          {[false, true].map((t) => (
            <button
              key={String(t)}
              aria-pressed={t === gem}
              onClick={() => {
                setGem(t);
                setCode(0);
              }}
            >
              {t ? "宝石" : "精炼石"}{" "}
              {crafts_known ? total(crafts.filter((x) => x.gem === t)) : "—"}
            </button>
          ))}
        </div>
        <small>
          整仓库存{used > 0 ? " · 已记录消耗 " + used + " 颗" : ""} ·
          万能材料仅匹配普通符文
        </small>
      </div>
      {!crafts_known ? (
        <p className="rta-warn">
          档案没有 rune_craft_item_list。请重新导入含材料的 SWEX 整仓 JSON。
        </p>
      ) : (
        <>
          {(skipped_crafts > 0 || crafts_uncertain) && (
            <p className="rta-warn">
              {skipped_crafts > 0 &&
                "已跳过 " + skipped_crafts + " 组异常材料。"}
              {crafts_uncertain &&
                "有消耗无法核实，数量待更新。请同步整仓后再用石。"}
            </p>
          )}
          <div className="rta-line my-3">
            <select
              aria-label="材料类别"
              value={type}
              onChange={(e) => setType(e.target.value)}
            >
              <option value="">全部类别</option>
              {["普通", "远古", "万能"].map((v) => (
                <option key={v}>{v}</option>
              ))}
            </select>
            <select
              aria-label="材料套装"
              value={group}
              onChange={(e) => setGroup(e.target.value)}
            >
              <option value="">全部套装</option>
              {groups.map((v) => (
                <option key={v}>{v}</option>
              ))}
            </select>
            <select
              aria-label="材料属性"
              value={code}
              onChange={(e) => setCode(+e.target.value)}
            >
              <option value={0}>全部属性</option>
              {[1, 2, 3, 4, 5, 6, 8, ...(gem ? [9, 10, 11, 12] : [])].map(
                (v) => (
                  <option key={v} value={v}>
                    {label(r.config, v)}
                  </option>
                ),
              )}
            </select>
            <select
              aria-label="最低材料品质"
              value={rank}
              onChange={(e) => setRank(+e.target.value)}
            >
              {ranks.map((v, i) => (
                <option key={v} value={i}>
                  {v}
                  {i > 0 ? "及以上" : ""}
                </option>
              ))}
            </select>
            <b className="ml-auto">
              {items.length} 组 · {total(items)} 颗
            </b>
          </div>
          <p className="mb-2">
            {gem
              ? "范围表示转换后的副属性基础值。同属性转换保留精炼，换成不同属性会失去原精炼。"
              : "范围表示精炼加成。同一属性只取更高值，不会叠加。"}
            新增和出售材料以整仓为准。
          </p>
          <div className="rta-materials">
            {items.map((x) => (
              <div className="rta-stack" key={x.id}>
                <span className={"grade-" + x.quality}>{ranks[x.quality]}</span>
                <div>
                  <b>
                    {x.ancient ? "远古 · " : ""}
                    {x.group}
                  </b>{" "}
                  {label(r.config, x.code)}
                  <small>
                    {x.range.join(" – ")} · #{x.id}
                  </small>
                </div>
                <b className="ml-auto">× {x.amount}</b>
              </div>
            ))}
          </div>
          {!items.length && <p className="py-4">没有匹配的材料。</p>}
        </>
      )}
    </section>
  );
}
