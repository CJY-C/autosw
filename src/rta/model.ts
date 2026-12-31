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
  leo: boolean;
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
  role_weights: Record<Role, Stats>;
  catalog: Record<number, import("./damage").Entry>;
  speed_tower: { level: number; tenths: number; source: string } | null;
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
  catalog?: Roster["catalog"],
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
        catalog?.[u.master]?.unit.name,
        styles[u.style],
        elements[u.attribute],
        u.leo ? "风龙骑士 Leo 利奥" : "",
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
export type SpeedMode = "auto" | "normal" | "floor" | "zero";
export type Target = {
  speed?: SpeedMode;
  weights?: Stats | null;
  title?: string;
  id: string;
  role: Role;
  sets: string[];
  main: [number, number, number];
  locks: (string | null)[];
  artifacts?: (string | null)[];
  min: Stats;
  ideal?: Stats;
  focus: number;
  boost?: number;
};
export type Options = {
  min_level: number;
  borrow: boolean;
  finish: boolean;
  budget?: number | null;
};
export type Timing = {
  leader: number;
  tower: number;
  spacing: number;
  tower_half?: boolean;
  tower_auto?: boolean;
  order?: string[];
  arena?: boolean;
  leader_element?: number;
};
export const initialTiming: Timing = {
  leader: 0,
  tower: 0,
  tower_auto: true,
  spacing: 0,
};
export function orderFor(keys: string[], order?: string[]) {
  const keep = [...new Set(order ?? [])].filter((id) => keys.includes(id));
  return [...keep, ...keys.filter((id) => !keep.includes(id))];
}
export function timingFor(keys: string[], timing: Timing) {
  return {
    ...timing,
    order: timing.order?.length ? orderFor(keys, timing.order) : [],
  };
}
export function towerValue(timing: Partial<Timing>, roster: Roster) {
  return timing.tower_auto
    ? (roster.speed_tower?.tenths ?? 0) / 10
    : (timing.tower ?? 15) + (timing.tower_half ? 0.5 : 0);
}

export type Request = Options & {
  members: Target[];
  variant?: number;
} & Partial<Timing>;
export type Build = {
  ids: string[];
  artifacts: (string | null)[];
  panel: Panel;
  changes: number;
  borrowed: number;
  upgrades: number;
  score: number;
  missing: Stats;
  ideal_missing: Stats;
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
  kind: "slot" | "pin" | "stat" | "ideal" | "fixed" | "order" | "combination";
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
  leo_team: boolean;
  speeds: ({
    base: number;
    flat: number;
    swift: number;
    leader: number;
    tower_tenths: number;
    combat: number;
    effective: number;
    leo: boolean;
    short: number;
  } | null)[];
  compared: number;
  turns: {
    id: string;
    speed: number;
    effective: number;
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
  const role = u.leo
    ? "bruiser"
    : sets.includes("迅速")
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
    sets: u.leo ? [sets.includes("暴走") ? "暴走" : "绝望", "封印"] : [],
    speed: "auto",
    main: [0, 0, 0],
    min: [0, 0, 0, 0, 0, 0, 0, 0],
    locks: Array(6).fill(null),
    focus: u.leo
      ? 0
      : role === "attack"
        ? 1
        : role === "defense"
          ? 2
          : role === "lead" || role === "control"
            ? 3
            : 0,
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
  const head =
    (g.kind === "order"
      ? "出手顺序差 "
      : (g.kind === "ideal" ? "理想" : "") + stat + "差 ") + g.short;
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

export function speedFor(u: Member, t: Target) {
  return !t.speed || t.speed === "auto" ? (u.leo ? "zero" : "normal") : t.speed;
}
export function effectiveTarget(u: Member, t: Target): Target {
  return speedFor(u, t) !== "normal" && t.focus === 3 ? { ...t, focus: 0 } : t;
}
export function withSpeed(u: Member, t: Target, speed: SpeedMode): Target {
  // Do not drop IDs, set choices or stat floors when changing policies.
  // Incompatible choices are shown explicitly and can be corrected.
  return effectiveTarget(u, { ...t, speed });
}
export function labelTarget(t: Target) {
  return t.title?.trim() || t.sets.join("＋") || "自由配装";
}
export type Preset = { key: string; target: Target; compare: boolean };
export type Library = { active: string; items: Preset[] };
export type Libraries = Record<string, Library>;
export function defaultLibrary(u: Member, legacy?: Target): Library {
  const base = suggested(u);
  const items: Preset[] = [];
  const add = (key: string, t: Target) =>
    items.push({ key, target: effectiveTarget(u, t), compare: true });
  if (legacy) add("legacy", legacy);
  if (u.leo) {
    for (const set of base.sets[0] === "暴走"
      ? ["暴走", "绝望"]
      : ["绝望", "暴走"])
      add(set, { ...base, sets: [set, "封印"] });
  } else if (!items.length) add("base", base);
  return { items, active: items[0].key };
}
export function current(lib: Library) {
  return lib.items.find((p) => p.key === lib.active) ?? lib.items[0];
}
export function editPreset(lib: Library, target: Target): Library {
  const chosen = current(lib);
  if (target.id !== chosen.target.id) return lib;
  return {
    ...lib,
    items: lib.items.map((p) => (p === chosen ? { ...p, target } : p)),
  };
}
export function duplicate(
  lib: Library,
  source: Target = current(lib).target,
): Library {
  if (lib.items.length >= 6 || source.id !== current(lib).target.id) return lib;
  let n = 1;
  while (lib.items.some((p) => p.key === "copy" + n)) n++;
  const key = "copy" + n;
  const title = labelTarget(source).slice(0, 23) + " · 副本" + n;
  return {
    active: key,
    items: [...lib.items, { key, target: { ...source, title }, compare: true }],
  };
}
export function removePreset(lib: Library): Library {
  if (lib.items.length < 2) return lib;
  const items = lib.items.filter((x) => x !== current(lib));
  return { items, active: items[0].key };
}
// Compare effective constraints, independent of serde defaults, field order,
// title and the order in which required sets were selected.
export function signature(u: Member, t: Target) {
  const v = effectiveTarget(u, t);
  return JSON.stringify([
    v.id,
    v.role,
    speedFor(u, v),
    v.weights ?? null,
    [...v.sets].sort(),
    v.main,
    v.locks,
    v.artifacts ?? [null, null],
    v.min,
    v.ideal ?? emptyStats(),
    v.focus,
    v.boost ?? 0,
  ]);
}
export function matchingPreset(u: Member, lib: Library, target: Target) {
  const key = signature(u, target);
  const active = current(lib);
  if (signature(u, active.target) === key) return active;
  return lib.items.find((p) => signature(u, p.target) === key);
}
export function alternativesFor(
  units: Member[],
  targets: Target[],
  libraries: Libraries,
): Preset[] {
  return targets.flatMap((t) => {
    const u = units.find((x) => x.id === t.id);
    if (!u) return [];
    const seen = new Set([signature(u, t)]);
    return (libraries[t.id] ?? defaultLibrary(u)).items.filter((p) => {
      const key = signature(u, p.target);
      if (!p.compare || seen.has(key)) return false;
      seen.add(key);
      return true;
    });
  });
}

export function emptyStats(): Stats {
  return [0, 0, 0, 0, 0, 0, 0, 0];
}
export function setStat(
  t: Target,
  key: "min" | "ideal",
  i: number,
  value: number,
  offset = 0,
): Target {
  const stats = [...(t[key] ?? emptyStats())] as Stats;
  stats[i] = value > 0 ? Math.min(caps[i], Math.floor(value) + offset) : 0;
  return { ...t, [key]: stats };
}
export function fromPanel(u: Member, t: Target, p: Panel): Stats {
  return p.stats.map((v, i) =>
    i === 3 && speedFor(u, t) === "zero" ? 0 : Math.min(v, caps[i]),
  ) as Stats;
}
export function statsText(values?: Stats) {
  return (
    values
      ?.map((n, i) => (n ? statNames[i] + " " + n : ""))
      .filter(Boolean)
      .join(" · ") || ""
  );
}
export type Wish = {
  group: string;
  slot: number;
  main: number;
  subs: [number, number][];
  missing: number;
  available: number;
  busy: number;
  below: string[];
  after: Stats | null;
  combat: number | null;
  order_gap: number | null;
  met: boolean;
  gain: number;
  relief: number;
  ideal_gain: number;
  value: number;
  fallback: boolean;
};
export type Route = {
  unit: string;
  alternative: number | null;
  build: Build | null;
  combat: number | null;
  order_gap: number | null;
  speed_cap: number | null;
  artifacts: (string | null)[];
  zero: boolean;
  trimmed: boolean;
  note: string | null;
  choices: Wish[];
  remedies: { id: string; kind: string; reason: string }[];
};
export type WishList = { revision: number; routes: Route[] };
export type WishInput = {
  request: Request;
  excluded: string[];
  alternatives: Target[];
  ancient: boolean;
  group: string | null;
};
