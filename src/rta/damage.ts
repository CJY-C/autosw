import type { Member, Panel, Stats, Timing } from "./model";
import type { Row } from "../types";

type Token = string | number;
export type Skill = {
  id: number;
  ref: number;
  name: string;
  slot: number;
  hits: number;
  max: number;
  cooltime: number;
  damage: number[];
  cooldowns: number[];
  effects: string[];
  formula?: string;
  terms?: Token[][];
  passive?: boolean;
  random?: boolean;
  aoe?: boolean;
};
export type Leader = {
  area: string;
  attribute: string;
  amount: number;
  element: string | null;
};
export type Entry = {
  unit: { name: string; ref: number; leader?: Leader };
  skills: Skill[];
};
export type Scenario = {
  hp: number;
  enemyHP: number;
  enemyLeft: number;
  enemyDef: number;
  enemySpeed: number;
  enemyAttack: number;
  aliveEnemies: number;
  damagePct: number;
  enemyElement: number;
  attackUp: boolean;
  defenseUp: boolean;
  speedUp: boolean;
  critUp: boolean;
  broken: boolean;
  brand: boolean;
  action: "own" | "coop" | "counter" | "trigger";
  pierce: "auto" | "on" | "off";
  attackPct: number;
  defensePct: number;
  hpPct: number;
  extraCD: number;
  reduction: number;
  cdReduction: number;
  level: number;
  hits: number;
  crit: "average" | "always" | "never";
  startFirst: boolean;
  cap?: number;
};
export const scenario: Scenario = {
  hp: 100,
  enemyHP: 30000,
  enemyLeft: 100,
  enemyDef: 1200,
  enemySpeed: 220,
  enemyAttack: 1500,
  aliveEnemies: 4,
  damagePct: 0,
  enemyElement: 0,
  attackUp: false,
  defenseUp: false,
  speedUp: false,
  critUp: false,
  broken: false,
  brand: false,
  action: "own",
  pierce: "auto",
  attackPct: 0,
  defensePct: 0,
  hpPct: 0,
  extraCD: 0,
  reduction: 0,
  cdReduction: 0,
  level: 0,
  hits: 0,
  crit: "average",
  startFirst: true,
};
export function preferredSkill(entry: Entry, selected: number) {
  return (
    entry.skills.find((sk) => sk.id === selected) ??
    entry.skills.find((sk) => sk.id === 7808) ??
    entry.skills.find((sk) => sk.formula && !sk.passive && sk.hits > 0) ??
    entry.skills[0]
  );
}
export function liveLevel(u: Member, s: Skill) {
  const rows = u.skills.filter((row) => row[0] === s.id);
  return rows.length === 1 && rows[0][1] >= 1 && rows[0][1] <= s.max
    ? rows[0][1]
    : null;
}
export function skillBonus(s: Skill, level: number) {
  return s.damage.slice(0, Math.max(0, level - 1)).reduce((a, b) => a + b, 0);
}
export const leaderElements = ["", "Water", "Fire", "Wind", "Light", "Dark"];
export function speedLead(e?: Entry) {
  const v = e?.unit.leader;
  if (
    !v ||
    v.attribute !== "Attack Speed" ||
    !["General", "Arena", "Element"].includes(v.area)
  )
    return null;
  const element =
    v.area === "Element" ? leaderElements.indexOf(v.element || "") : 0;
  if (v.area === "Element" && element <= 0) return null;
  return { leader: v.amount, leader_element: element };
}
export function fightSpeed(
  base: number,
  p: Panel,
  leader: number,
  tower: number,
) {
  const swift = p.sets.includes("迅速") ? 25 : 0;
  const flat = p.stats[3] - base - Math.ceil((base * swift) / 100);
  return (
    base +
    flat +
    Math.ceil(
      (base * (swift * 10 + leader * 10 + Math.round(tower * 10))) / 1000,
    )
  );
}
const variables = new Set([
  "ATK",
  "DEF",
  "ATTACK_TOT_HP",
  "ATTACK_SPEED",
  "ATTACK_CUR_HP_RATE",
  "ATTACK_LOSS_HP",
  "ATTACK_CUR_HP",
  "ATTACK_LV",
  "TARGET_TOT_HP",
  "TARGET_CUR_HP_RATE",
  "TARGET_CUR_HP",
  "TARGET_DEF",
  "TARGET_ATK",
  "TARGET_ALIVE_CNT",
  "TARGET_SPEED",
]);
function op(a: number, operator: Token, b: number) {
  switch (operator) {
    case "+":
      return a + b;
    case "-":
      return a - b;
    case "*":
      return a * b;
    case "/":
      return b ? a / b : NaN;
    case "^":
      return a ** b;
    default:
      return NaN;
  }
}
// SWARFARM's inner terms describe operations on one factor in sequence.
// Keep unrecognised symbols inert; no string is evaluated as code.
export function multiplier(
  terms: Token[][],
  vars: Record<string, number>,
): number | null {
  if (!terms.length || terms.length % 2 === 0) return null;
  let value = 0;
  for (let i = 0; i < terms.length; i += 2) {
    const t = terms[i];
    const ceil = t.at(-1) === "CEIL";
    const end = t.length - Number(ceil);
    const n = end - Number(t[end - 1] === "FIXED");
    if (n <= 0 || n % 2 === 0) return null;
    const get = (x: Token) =>
      typeof x === "number" ? x : variables.has(x) ? vars[x] : NaN;
    let f = get(t[0]);
    for (let j = 1; j < n; j += 2) f = op(f, t[j], get(t[j + 1]));
    if (ceil) f = Math.ceil(f);
    if (i && terms[i - 1].length !== 1) return null;
    value = i ? op(value, terms[i - 1][0], f) : f;
  }
  return Number.isFinite(value) && value >= 0 ? value : null;
}

export function unavailable(s: Skill, c: Scenario) {
  if (s.passive) return "被动独立列出，无法当作主动攻击计算";
  if (!s.terms?.length || s.slot < 1) return "缺少可解析的直接伤害倍率";
  if (s.hits <= 0)
    return "图鉴未确认直接攻击段数，无法把治疗、护盾或炸弹当作普通伤害";
  if (s.effects.includes("Guaranteed Critical Hit") && c.crit === "average")
    return "此技能可能必定暴击，请核对触发条件后选择全暴击或不暴击";
  if (s.random && !c.hits) return "随机攻击，请填本次命中同一目标的段数";
  if (s.effects.includes("Ignore DEF") && s.id !== 7808 && c.pierce === "auto")
    return "这项技能涉及无视防御，请手动确认本次是否触发";
  if (
    s.terms.some((t) => t.includes("FIXED")) &&
    (s.terms.filter((t) => t.includes("FIXED")).length > 1 ||
      s.terms.some((t, i) => i % 2 === 1 && ["+", "-"].includes(String(t[0]))))
  )
    return "固定伤害分段需单独建模";
  return "";
}
export type GearPair = [Row | undefined, Row | undefined];
export function artTotals(pair: GearPair) {
  const a: Record<number, number> = {};
  for (const g of pair)
    if (g)
      for (const s of g.subs) {
        if (s.base > 0 && Number.isFinite(s.base))
          a[s.code] = (a[s.code] || 0) + s.base;
      }
  return a;
}
export function wornArts(u: Member, byId: Map<string, Row>): GearPair {
  const pair: GearPair = [undefined, undefined];
  for (const id of u.arena.artifacts) {
    const g = byId.get(id);
    if (g && g.kind === "神器" && (g.slot === 1 || g.slot === 2))
      pair[g.slot - 1] = g;
  }
  return pair;
}
export function swapArts(p: Panel, from: GearPair, to: GearPair): Panel {
  const stats = p.stats.slice() as Stats;
  for (const g of from) if (g) stats[g.main - 100] -= g.value;
  for (const g of to) if (g) stats[g.main - 100] += g.value;
  return { stats, sets: p.sets };
}
export function allowedArt(
  u: Member,
  g: Row,
  borrow: boolean,
  marked: Set<string>,
) {
  if (
    g.kind !== "神器" ||
    g.level !== 15 ||
    marked.has(g.id) ||
    g.warnings.some(
      (x) => !["锁定状态未知", "缺少完整 RTA 装备信息"].includes(x),
    )
  )
    return false;
  if (!g.arena_owner && g.protected.includes("RTA 装备")) return false;
  if (!borrow && g.arena_owner && g.arena_owner !== u.id) return false;
  if (!(
    (g.main === 100 && g.value === 1500) ||
    ([101, 102].includes(g.main) && g.value === 100)
  ))
    return false;
  return g.slot === 1
    ? g.group === ["", "水", "火", "风", "光", "暗"][u.attribute]
    : g.slot === 2 &&
        g.group === ["", "攻击型", "防御型", "体力型", "辅助型"][u.style];
}
export type Hit = {
  body: number;
  extra: number;
  total: number;
  cd: number;
  ratio: number;
  raw: number;
};
export type Forecast = {
  total: number;
  body: number;
  extra: number;
  hits: Hit[];
  stats: number[];
  sources: number[];
  ignore: boolean;
  fixed: boolean;
  crit: number;
  bonus: number;
  level: number;
  estimated: boolean;
  defense: number;
};
export type BattleInput = {
  member: Member;
  skill: Skill;
  panel: Panel;
  arts: GearPair;
  tower: number;
  timing: Partial<Timing>;
  scenario: Scenario;
  // The backend already included Swift, tower and leader in event forecasts.
  combat?: number;
};
export function forecast({
  member: u,
  skill: s,
  panel,
  arts,
  tower,
  timing,
  scenario: c,
  combat,
}: BattleInput): Forecast | null {
  if (
    !u.base ||
    unavailable(s, c) ||
    !s.terms ||
    !(c.enemyHP > 0) ||
    !(
      c.hp > 0 &&
      c.hp <= 100 &&
      c.enemyLeft > 0 &&
      c.enemyLeft <= 100 &&
      c.enemyDef >= 0
    )
  )
    return null;
  const count = c.hits || s.hits;
  if (!Number.isInteger(count) || count < 1 || count > 30) return null;
  const level = c.level || liveLevel(u, s) || 1;
  if (!Number.isInteger(level) || level > s.max || level < 1) return null;
  const bonus = skillBonus(s, level);
  const a = artTotals(arts);
  const line = (code: number) => a[code] || 0;
  const up = (n: number, effect: number) =>
    1 + Math.floor((n * (100 + effect)) / 100) / 100;
  const hpRate = c.hp / 100;
  const pct = (i: number, n: number) => panel.stats[i] + (u.base![i] * n) / 100;
  const hp = pct(0, c.hpPct);
  const atk =
    pct(1, c.attackPct + (1 - hpRate) * line(200)) *
    (c.attackUp ? up(50, line(204) + line(226)) : 1);
  const def =
    pct(2, c.defensePct + (1 - hpRate) * line(201)) *
    (c.defenseUp ? up(70, line(205) + line(226)) : 1);
  const lead =
    timing.leader_element && timing.leader_element !== u.attribute
      ? 0
      : timing.leader || 0;
  let speed =
    ((combat ?? fightSpeed(u.base[3], panel, lead, tower)) +
      (u.base[3] * (1 - hpRate) * line(202)) / 100) *
    (c.speedUp ? up(30, line(206)) : 1);
  if (c.cap && !u.leo) speed = Math.min(speed, c.cap);
  const stats = [hp, atk, def, speed];
  const sources = stats.map((v, i) => (v * line(218 + i)) / 100);
  const add = sources.reduce((x, y) => x + y, 0);
  const fixed = s.terms.some((t) => t.includes("FIXED"));
  const ignore =
    c.pierce === "on" || (c.pierce === "auto" && s.id === 7808 && c.hp < 30);
  const defense = ignore ? 0 : c.enemyDef * (c.broken ? 0.3 : 1);
  const reduction = 1000 / (1142 + 3.572 * defense);
  // Artifact elemental IDs start at fire; unit attributes start at water.
  const element = c.enemyElement
    ? line([0, 301, 300, 302, 303, 304][c.enemyElement])
    : 0;
  const coop =
    c.action === "counter"
      ? line(208) + line(225)
      : c.action === "coop" || c.action === "trigger"
        ? line(209) + line(225)
        : 0;
  const own =
    (c.action === "own" || c.action === "trigger") && !s.aoe && !s.random
      ? line(224)
      : 0;
  const cd =
    panel.stats[5] +
    (s.slot <= 4 ? line(399 + s.slot) : 0) +
    (s.slot === 3 || s.slot === 4 ? line(410) : 0) +
    own +
    c.extraCD -
    c.cdReduction;
  const crit =
    fixed || s.effects.includes("Cannot Critical Hit") || c.crit === "never"
      ? 0
      : c.crit === "always"
        ? 1
        : Math.min(
            1,
            (panel.stats[4] +
              (c.critUp ? Math.floor((30 * (100 + line(207))) / 100) : 0)) /
              100,
          );
  const late = Math.max(0, 1 + ((c.brand ? 25 : 0) - c.reduction) / 100);
  const hits: Hit[] = [];
  let left = (c.enemyHP * c.enemyLeft) / 100;
  let body = 0;
  let extra = 0;
  for (let i = 0; i < count; i++) {
    const ratio = Math.max(0, left / c.enemyHP);
    const raw = multiplier(s.terms, {
      ATK: atk,
      DEF: def,
      ATTACK_SPEED: speed,
      ATTACK_TOT_HP: hp,
      ATTACK_CUR_HP_RATE: hpRate,
      ATTACK_CUR_HP: hpRate * hp,
      ATTACK_LOSS_HP: hp * (1 - hpRate),
      ATTACK_LV: u.level || NaN,
      TARGET_TOT_HP: c.enemyHP,
      TARGET_CUR_HP_RATE: ratio,
      TARGET_CUR_HP: left,
      TARGET_DEF: c.enemyDef * (c.broken ? 0.3 : 1),
      TARGET_ATK: c.enemyAttack,
      TARGET_ALIVE_CNT: c.aliveEnemies,
      TARGET_SPEED: c.enemySpeed,
    });
    if (raw == null) return null;
    const extraCd =
      ratio * line(222) +
      (1 - ratio) * line(223) +
      (c.startFirst && i === 0 ? line(411) : 0);
    const bonusCd = Math.max(0, cd + extraCd);
    const unit =
      raw *
      (1 + (element + coop + c.damagePct) / 100) *
      (fixed ? 1 : reduction * (1 + (bonus + bonusCd * crit) / 100)) *
      late;
    const total = unit + add * late;
    if (!Number.isFinite(total) || total < 0) return null;
    body += unit;
    extra += add * late;
    hits.push({
      body: unit,
      extra: add * late,
      total,
      raw,
      ratio,
      cd: bonusCd,
    });
    left = Math.max(0, left - total);
  }
  return {
    total: body + extra,
    body,
    extra,
    hits,
    stats,
    sources: sources.map((n) => n * late),
    ignore,
    fixed,
    crit,
    bonus,
    level,
    estimated: !c.level && !liveLevel(u, s),
    defense,
  };
}
export function targetShortfall(p: Panel, goal?: Stats) {
  return goal?.map((n, i) => Math.max(0, n - p.stats[i])) ?? [];
}
export type ArtifactRanking = {
  best: { total: number; arts: GearPair; extra: number }[];
  checked: number;
};
// The candidates are already filtered by allowedArt. Give the view a
// chance to respond to a new scene rather than blocking on all pairs.
export function* rankArtifacts(
  input: BattleInput,
  all: Row[],
  min?: Stats,
  ideal?: Stats,
): Generator<number, ArtifactRanking> {
  const slot = (i: number) => {
    const available: (Row | undefined)[] = all.filter((g) => g.slot === i + 1);
    const original = input.arts[i];
    if (!available.some((g) => g?.id === original?.id))
      available.unshift(original);
    return available;
  };
  const left = slot(0),
    right = slot(1);
  const floor = targetShortfall(input.panel, min);
  const soft = targetShortfall(input.panel, ideal);
  const best: ArtifactRanking["best"] = [];
  let checked = 0,
    visited = 0;
  for (const a of left)
    for (const b of right) {
      if (visited && visited % 128 === 0)
        yield visited / (left.length * right.length);
      visited++;
      const arts: GearPair = [a, b];
      const panel = swapArts(input.panel, input.arts, arts);
      if (
        targetShortfall(panel, min).some((n, i) => n > floor[i]) ||
        targetShortfall(panel, ideal).some((n, i) => n > soft[i])
      )
        continue;
      const result = forecast({ ...input, panel, arts });
      if (!result) continue;
      checked++;
      if (best.length >= 5 && result.total <= best.at(-1)!.total) continue;
      best.push({ total: result.total, arts, extra: result.extra });
      best.sort((x, y) => y.total - x.total);
      if (best.length > 5) best.pop();
    }
  return { best, checked };
}

// Keep the full precision for simulation and ranking. Allocate rounding
// remainders to the largest fractions so the displayed rows add up.
export function displayDamage(f: Forecast) {
  const total = Math.round(f.total),
    extra = Math.round(f.extra);
  const body = total - extra;
  const distribute = (raw: number[], target: number) => {
    const out = raw.map(Math.floor);
    const count = target - out.reduce((a, b) => a + b, 0);
    const order = raw
      .map((v, i) => ({ i, frac: v - out[i] }))
      .sort((a, b) => b.frac - a.frac);
    for (let i = 0; i < count && i < order.length; i++) out[order[i].i]++;
    return out;
  };
  const bodies = distribute(
    f.hits.map((h) => h.body),
    body,
  );
  const extras = distribute(
    f.hits.map((h) => h.extra),
    extra,
  );
  return {
    total,
    body,
    extra,
    sources: distribute(
      f.sources.map((v) => v * f.hits.length),
      extra,
    ),
    hits: f.hits.map((h, i) => ({
      ratio: h.ratio,
      body: bodies[i],
      extra: extras[i],
      total: bodies[i] + extras[i],
    })),
  };
}
