import { SkillLab } from "./skills";
import { Presets } from "./library";
import { Ideal } from "./ideal";
import { EventPage, Scope } from "./events";
import {
  Libraries,
  Library,
  defaultLibrary,
  duplicate,
  editPreset,
  current,
  effectiveTarget,
} from "./model";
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
import { Target, Options, optionsKey, defaults } from "./model";
import { Current } from "./sheet";
import { Inventory } from "./inventory";
import "./rta.css";
import "./management.css";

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
  page,
  go,
  report: r,
  refresh,
}: {
  account: string;
  page: number;
  go: (page: number) => void;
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
        scopeTo(value ? "adopted" : "team");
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
  const [legacy] = useLocal<Record<string, Target>>(
    "autosw.rta.targets.v1." + account,
    {},
  );
  const [options, change] = useLocal<Options>(optionsKey(account), defaults);
  const [books, write] = useLocal<Libraries>(
    "autosw.rta.libraries.v2." + account,
    {},
  );
  const [source, scopeTo] = useState<Scope>(r.tracking ? "adopted" : "team");
  const ideal = page === 10;
  const libraries = useMemo(
    () =>
      Object.fromEntries(
        members.map((u) => {
          const saved = books[u.id];
          const lib = saved?.items?.length
            ? saved
            : defaultLibrary(u, legacy[u.id]);
          return [
            u.id,
            {
              ...lib,
              items: lib.items.map((p) => ({
                ...p,
                target: effectiveTarget(u, p.target),
              })),
            },
          ];
        }),
      ),
    [books, legacy, members],
  ) as Libraries;
  const library = (u: Member) => ({
    lib: libraries[u.id],
    write: (lib: Library) => write({ ...books, [u.id]: lib }),
    adopted: r.tracking?.settings.request.members.find((m) => m.id === u.id),
  });
  function saveTarget(t: Target) {
    write({ ...books, [t.id]: editPreset(libraries[t.id], t) });
  }
  const openEvent = (mode: Scope) => {
    scopeTo(mode);
    go(9);
  };
  const [scope, filter] = useState(members.some(isPriority) ? "常用" : "全部");
  const [query, search] = useState("");
  const [selected, select] = useLocal("autosw.unit." + account, "");
  const [aliases, save] = useLocal<Aliases>("autosw.aliases." + account, {});
  const byId = useMemo(() => new Map(r.items.map((g) => [g.id, g])), [r.items]);
  const owners = useMemo(
    () => new Map(members.map((u) => [u.id, display(u, aliases)])),
    [members, aliases],
  );
  const units = findUnits(members, aliases, query, scope, r.roster.catalog);
  const u = units.find((u) => u.id === selected) ?? units[0];
  const openIdeal = (unit: Member, key?: string, copy?: Target) => {
    filter("全部");
    search("");
    select(unit.id);
    const { lib, write } = library(unit);
    if (copy) write(duplicate(lib, copy));
    else if (key && lib.items.some((x) => x.key === key))
      write({ ...lib, active: key });
    show("units");
    go(10);
  };
  const switchTo = (tab: string) => {
    show(tab);
    go(8);
  };
  if (page === 9)
    return (
      <div className="rta-page">
        <EventPage
          account={account}
          r={r}
          libraries={libraries}
          byId={byId}
          owners={owners}
          unit={u}
          options={options}
          mode={source}
          setMode={scopeTo}
          ideal={openIdeal}
          team={() => switchTo("team")}
        />
      </div>
    );
  return (
    <div className="rta-page">
      {!ideal && (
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
          <button
            className="rta-link"
            onClick={() =>
              openEvent(
                tab === "following" && r.tracking
                  ? "adopted"
                  : tab === "units"
                    ? "solo"
                    : "team",
              )
            }
          >
            活动自选 →
          </button>
          <small className="ml-auto">
            整仓蓝水 <b>{mana?.toLocaleString() ?? "未知"}</b>
          </small>
        </div>
      )}
      {message && <p className="rta-warn">{message}</p>}
      {!ideal && tab === "following" ? (
        <Following r={r} actions={actions} byId={byId} owners={owners} />
      ) : !ideal && tab === "crafts" ? (
        <Inventory r={r} />
      ) : !ideal && tab === "team" && members.length ? (
        <TeamPage
          actions={actions}
          account={account}
          r={r}
          aliases={aliases}
          byId={byId}
          owners={owners}
          options={options}
          change={change}
          library={library}
          ideal={openIdeal}
          wishes={() => openEvent("team")}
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
                        {ideal
                          ? books[x.id] || legacy[x.id] || x.leo
                            ? libraries[x.id].items.length + " 套"
                            : "未设目标"
                          : x.arena.runes.filter(Boolean).length + "/6"}{" "}
                        · #{x.id.slice(-6)}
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
                {!ideal && (
                  <div className="rta-line my-3">
                    <div className="rta-switch">
                      <button
                        aria-pressed={!planning}
                        onClick={() => view(false)}
                      >
                        当前面板
                      </button>
                      <button
                        aria-pressed={planning}
                        onClick={() => view(true)}
                      >
                        试配符文
                      </button>
                    </div>
                    <button className="rta-link" onClick={() => openIdeal(u)}>
                      编辑理想面板与权重 →
                    </button>
                    <button
                      className="rta-link ml-auto"
                      onClick={() => openEvent("solo")}
                    >
                      活动自选
                    </button>
                  </div>
                )}
                {(planning || ideal) && (
                  <Presets key={"presets-" + u.id} u={u} control={library(u)} />
                )}
                {ideal ? (
                  <Ideal
                    key={u.id}
                    account={account}
                    u={u}
                    r={r}
                    t={current(libraries[u.id]).target}
                    save={saveTarget}
                    o={options}
                    change={change}
                    preview={() => {
                      view(true);
                      switchTo("units");
                    }}
                    wishes={() => openEvent("solo")}
                    team={() => switchTo("team")}
                    owners={owners}
                    byId={byId}
                  />
                ) : planning ? (
                  <Planner
                    actions={actions}
                    key={u.id}
                    u={u}
                    t={current(libraries[u.id]).target}
                    account={account}
                    r={r}
                    byId={byId}
                    owners={owners}
                    save={saveTarget}
                    o={options}
                    change={change}
                  />
                ) : (
                  <>
                    <SkillLab
                      key={"skills-" + u.id}
                      u={u}
                      account={account}
                      r={r}
                      byId={byId}
                    />
                    <Current
                      key={"equipment-" + u.id}
                      u={u}
                      r={r}
                      byId={byId}
                      owners={owners}
                    />
                  </>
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
