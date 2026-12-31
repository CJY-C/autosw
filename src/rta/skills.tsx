import { useState, useMemo, useEffect } from "react";
import { useBattle } from "./useBattle";
import type { Config, Report, Row } from "../types";
import { label } from "../types";
import { Button } from "../button";
import {
  BattleInput,
  Entry,
  forecast,
  displayDamage,
  GearPair,
  liveLevel,
  ArtifactRanking,
  rankArtifacts,
  scenario,
  artTotals,
  Scenario,
  Skill,
  skillBonus,
  swapArts,
  unavailable,
  wornArts,
  allowedArt,
  leaderElements,
} from "./damage";
import {
  Build,
  elements,
  initialTiming,
  Member,
  Stats,
  Target,
  Timing,
  towerValue,
} from "./model";
import { Curve, Trace, rounded } from "./curve";
import { useLocal } from "./useLocal";
import { TowerNote } from "./pace";

const names: Record<string, string> = {
  "Attack Power": "攻击",
  HP: "体力",
  "Attack Speed": "速度",
  Defense: "防御",
  "Critical Rate": "暴率",
  "Critical DMG": "暴伤",
  Accuracy: "命中",
  Resistance: "抵抗",
  General: "通用",
  Element: "同属性",
  Guild: "公会",
  Arena: "竞技场",
  Dungeon: "地下城",
  "Ignore DEF": "无视防御",
  "Ignore Damage Reduction": "无视减伤",
  "Cannot Critical Hit": "无法暴击",
  "Increase Attack Critical Chance": "提高暴击概率",
  "Elemental Advantage": "属性优势",
  Bomb: "炸弹",
  "Increase Damage": "增伤",
  "Critical Hit": "暴击",
  "Decrease ATB": "减条",
  "Increase ATB": "拉条",
  "Additional Attack": "追加攻击",
  "Continuous DMG": "持续伤害",
  "Decrease DEF": "破防",
  "Decrease ATK": "降攻",
  "Increase ATK": "加攻",
  "Increase DEF": "加防",
  "Debuff Bonus Damage": "按负面效果增伤",
  Counter: "反击",
  Stun: "眩晕",
  "Decrease ATK SPD": "减速",
  "Increase ATK SPD": "加速",
  "Remove Buff": "移除增益",
  "Self-Heal": "自身恢复",
  Heal: "恢复",
  "Additional Turn": "追加回合",
  Cleanse: "净化",
  Provoke: "挑衅",
  "Increase Glancing Hit Chance": "增加未命中",
  "Absorb ATB": "吸条",
  Brand: "烙印",
  Sleep: "睡眠",
  Immunity: "免疫",
  Unrecoverable: "禁疗",
  "Decrease Damage": "减伤",
  Freeze: "冰冻",
  "Ally Attack": "夹攻",
  Shield: "护盾",
  "Guaranteed Critical Hit": "必定暴击",
  Revive: "复活",
  "Beneficial Effects Blocked": "禁强化",
  "Increase Cooltime": "延长冷却",
  "Reduce Cooltime": "缩短冷却",
  ATK: "攻击",
  DEF: "防御",
  SPD: "速度",
  "MAX HP": "最大体力",
  "Target MAX HP": "目标最大体力",
  "Target Current HP %": "目标剩余体力比例",
  "Current HP %": "自身剩余体力比例",
  "Target SPD": "目标速度",
  "Current HP": "当前体力",
  "Missing HP": "已损体力",
};
const explain = (s: string) => names[s] ?? s;
export function formula(s: Skill) {
  return (
    s.formula
      ?.replace(/\{([^}]+)\}/g, (_, key) => explain(key))
      .replaceAll("*", " × ")
      .replaceAll("(Fixed)", "（固定）") || "无直接伤害倍率"
  );
}
function leader(entry: Entry) {
  const l = entry.unit.leader;
  if (!l) return "";
  return (
    " · 队长技　" +
    explain(l.area) +
    (l.element
      ? " · " + (elements[leaderElements.indexOf(l.element)] || l.element)
      : "") +
    " " +
    explain(l.attribute) +
    " +" +
    l.amount +
    "%"
  );
}
type Context = {
  account: string;
  r: Report;
  u: Member;
  byId: Map<string, Row>;
  t?: Target;
  save?: (t: Target) => void;
  build?: Build | null;
  borrow?: boolean;
  timing?: Timing;
  cap?: number;
  expanded?: boolean;
};
function equipment({ u, t, r, byId, build, borrow }: Context) {
  const from = wornArts(u, byId);
  const ids = build?.artifacts ?? t?.artifacts;
  const marks = new Set(r.marks);
  const pair = from.map((g, i) =>
    ids?.[i] ? byId.get(ids[i]!) : g,
  ) as GearPair;
  const valid =
    !!build ||
    !ids?.some(
      (id, i) =>
        id &&
        (!pair[i] ||
          pair[i]!.slot !== i + 1 ||
          !allowedArt(u, pair[i]!, !!borrow, marks)),
    );
  return { from, pair, valid };
}
export function SkillLab(props: Context) {
  const { r, u } = props;
  const entry = r.roster.catalog[u.master];
  const [open, toggle] = useState(!!props.expanded);
  return (
    <div className="skill-lab">
      <button
        aria-expanded={open}
        className="skill-toggle"
        onClick={() => toggle(!open)}
      >
        <span>
          <b>技能、神器与伤害曲线</b>　{entry?.unit.name}
          {entry && leader(entry)}
        </span>
        <span>{open ? "收起" : "展开"}</span>
      </button>
      {open &&
        (entry?.skills.length ? (
          <SkillView key={u.id} {...props} entry={entry} />
        ) : (
          <>
            <small className="mt-3">
              离线图鉴未收录该形态。技能{" "}
              {u.skills.map(([id, l]) => "#" + id + " Lv." + l).join(" · ") ||
                "未导出"}
              ，无法预测伤害。
            </small>
            <Artifacts key={u.id} {...props} pair={equipment(props).pair} />
          </>
        ))}
    </div>
  );
}
function SkillView(props: Context & { entry: Entry }) {
  const { entry, u, r, t, build, account, cap } = props;
  const {
    skill: s,
    current: c,
    change,
    choose,
  } = useBattle(account, u.id, entry, cap);
  const [baseTiming] = useLocal(
    "autosw.rta.timing.v1." + account,
    initialTiming,
  );
  const timing = props.timing ?? baseTiming;
  const level = c.level || liveLevel(u, s) || 1;
  const { from, pair, valid } = equipment(props);
  const panel = u.arena.panel;
  const trial =
    build?.panel ?? (valid && panel ? swapArts(panel, from, pair) : null);
  const tower = towerValue(timing, r.roster);
  const lines: Trace[] = [];
  const context = { member: u, skill: s, timing, tower, scenario: c };
  if (panel)
    lines.push({
      name: "RTA 当前",
      color: "#697b95",
      input: { ...context, panel, arts: from },
    });
  if (trial && (build || t?.artifacts?.some(Boolean)))
    lines.push({
      name: build ? "仓库试配" : "仅换神器",
      color: "#087555",
      input: { ...context, panel: trial, arts: pair },
    });
  const input = lines.at(-1)?.input;
  const result = input && forecast(input);
  const rates = input && artTotals(input.arts);
  const display = result && displayDamage(result);
  if (input && t?.ideal?.some(Boolean)) {
    const stats = input.panel.stats.map((n, i) =>
      Math.max(n, t.ideal?.[i] || 0, t.min[i]),
    ) as Stats;
    if (stats.some((n, i) => n !== input.panel.stats[i]))
      lines.push({
        name: "补到目标",
        color: "#bd6c12",
        input: { ...input, panel: { ...input.panel, stats } },
      });
  }
  const unlisted = u.skills.filter(
    ([id]) => !entry.skills.some((s) => s.id === id),
  );
  return (
    <>
      <div className="skill-cards">
        {entry.skills.map((x) => {
          const lv = liveLevel(u, x);
          return (
            <button
              key={x.ref}
              aria-pressed={s === x}
              onClick={() => {
                choose(x.id);
              }}
            >
              <b>
                {x.slot > 0 ? x.slot + " 技" : "特殊"} · {x.name}
              </b>
              <small>
                Lv.{lv ?? "?"}/{x.max}　
                {x.passive
                  ? "被动"
                  : x.hits > 0
                    ? x.hits + " 段"
                    : "段数待核对"}
                {x.aoe ? " · 群攻" : ""}
                {x.random ? " · 随机" : ""}
              </small>
              <span>{formula(x)}</span>
            </button>
          );
        })}
      </div>
      <div className="rta-line my-2">
        <b>技能 #{s.id}</b>
        <span>{s.effects.map(explain).join(" · ")}</span>
        {s.cooltime > 0 && (
          <span>
            冷却 {s.cooltime - s.cooldowns.filter((n) => level >= n).length}{" "}
            回合
          </span>
        )}
        <small className="ml-auto">SWARFARM #{s.ref}</small>
      </div>
      {s.id === 7813 && (
        <p className="rta-warn">
          限制敌我战速，首领和同类被动例外。攻击时有减条效果。联合配装中可查看限速后的预估顺序。
        </p>
      )}
      {s.id === 7808 && (
        <p className="rta-warn">
          攻击 ×（7.5 − 2 × 自身剩余体力比例）。自身血量低于 30% 无视防御，正好
          30% 仍计算防御。
        </p>
      )}
      {!!unlisted.length && (
        <small className="unmet">
          未匹配导出技能 {unlisted.map(([id]) => "#" + id).join("、")}
          ，已按图鉴形态显示，请核对技能和等级。
        </small>
      )}
      {!valid && (
        <p className="rta-warn">
          所选神器已不可用，暂按当前 RTA 装备计算，请更换神器或跟随当前装备。
        </p>
      )}
      {s.formula && !s.passive && (
        <>
          <BattleOptions
            skill={s}
            c={c}
            level={level}
            known={liveLevel(u, s)}
            change={change}
          />
          <small>
            <TowerNote timing={timing} roster={r.roster} /> · 速度队长{" "}
            {timing.leader || 0}%
            {timing.leader_element
              ? "（仅" + elements[timing.leader_element] + "）"
              : ""}{" "}
            · 伤害技能升级 +{skillBonus(s, level)}%
          </small>
          {s.effects.includes("Cannot Critical Hit") && (
            <small>图鉴标记无法暴击，已忽略暴击与暴伤加成。</small>
          )}
          {s.effects.some((e) =>
            [
              "Increase Damage",
              "Debuff Bonus Damage",
              "Buff Bonus Damage",
              "Additional Attack",
              "Increase Attack Critical Chance",
              "Ignore Damage Reduction",
              "Bomb",
              "Elemental Advantage",
            ].includes(e),
          ) && (
            <small className="unmet">
              此技能有特殊条件。仅计算基础倍率与所选场景，请按实际触发情况调整段数、暴击或本体增伤。
            </small>
          )}
          {result && input && display ? (
            <>
              <Curve lines={lines} change={change} />
              <div className="hit-totals">
                <span>
                  技能本体 <b>{rounded(display.body)}</b>
                </span>
                <span>
                  神器追伤 <b>{rounded(display.extra)}</b>
                </span>
                <span>
                  单目标合计 <b>{rounded(display.total)}</b>
                </span>
              </div>
              <small>
                上方拆分按
                {build
                  ? "试配"
                  : valid && t?.artifacts?.some(Boolean)
                    ? "仅换神器"
                    : "当前装备"}
                计算 · {result.hits.length} 段 ·{" "}
                {result.fixed
                  ? "固定伤害"
                  : result.ignore
                    ? "无视防御"
                    : "有效防御 " + rounded(result.defense)}{" "}
                ·{" "}
                {result.fixed
                  ? "不暴击"
                  : "暴击概率 " + Math.round(result.crit * 100) + "%"}
              </small>
              <div className="source-bars">
                {display.sources.map((n, i) => (
                  <div key={i}>
                    <b>{["体力", "攻击", "防御", "速度"][i]}追伤</b>
                    <small>
                      {rounded(result.stats[i])} ×{" "}
                      {+(rates?.[218 + i] || 0).toFixed(3)}% / 击
                    </small>
                    <strong>{rounded(n)}</strong>
                  </div>
                ))}
              </div>
              <details className="rta-fold">
                <summary>逐击明细与预测边界</summary>
                {display.hits.map((h, i) => (
                  <div className="rta-line" key={i}>
                    <b>第 {i + 1} 击</b>
                    <span>敌方血量 {(h.ratio * 100).toFixed(1)}%</span>
                    <span>
                      本体 {rounded(h.body)} ＋ 追伤 {rounded(h.extra)}
                    </span>
                    <b className="ml-auto">{rounded(h.total)}</b>
                  </div>
                ))}
                <small>
                  按单目标、同倍率逐段估算，目标血量随上一击预估伤害下降，允许溢出伤害。高低血暴伤按对方剩余血量线性计算，首次暴伤仅首击。普通技能按
                  1000 ÷（1142 ＋ 3.572 × 有效防御）减伤，无视防御取防御
                  0。追伤不暴击、不吃防御和对属性增伤，计入烙印和额外减伤。按合计分配取整差额，逐击可能相差
                  1。
                </small>
                <small>
                  未自动计入其他技能被动、分段倍率变化、条件增伤、反射、持续伤害、炸弹、暴走、属性克制、偏斜、敌人行动及随机浮动。按目标属性触发神器增伤，校准暴击模式与场景后再比较。补到目标曲线仅表示把差额补齐，不代表仓库已有该配装。
                </small>
              </details>
            </>
          ) : (
            <p className="rta-warn">
              {unavailable(s, c) ||
                "当前数据或技能公式含未支持因素，无法预测。请对照图鉴。"}
            </p>
          )}
        </>
      )}
      {!s.formula && !s.passive && (
        <small>该技能缺少可用伤害倍率，保留效果信息。</small>
      )}
      <Artifacts
        {...props}
        pair={pair}
        input={valid && result ? input : undefined}
      />
    </>
  );
}
function BattleOptions({
  skill,
  c,
  change,
  known,
  level,
}: {
  skill: Skill;
  c: Scenario;
  known: number | null;
  level: number;
  change: (patch: Partial<Scenario>) => void;
}) {
  const field = (k: keyof Scenario, name: string, min: number, max: number) => (
    <label key={k}>
      {name}{" "}
      <input
        aria-label={name}
        type="number"
        min={min}
        max={max}
        value={Number(c[k]) || ""}
        placeholder="0"
        onChange={(e) =>
          change({
            [k]: Math.max(min, Math.min(max, Math.floor(+e.target.value))),
          })
        }
      />
    </label>
  );
  return (
    <div className="dmg-settings">
      <div className="rta-line">
        <select
          aria-label="技能等级"
          value={c.level}
          onChange={(e) => change({ level: +e.target.value })}
        >
          <option value={0}>
            {known ? "实读 Lv." + known : "未匹配 · 按 Lv.1"}
          </option>
          {Array.from({ length: skill.max }, (_, i) => (
            <option key={i} value={i + 1}>
              Lv.{i + 1} · +{skillBonus(skill, i + 1)}%
            </option>
          ))}
        </select>
        {field("hp", "自身血量 %", 1, 100)}
        {field("enemyDef", "目标防御", 0, 100000)}
        <select
          aria-label="目标属性"
          value={c.enemyElement}
          onChange={(e) => change({ enemyElement: +e.target.value })}
        >
          {elements.map((s, i) => (
            <option key={i} value={i}>
              {s ? "对" + s : "不限属性"}
            </option>
          ))}
        </select>
        <select
          aria-label="暴击模式"
          value={c.crit}
          onChange={(e) => change({ crit: e.target.value as Scenario["crit"] })}
        >
          <option value="average">暴率期望</option>
          <option value="always">全暴击</option>
          <option value="never">不暴击</option>
        </select>
        <select
          aria-label="无视防御"
          value={c.pierce}
          onChange={(e) =>
            change({ pierce: e.target.value as Scenario["pierce"] })
          }
        >
          <option value="auto">自动判定防御</option>
          <option value="on">无视防御</option>
          <option value="off">正常减伤</option>
        </select>
        {skill.random && skill.hits > 0 && field("hits", "实际命中段数", 0, 30)}
      </div>
      <div className="rta-line my-2">
        {(
          [
            "attackUp",
            "defenseUp",
            "speedUp",
            "critUp",
            "broken",
            "brand",
            "startFirst",
          ] as const
        ).map((k, i) => (
          <label key={k}>
            <input
              type="checkbox"
              checked={c[k]}
              onChange={(e) => change({ [k]: e.target.checked })}
            />{" "}
            {["攻强", "防强", "加速", "暴率提升", "破防", "烙印", "含首击"][i]}
          </label>
        ))}
        <select
          aria-label="出手方式"
          value={c.action}
          onChange={(e) =>
            change({ action: e.target.value as Scenario["action"] })
          }
        >
          <option value="own">自身回合</option>
          <option value="counter">反击</option>
          <option value="coop">受邀夹攻</option>
          <option value="trigger">发起夹攻</option>
        </select>
      </div>
      <details className="rta-fold">
        <summary>目标血量、段数、建筑与额外加成</summary>
        <div className="rta-line">
          {field("enemyHP", "目标最大体力", 1, 10000000)}
          {field("enemyLeft", "目标血量 %", 1, 100)}
          {field("enemySpeed", "目标战速", 1, 3000)}
          {skill.terms?.some((t) => t.includes("TARGET_ATK")) &&
            field("enemyAttack", "目标攻击", 1, 100000)}
          {skill.terms?.some((t) => t.includes("TARGET_ALIVE_CNT")) &&
            field("aliveEnemies", "存活敌人数", 1, 20)}
          {field("damagePct", "本体增伤 %", 0, 500)}
          {!skill.random &&
            skill.hits > 0 &&
            field("hits", "命中段数覆盖", 0, 30)}
          {field("attackPct", "基础攻击 %", 0, 300)}
          {field("defensePct", "基础防御 %", 0, 300)}
          {field("hpPct", "基础体力 %", 0, 300)}
          {field("extraCD", "额外暴伤 %", 0, 300)}
          {field("reduction", "目标减伤 %", 0, 100)}
          {field("cdReduction", "目标暴伤减免 %", 0, 300)}
          <button className="rta-link" onClick={() => change(scenario)}>
            重置战斗条件
          </button>
        </div>
        <small>
          非速度建筑、队长技和队伍增益可合计后填写。命中段数留空读图鉴值，随机技能需自行指定。战斗条件按账号保存，技能等级、段数和无视防御按魔灵与技能分别保留至关闭窗口。额外本体增伤与对属性增伤相加。
        </small>
      </details>
    </div>
  );
}

function artName(g: Row | undefined, c: Config) {
  return g
    ? g.group +
        " · " +
        label(c, g.main) +
        " +" +
        g.value +
        " · #" +
        g.id.slice(3)
    : "空位";
}
function useArtifactRanking(
  input: BattleInput | undefined,
  pool: Row[],
  min?: Stats,
  ideal?: Stats,
) {
  const key = input
    ? JSON.stringify([
        input.panel,
        input.arts.map((g) => g?.id),
        input.skill.id,
        input.scenario,
        input.timing,
        input.tower,
        min,
        ideal,
      ])
    : "";
  const [latest, set] = useState<{
    key: string;
    pool: Row[];
    result: ArtifactRanking;
  }>();
  useEffect(() => {
    if (!input) return;
    const task = rankArtifacts(input, pool, min, ideal);
    let timer: number;
    function step() {
      const start = performance.now();
      do {
        const batch = task.next();
        if (batch.done) {
          set({ key, pool, result: batch.value });
          return;
        }
      } while (performance.now() - start < 7);
      timer = window.setTimeout(step, 0);
    }
    if (pool.length > 80) timer = window.setTimeout(step, 100);
    else step();
    return () => window.clearTimeout(timer);
  }, [key, pool]);
  return latest?.pool === pool && latest.key === key
    ? latest.result
    : undefined;
}
function Artifacts({
  u,
  t,
  save,
  pair,
  input,
  r,
  borrow,
  byId,
}: Context & { pair: GearPair; input?: BattleInput }) {
  const [compare, start] = useState(false);
  const editable = !!save;
  const available = useMemo(() => {
    if (!editable) return [];
    const marks = new Set(r.marks);
    return r.items.filter((g) => allowedArt(u, g, !!borrow, marks));
  }, [editable, u, r.items, borrow, r.marks]);
  const ranked = useArtifactRanking(
    compare && editable ? input : undefined,
    available,
    t?.min,
    t?.ideal,
  );
  const selected = forecastIf(input);
  const original = wornArts(u, byId);
  const choose = (artifacts: (string | null)[]) => {
    if (t && save) {
      start(false);
      save({ ...t, artifacts });
    }
  };
  return (
    <div className="art-choices">
      <div className="rta-line">
        <b>{save ? "方案神器" : "已穿 RTA 神器"}</b>
        {save && (
          <button className="rta-link" onClick={() => choose([null, null])}>
            跟随当前装备
          </button>
        )}
        {save && input && (
          <Button
            className="ml-auto"
            variant="outline"
            onClick={() => start(!compare)}
          >
            {compare ? "收起比较" : "按此技能比较神器"}
          </Button>
        )}
      </div>
      {!r.roster.artifacts_known && (
        <p className="rta-warn">整仓神器归属不全，请核对两侧装备。</p>
      )}
      <div className="art-pair">
        {pair.map((g, i) => {
          const id = t?.artifacts?.[i];
          const options = available.filter((x) => x.slot === i + 1);
          return (
            <div key={i}>
              <small>{i ? "右 · 类型" : "左 · 属性"}</small>
              {save ? (
                <select
                  aria-label={i ? "类型神器" : "属性神器"}
                  value={id ?? ""}
                  onChange={(e) => {
                    const next = t?.artifacts?.slice() ?? [null, null];
                    next[i] = e.target.value || null;
                    choose(next);
                  }}
                >
                  <option value="">
                    跟随当前 · {artName(original[i], r.config)}
                  </option>
                  {id && !options.some((x) => x.id === id) && (
                    <option value={id}>不可用 · {id}</option>
                  )}
                  {options.map((x) => (
                    <option key={x.id} value={x.id}>
                      {artName(x, r.config)}
                    </option>
                  ))}
                </select>
              ) : (
                <b>{artName(g, r.config)}</b>
              )}
              <small>
                {g?.subs
                  .map((s) => label(r.config, s.code) + " " + s.base + "%")
                  .join(" · ")}
              </small>
              {g && g.warnings.some((s) => s !== "锁定状态未知") && (
                <small className="unmet">{g.warnings.join(" · ")}</small>
              )}
            </div>
          );
        })}
      </div>
      {compare && input && !ranked && (
        <small role="status">正在比较两侧神器组合…</small>
      )}
      {ranked && (
        <>
          <small>
            对比 {ranked.checked.toLocaleString()}{" "}
            对。保持当前符文，不增加任何已填面板差距。按该技能总伤害排序，未比较治疗、承伤、抵抗等收益。应用后将重新试配，采用前请核对队友占用。
          </small>
          {ranked.best.map((row, i) => (
            <div key={i} className="art-option">
              <div>
                <b>{rounded(row.total)} 总伤害</b> · 追伤 {rounded(row.extra)} ·
                较当前选择{" "}
                {Math.round(row.total) >= Math.round(selected?.total || 0)
                  ? "+"
                  : ""}
                {rounded(
                  Math.round(row.total) - Math.round(selected?.total || 0),
                )}
                <small>
                  {row.arts.map((g) => artName(g, r.config)).join("　/　")}
                </small>
              </div>
              <button
                className="rta-link"
                disabled={row.arts.every((g, j) => g?.id === pair[j]?.id)}
                onClick={() =>
                  choose(
                    row.arts.map((g, i) =>
                      g === original[i] ? null : (g?.id ?? null),
                    ),
                  )
                }
              >
                {row.arts.every((g, j) => g?.id === pair[j]?.id)
                  ? "已选"
                  : "用于试配"}
              </button>
            </div>
          ))}
        </>
      )}
    </div>
  );
}
function forecastIf(input?: BattleInput) {
  return input ? forecast(input) : undefined;
}
