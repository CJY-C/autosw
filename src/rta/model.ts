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
