import { useState, useMemo } from "react";
import { Star, PackageOpen, Swords, Search } from "lucide-react";
import { Report } from "../types";
import { Button } from "../button";
import {
  Aliases,
  Member,
  display,
  findUnits,
  isPriority,
  elements,
  styles,
} from "./model";
import { invoke } from "@tauri-apps/api/core";
import { Following } from "./advice";
import { Tracking } from "./model";
import { Planner } from "./planner";
import { Target, Options, suggested, optionsKey, defaults } from "./model";
import { Current } from "./sheet";
import { Inventory } from "./inventory";
import "./rta.css";

import { useLocal } from "./useLocal";
import { TeamPage } from "./team";
import { UsersRound } from "lucide-react";

function UnitTitle({
  u,
  aliases,
  save,
}: {
  u: Member;
  aliases: Aliases;
  save: (a: Aliases) => void;
}) {
  return (
    <div className="rta-line rta-title">
      <span className={"affinity element-" + u.attribute}>
        {elements[u.attribute] || "?"}
      </span>
      <div>
        <h2>
          {display(u, aliases)}{" "}
          <span>
            {u.stars || "?"}★ Lv.{u.level || "?"}{" "}
            {styles[u.style] && styles[u.style] + "型"}
          </span>
        </h2>
        <small>
          {u.master > 0 ? "图鉴 " + u.master + " · " : ""}实例 {u.id}
          {u.skills.length > 0 &&
            " · 技能 " + u.skills.map((x) => x[1]).join("/")}
        </small>
      </div>
      <input
        className="ml-auto"
        aria-label="本地别名"
        placeholder="本地别名"
        maxLength={18}
        value={aliases[u.id] ?? ""}
        onChange={(e) => save({ ...aliases, [u.id]: e.target.value })}
      />
    </div>
  );
}
export function RtaPage({
  account,
  report: r,
  refresh,
}: {
  account: string;
  report: Report;
  refresh: () => Promise<boolean>;
}) {
  const { members, mana, skipped_units, unknown_relics } = r.roster;
  const [tab, show] = useState("units");
  const [saving, saveStatus] = useState(false),
    [message, note] = useState("");
  async function apply(value: Tracking | null) {
    if (saving) return;
    saveStatus(true);
    note("");
    try {
      await invoke("rta_track", {
        account,
        revision: r.review.revision,
        value,
      });
      if (await refresh()) {
        show("following");
        document.querySelector("main")?.scrollTo(0, 0);
      }
    } catch (e) {
      note(String(e));
    } finally {
      saveStatus(false);
    }
  }
  const actions = { saving, apply };
  const [planning, view] = useState(false);
  const [targets, edit] = useLocal<Record<string, Target>>(
    "autosw.rta.targets.v1." + account,
    {},
  );
  const [options, change] = useLocal<Options>(optionsKey(account), defaults);
  const saveTarget = (t: Target) => edit({ ...targets, [t.id]: t });
  const [scope, filter] = useState(members.some(isPriority) ? "常用" : "全部");
  const [query, search] = useState("");
  const [selected, select] = useLocal("autosw.unit." + account, "");
  const [aliases, save] = useLocal<Aliases>("autosw.aliases." + account, {});
  const byId = useMemo(() => new Map(r.items.map((g) => [g.id, g])), [r.items]);
  const owners = useMemo(
    () => new Map(members.map((u) => [u.id, display(u, aliases)])),
    [members, aliases],
  );
  const units = findUnits(members, aliases, query, scope);
  const u = units.find((u) => u.id === selected) ?? units[0];
  return (
    <div className="rta-page">
      <div className="rta-tabs rta-line">
        <Button
          variant={tab === "units" ? "default" : "outline"}
          onClick={() => show("units")}
        >
          <Swords />
          魔灵与配装
        </Button>
        <Button
          variant={tab === "team" ? "default" : "outline"}
          onClick={() => show("team")}
        >
          <UsersRound />
          联合配装
        </Button>
        <Button
          variant={tab === "crafts" ? "default" : "outline"}
          onClick={() => show("crafts")}
        >
          <PackageOpen />
          精炼库存
        </Button>
        <Button
          variant={tab === "following" ? "default" : "outline"}
          onClick={() => show("following")}
        >
          当前需求{r.tracking ? " · " + r.tracking.advice.needs.length : ""}
        </Button>
        <small className="ml-auto">
          整仓蓝水 <b>{mana?.toLocaleString() ?? "未知"}</b>
        </small>
      </div>
      {message && <p className="rta-warn">{message}</p>}
      {tab === "following" ? (
        <Following r={r} actions={actions} byId={byId} owners={owners} />
      ) : tab === "crafts" ? (
        <Inventory r={r} />
      ) : tab === "team" && members.length ? (
        <TeamPage
          actions={actions}
          account={account}
          r={r}
          aliases={aliases}
          byId={byId}
          owners={owners}
          options={options}
          change={change}
          targets={targets}
          save={saveTarget}
        />
      ) : !members.length ? (
        <section className="empty">
          <h2>需要魔灵资料</h2>
          <p className="my-2">
            重新导入含 unit_list 和魔灵实例 ID 的 SWEX 整仓
            JSON。旧版保存的装备快照没有这些资料。
          </p>
          <p>也可导入随包附带的 rta-demo.json 试用。</p>
        </section>
      ) : (
        <>
          {(skipped_units > 0 || unknown_relics > 0) && (
            <p className="rta-warn">
              已略过 {skipped_units} 条无有效唯一 ID 的魔灵记录、
              {unknown_relics} 条未知遗物记录。
            </p>
          )}
          <div className="rta-layout">
            <section className="rta-roster">
              <div className="rta-line">
                <b>
                  魔灵 {units.length} / {members.length}
                </b>
                <select
                  className="ml-auto"
                  aria-label="魔灵范围"
                  value={scope}
                  onChange={(e) => filter(e.target.value)}
                >
                  {["常用", "已装备", "六星", "全部"].map((k) => (
                    <option key={k}>{k}</option>
                  ))}
                </select>
              </div>
              <label className="rta-search">
                <Search />
                <input
                  aria-label="搜索魔灵"
                  value={query}
                  placeholder="名称、属性或编号"
                  onChange={(e) => search(e.target.value)}
                />
              </label>
              <div className="unit-list">
                {units.map((x) => (
                  <button
                    key={x.id}
                    title={x.name + " · " + x.id}
                    aria-pressed={x.id === u.id}
                    onClick={() => select(x.id)}
                  >
                    <span className={"affinity element-" + x.attribute}>
                      {elements[x.attribute] || "?"}
                    </span>
                    <div>
                      <b>{display(x, aliases)}</b>
                      <small>
                        {x.arena.runes.filter(Boolean).length}/6 · #
                        {x.id.slice(-6)}
                      </small>
                    </div>
                    {x.favorite && (
                      <Star className="ml-auto" fill="currentColor" />
                    )}
                  </button>
                ))}
                {!units.length && (
                  <Button
                    variant="ghost"
                    onClick={() => {
                      filter("全部");
                      search("");
                    }}
                  >
                    重置筛选
                  </Button>
                )}
              </div>
              <small className="footnote">常用含收藏及 RTA 已装备</small>
            </section>
            {u ? (
              <section className="rta-work">
                <UnitTitle u={u} aliases={aliases} save={save} />
                <div className="rta-line my-3">
                  <div className="rta-switch">
                    <button
                      aria-pressed={!planning}
                      onClick={() => view(false)}
                    >
                      当前面板
                    </button>
                    <button aria-pressed={planning} onClick={() => view(true)}>
                      试配符文
                    </button>
                  </div>
                </div>
                {planning ? (
                  <Planner
                    actions={actions}
                    key={u.id}
                    u={u}
                    t={targets[u.id] ?? suggested(u)}
                    account={account}
                    r={r}
                    byId={byId}
                    owners={owners}
                    save={saveTarget}
                    o={options}
                    change={change}
                  />
                ) : (
                  <Current key={u.id} u={u} r={r} byId={byId} owners={owners} />
                )}
              </section>
            ) : (
              <section className="empty">没有匹配的魔灵</section>
            )}
          </div>
        </>
      )}
    </div>
  );
}
