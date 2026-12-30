import type { Row } from "../types";

export type Stats = [
  number,
  number,
  number,
  number,
  number,
  number,
  number,
  number,
];
export const statNames = [
  "体力",
  "攻击",
  "防御",
  "速度",
  "暴率",
  "暴伤",
  "抵抗",
  "命中",
];
export const elements = ["", "水", "火", "风", "光", "暗"];
export const styles = ["", "攻击", "防御", "体力", "辅助", "材料"];
export type Panel = { stats: Stats; sets: string[] };
export type Equipped = {
  runes: (string | null)[];
  artifacts: string[];
  panel: Panel | null;
  conflict: boolean;
};
export type Member = {
  id: string;
  master: number;
  name: string;
  attribute: number;
  style: number;
  level: number;
  stars: number;
  favorite: boolean;
  skills: [number, number][];
  base: Stats | null;
  relic: [number, number] | null;
  normal: Equipped;
  arena: Equipped;
};
export type Craft = {
  id: string;
  group: string;
  code: number;
  quality: number;
  ancient: boolean;
  universal: boolean;
  gem: boolean;
  amount: number;
  range: [number, number];
};
export type Roster = {
  members: Member[];
  crafts: Craft[];
  mana: number | null;
  upgrade_cost: number[];
  runes_known: boolean;
  artifacts_known: boolean;
  crafts_known: boolean;
  crafts_uncertain: boolean;
  skipped_units: number;
  skipped_crafts: number;
  unknown_relics: number;
  used: number;
};
export type Aliases = Record<string, string>;
export const display = (u: Member, aliases: Aliases) =>
  aliases[u.id]?.trim() || u.name;
export const hasRta = (u: Member) =>
  u.arena.runes.some(Boolean) || u.arena.artifacts.length > 0;
export const isPriority = (u: Member) => u.favorite || hasRta(u);
export const realmName = (arena: boolean) => (arena ? "RTA" : "普通");
export function findUnits(
  units: Member[],
  aliases: Aliases,
  query: string,
  scope: string,
) {
  const q = query.toLowerCase().trim();
  return units.filter(
    (u) =>
      (scope === "全部" ||
        (scope === "常用" && isPriority(u)) ||
        (scope === "已装备" && hasRta(u)) ||
        (scope === "六星" && u.stars === 6)) &&
      [
        display(u, aliases),
        u.name,
        u.id,
        u.master,
        styles[u.style],
        elements[u.attribute],
      ]
        .join(" ")
        .toLowerCase()
        .includes(q),
  );
}
export function source(g: Row, owners: Map<string, string>, target: string) {
  const name = (id: string) => owners.get(id) || "#" + id;
  return g.arena_owner === target
    ? "原位"
    : g.arena_owner
      ? "借自 " + name(g.arena_owner)
      : g.owner
        ? "普通 · " + name(g.owner)
        : "仓库";
}
export const delta = (n: number) => (n > 0 ? "+" + n : n < 0 ? String(n) : "—");
import type { Role } from "../types";
export type Target = {
  id: string;
  role: Role;
  sets: string[];
  main: [number, number, number];
  locks: (string | null)[];
  min: Stats;
  focus: number;
  boost?: number;
};
export type Options = {
  min_level: number;
  borrow: boolean;
  finish: boolean;
  budget?: number | null;
};
export type Timing = { leader: number; tower: number; spacing: number };
export type Request = Options & {
  members: Target[];
  variant?: number;
} & Partial<Timing>;
export type Build = {
  ids: string[];
  panel: Panel;
  changes: number;
  borrowed: number;
  upgrades: number;
  score: number;
  missing: Stats;
};
export type Preview = {
  id: string;
  counts: number[];
  checked: number;
  trimmed: boolean;
  notes: string[];
  choices: Build[];
};
export type Gap = {
  member: number;
  kind: "slot" | "pin" | "stat" | "fixed" | "order" | "combination";
  slot: number;
  group: string;
  main: number;
  stat: number | null;
  short: number;
  current: number;
  need: number;
  limit: number;
  ancient_limit: number;
  available: number;
  busy: number;
};
export type Team = {
  builds: (Build | null)[];
  complete: number;
  met: number;
  spacing_loss: number;
  compared: number;
  turns: {
    id: string;
    speed: number;
    tick: number;
    bar: number;
    tied: boolean;
    repeat: boolean;
  }[];
  contests: { rune: string; members: number[]; assigned: number | null }[];
  gaps: Gap[];
};
export type Plan = {
  revision: number;
  previews: Preview[];
  team: Team;
  advice: Advice;
};
export const defaults: Options = {
  min_level: 12,
  borrow: false,
  finish: false,
};
export const pieces = (name: string) =>
  ["迅速", "激怒", "猛攻", "绝望", "吸血", "暴走"].includes(name) ? 4 : 2;
export const capacity = (sets: string[]) =>
  6 - sets.reduce((sum, name) => sum + pieces(name), 0);
export const mainOptions = [
  [8, 2, 4, 6, 1, 3, 5],
  [9, 10, 2, 4, 6, 1, 3, 5],
  [2, 4, 6, 11, 12, 1, 3, 5],
];
export const caps = [2000000, 100000, 100000, 2000, 100, 1000, 100, 100];
export function suggested(u: Member): Target {
  const sets = u.arena.panel?.sets ?? [];
  const role = sets.includes("迅速")
    ? "lead"
    : sets.includes("绝望")
      ? "control"
      : u.style === 1
        ? "attack"
        : u.style === 2
          ? "defense"
          : u.style === 3
            ? "bruiser"
            : "support";
  return {
    id: u.id,
    role,
    sets: [],
    main: [0, 0, 0],
    min: [0, 0, 0, 0, 0, 0, 0, 0],
    locks: Array(6).fill(null),
    focus: 3,
  };
}
export const optionsKey = (account: string) =>
  "autosw.rta.options.v1." + account;
export function pin(target: Target, slot: number, id: string | null): Target {
  return {
    ...target,
    locks: target.locks.map((v, i) =>
      i === slot ? (v === id ? null : id) : v,
    ),
  };
}
export function projected(g: Row, finish: boolean): Row {
  if (!finish || g.level < 12 || g.level === 15) return g;
  const max = [0, 2448, 63, 160, 63, 160, 63, 0, 42, 58, 80, 64, 64];
  return { ...g, value: max[g.main], level: 15 };
}

export function moveMember(ids: string[], at: number, step: 1 | -1) {
  const to = at + step;
  if (to < 0 || to >= ids.length || !ids[at]) return ids;
  const next = ids.slice();
  [next[at], next[to]] = [next[to], next[at]];
  return next;
}
export function initialSquad(members: Member[]) {
  const ready = members.filter(
    (u) => u.base && !u.arena.conflict && u.style !== 5,
  );
  const priorities = ready.filter(isPriority);
  return (priorities.length ? priorities : ready).slice(0, 4).map((u) => u.id);
}
export function shortfall(g: Gap) {
  if (g.kind === "slot") return "缺少可用符文";
  if (g.kind === "pin") return "固定符文已缺失或与条件冲突";
  if (g.kind === "combination")
    return "没有可同时分配的组合，请放宽套装或更改固定号位";
  const stat = g.stat === null ? "" : statNames[g.stat];
  if (g.kind === "fixed")
    return stat + "差 " + g.short + "，已有主属性或固定号位限制，请先调整条件";
  const head = (g.kind === "order" ? "出手顺序差 " : stat + "差 ") + g.short;
  if (g.need > g.ancient_limit)
    return head + "，单枚不足以补齐，需要多件共同提升";
  return (
    head +
    "，副" +
    stat +
    (g.stat != null && g.stat < 3 ? "%" : "") +
    " ≥ " +
    g.need +
    "（当前 " +
    g.current +
    "，含精炼）" +
    (g.need > g.limit ? "，仅远古可达" : "")
  );
}

export type Need = {
  id: string;
  unit: string;
  level: number;
  stage: number | null;
  mana: number;
  trial: boolean;
  reason: string;
};
export type Purchase = {
  id: string;
  unit: string;
  price: number;
  before: Stats | null;
  after: Stats;
};
export type Work = {
  unit: string;
  id: string;
  stack: string;
  from: number;
  before: number;
  after: [number, number];
  low: Stats;
  high: Stats;
  optional: boolean;
};
export type Advice = {
  needs: Need[];
  purchases: Purchase[];
  work: Work[];
  buy_met: number;
  buy_complete: number;
  unknown_prices: number;
  over_budget: number;
  stock_mana: number | null;
  budget: number | null;
  trial_cost: number;
  next_cost: number;
  buy_cost: number;
  craft_note: string | null;
};
export type Tracking = { request: Request; excluded: string[] };
export type Tracked = {
  settings: Tracking;
  deferred: string[];
  advice: Advice;
  error: string | null;
  complete: number;
  met: number;
};
export type Apply = { saving: boolean; apply: (t: Tracking | null) => void };
export function powerCost(cost: number[], levels: number[], target: number) {
  if (
    !cost ||
    cost.length !== 16 ||
    !Number.isInteger(target) ||
    target > 15 ||
    target < 1 ||
    levels.some((n) => !Number.isInteger(n) || n < 0 || n >= target)
  )
    return null;
  return levels.reduce((sum, n) => sum + cost[target] - cost[n], 0);
}
