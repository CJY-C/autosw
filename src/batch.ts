import type { Batch, Config, ResultEntry, Row } from "./types";

export const goals = [3, 6, 9, 12, 15];

export const groups = [
  "祝福",
  "守护",
  "迅速",
  "刀刃",
  "激怒",
  "集中",
  "忍耐",
  "猛攻",
  "绝望",
  "吸血",
  "暴走",
  "应报",
  "意志",
  "保护",
  "反击",
  "覆灭",
  "斗志",
  "决心",
  "发扬",
  "命中",
  "韧性",
  "封印",
  "无形",
];
const setRank = new Map(groups.map((s, i) => [s, i]));
export const fields = {
  primary: "主排序",
  set: "套装",
  stars: "星级",
  quality: "原品质",
  current: "当前品质",
  ancient: "远古",
  main: "主属性",
  level: "强化度",
  equipped: "已装备",
  slot: "号位",
  speed: "速度",
  rawSpeed: "精炼前速度",
  innate: "有固有",
  id: "ID",
  source: "原序",
};
export type Field = keyof typeof fields;
export type SortStep = { field: Field; desc: boolean };
export type SortPlan = {
  layout: "rows" | "packed" | "mixed";
  steps: SortStep[];
};
export type Order = {
  key:
    "acquired" | "grade" | "level" | "stat" | "raw" | "sequence" | "submitted";
  desc: boolean;
  stat: number;
  scheme: string;
  custom?: SortPlan;
};
export const initialOrder: Order = {
  key: "level",
  desc: false,
  stat: 8,
  scheme: "A",
};
export const resultOrder: Order = {
  key: "level",
  desc: false,
  stat: 8,
  scheme: "D",
};
export function restoredResultOrder(o: Order): Order {
  return o.key === "submitted" || o.key === "sequence"
    ? { ...o, key: "level", desc: false }
    : o;
}
export const keys = {
  acquired: "获得顺序",
  stat: "副属性",
  raw: "精炼前副属性",
  grade: "进化顺序",
  level: "强化度",
  sequence: "本批记录顺序",
  submitted: "SWEX 提交顺序",
};
const step = (field: Field, desc = false): SortStep => ({ field, desc });
const primary = step("primary");
const set = step("set");
const quality = step("quality", true);
const old = step("id");
const recent = step("id", true);
const source = step("source");
const rows = (...steps: SortStep[]): SortPlan => ({ layout: "rows", steps });
// Presets are hypotheses, independent of account, score and sale status.
// In a result window there are no slot row breaks. Apply only the keys.
export const schemes: Record<string, SortPlan> = {
  A: rows(primary, set, quality, recent),
  B: rows(primary, set, quality, old),
  C: rows(primary, set, old),
  D: rows(primary, set, recent),
  E: rows(set, primary, quality, recent),
  F: rows(set, primary, old),
  G: rows(primary, quality, set, recent),
  H: rows(primary, step("current", true), set, old),
  I: rows(primary, set, step("ancient", true), quality, recent),
  J: rows(primary, set, step("main"), quality, recent),
  K: rows(primary, recent),
  L: rows(primary, old),
  M: rows(primary, source),
  N: rows(primary, set, source),
  O: rows(primary, set, step("level", true), quality, recent),
  P: { layout: "mixed", steps: [primary, step("slot"), set, quality, recent] },
  Q: { layout: "mixed", steps: [primary, recent] },
  R: { layout: "mixed", steps: [primary, old] },
  S: { layout: "mixed", steps: [primary, source] },
  // Manage → Power-up Lv. Observed with descending levels. The direction
  // toggle applies only to the primary key, and IDs are compared numerically.
  T: rows(
    primary,
    step("stars", true),
    step("ancient", true),
    quality,
    set,
    recent,
  ),
};
export function planFor(order: Order): SortPlan {
  if (order.scheme === "custom" && order.custom) return order.custom;
  return schemes[order.scheme] ?? schemes.A;
}
export const directOrder = (o: Order) =>
  o.key === "sequence" || o.key === "submitted";
export function validOrder(o: Order, result: boolean, stats: number[]) {
  if (
    !o ||
    !Object.hasOwn(keys, o.key) ||
    (!result && directOrder(o)) ||
    !stats.includes(o.stat) ||
    typeof o.desc !== "boolean" ||
    (!Object.hasOwn(schemes, o.scheme) && o.scheme !== "custom")
  )
    return false;
  const p = o.custom;
  if (!p) return o.scheme !== "custom";
  return (
    ["mixed", "packed", "rows"].includes(p.layout) &&
    Array.isArray(p.steps) &&
    p.steps.length <= Object.keys(fields).length &&
    p.steps.every(
      (s) => s && Object.hasOwn(fields, s.field) && typeof s.desc === "boolean",
    ) &&
    new Set(p.steps.map((s) => s.field)).size === p.steps.length &&
    p.steps.some((s) => s.field === "primary") &&
    ["id", "source"].includes(p.steps.at(-1)!.field) &&
    !p.steps.slice(0, -1).some((s) => ["id", "source"].includes(s.field))
  );
}
export function sortSteps(o: Order) {
  const equivalent: Partial<Record<Order["key"], Field>> = {
    level: "level",
    grade: "stars",
    acquired: "id",
  };
  // A unique primary key makes any later keys irrelevant.
  const steps = planFor(o).steps.filter((s) => s.field !== equivalent[o.key]);
  return o.key === "acquired"
    ? steps.slice(0, steps.findIndex((s) => s.field === "primary") + 1)
    : steps;
}
export function orderLabel(o: Order, result: boolean) {
  if (directOrder(o)) return keys[o.key];
  const layout = planFor(o).layout;
  const parts =
    result || layout === "mixed"
      ? []
      : [layout === "rows" ? "分号位" : "号位↑"];
  for (const s of sortSteps(o)) {
    const field =
      s.field === "primary"
        ? keys[o.key]
        : s.field === "source"
          ? result
            ? "记录"
            : "导入"
          : fields[s.field];
    parts.push(field + ((s.field === "primary" ? o.desc : s.desc) ? "↓" : "↑"));
  }
  return parts.join(" · ");
}
export type StatRange = { sub: number; min: string; max: string };
export type Filter = StatRange & {
  group: string;
  slots: number[];
  origin: "all" | "normal" | "ancient";
  main: number;
  extra: StatRange[];
  includeInnate: boolean;
  hideEquipped: boolean;
  hideRta?: boolean;
  hideMax?: boolean;
};
export const noFilter: Filter = {
  group: "",
  slots: [],
  origin: "all",
  main: 0,
  sub: 0,
  min: "",
  max: "",
  extra: [],
  includeInnate: false,
  hideEquipped: false,
};

export function subValue(g: Row, code: number, base = false) {
  const s = g.subs.find((s) => s.code === code);
  return s ? s.base + (base ? 0 : s.grind) : null;
}
function match(g: Row, f: Filter) {
  if (
    g.kind !== "符文" ||
    (f.group && g.group !== f.group) ||
    (f.slots.length && !f.slots.includes(g.slot)) ||
    (f.origin !== "all" && !!g.ancient !== (f.origin === "ancient")) ||
    (f.main && g.main !== f.main) ||
    (f.hideEquipped && g.protected.includes("已装备")) ||
    (f.hideRta && g.protected.includes("RTA 装备")) ||
    (f.hideMax && g.level === 15)
  )
    return false;
  const satisfies = ({ sub, min, max }: StatRange) => {
    if (!sub) return true;
    const n =
      subValue(g, sub) ??
      (f.includeInnate && g.innate?.[0] === sub ? g.innate[1] : null);
    return n !== null && (min === "" || n >= +min) && (max === "" || n <= +max);
  };
  return satisfies(f) && f.extra.every(satisfies);
}
// SWEX IDs can exceed JS's safe integer range. Compute keys once per item.
function idOrder(id: string) {
  return BigInt(id.split("-").at(-1) || 0);
}
function value(g: Row, order: Order, index: number) {
  switch (order.key) {
    case "acquired":
      return idOrder(g.id);
    case "level":
      return g.level;
    case "grade":
      return g.stars;
    case "stat":
    case "raw":
      return subValue(g, order.stat, order.key === "raw") ?? 0;
    default:
      return index;
  }
}
function rank(g: Row, field: Field, primary: bigint | number, index: number) {
  switch (field) {
    case "primary":
      return primary;
    case "set":
      return setRank.get(g.group) ?? groups.length;
    case "level":
      return g.level;
    case "slot":
      return g.slot;
    case "quality":
      return g.quality ?? 0;
    case "current":
      return Math.min(5, Math.max(g.quality ?? 0, 1 + Math.floor(g.level / 3)));
    case "stars":
      return g.stars;
    case "ancient":
      return Number(!!g.ancient);
    case "main":
      return g.main;
    case "equipped":
      return Number(g.protected.includes("已装备"));
    case "innate":
      return Number(!!g.innate);
    case "speed":
      return subValue(g, 8) ?? 0;
    case "rawSpeed":
      return subValue(g, 8, true) ?? 0;
    case "id":
      return idOrder(g.id);
    case "source":
      return index;
  }
}
function arrange<T>(
  items: T[],
  gear: (e: T) => Row,
  order: Order,
  result = false,
) {
  const split = !result && planFor(order).layout !== "mixed";
  const steps = directOrder(order) ? [primary] : sortSteps(order);
  return items
    .map((entry, index) => {
      const g = gear(entry);
      const key = value(g, order, index);
      const values = steps.map((s) => {
        const v = rank(g, s.field, key, index);
        return (s.field === "primary" ? order.desc : s.desc) &&
          !directOrder(order)
          ? -v
          : v;
      });
      return { entry, key, slot: split ? g.slot : 0, values };
    })
    .sort((a, b) => {
      if (a.slot !== b.slot) return a.slot - b.slot;
      for (let i = 0; i < steps.length; i++) {
        if (a.values[i] !== b.values[i])
          return a.values[i] > b.values[i] ? 1 : -1;
      }
      return 0;
    });
}
export const warehouseColumns = 8;
export const pageSize = warehouseColumns * 5;
export type Cell = { g: Row; position: number; tie: boolean };
export function warehouse(items: Row[], filter: Filter, order: Order): Cell[] {
  const all = arrange(
    items.filter((g) => match(g, filter)),
    (g) => g,
    order,
  );
  const wrap = planFor(order).layout === "rows";
  let position = 0;
  return all.map(({ entry: g, key, slot }, i) => {
    if (wrap && i && all[i - 1].slot !== slot)
      position = Math.ceil(position / warehouseColumns) * warehouseColumns;
    const tied = (j: number) => all[j]?.slot === slot && all[j]?.key === key;
    return { g, position: ++position, tie: tied(i - 1) || tied(i + 1) };
  });
}
export function pageCells(cells: Cell[], page: number) {
  const first = page * pageSize + 1;
  const count = Math.max(
    0,
    Math.min(pageSize, (cells.at(-1)?.position ?? 0) - first + 1),
  );
  const result = Array<Cell | null>(count).fill(null);
  for (const cell of cells) {
    if (cell.position >= first + count) break;
    if (cell.position >= first) result[cell.position - first] = cell;
  }
  return result;
}
export const cellPage = (position: number) =>
  Math.floor((position - 1) / pageSize);
export function trackable(g: Row, goal: number, marks: Set<string>) {
  return (
    goals.includes(goal) &&
    g.kind === "符文" &&
    g.stars === 6 &&
    !marks.has(g.id) &&
    g.protected.every((p) => p === "已锁定或标记") &&
    !g.warnings.length &&
    g.level < goal &&
    ["强化", "出售"].includes(g.action)
  );
}
export function candidate(g: Row, goal: number, marks: Set<string>) {
  return trackable(g, goal, marks) && g.action === "强化" && g.target === goal;
}
export function verdict(e: ResultEntry) {
  if (e.sold) return "已售出";
  if (e.issue) return "复核";
  if (e.pending) return "等待";
  return e.after?.action ?? "等待";
}
// An explicit list in the SWEX request is independent of the response order
// and the planned grid. Missing or partial lists never count as evidence.
export function submission(batch: Batch) {
  const ids = batch.submitted;
  if (!ids?.length || ids.length !== batch.entries.length) return null;
  const byId = new Map(batch.entries.map((e) => [e.id, e]));
  if (new Set(ids).size !== ids.length || !ids.every((id) => byId.has(id)))
    return null;
  return ids.map((id) => byId.get(id)!);
}
export function orderResults(batch: Batch, order: Order) {
  const pick = (e: ResultEntry) => (e.after ?? e.before)!;
  const entries =
    order.key === "submitted"
      ? (submission(batch) ?? batch.entries)
      : batch.entries;
  const all = arrange(entries, pick, order, true);
  let start = 0,
    end = -1;
  return all.map(({ entry, key }, i) => {
    if (i > end) {
      start = end = i;
      while (end + 1 < all.length && all[end + 1].key === key) end++;
    }
    return { entry, position: i + 1, start: start + 1, end: end + 1 };
  });
}
export function received(e: ResultEntry, goal: number | null) {
  return !!e.after && (!goal || e.after.level >= goal);
}
export function ready(batch: Batch) {
  return (
    !batch.open &&
    !batch.unexpected &&
    batch.entries.length > 0 &&
    batch.entries.length <= 30 &&
    batch.entries.every(
      (e) =>
        !e.screen &&
        !e.issue &&
        received(e, batch.goal) &&
        (!batch.goal || e.after?.level === batch.goal),
    )
  );
}
export function batchStage(b: Batch) {
  if (b.goal) return b.goal;
  const level =
    b.entries.find((e) => !e.sold && e.after)?.after?.level ??
    b.entries.find((e) => e.after)?.after?.level;
  return level && b.entries.every((e) => e.sold || e.after?.level === level)
    ? level
    : null;
}
export function nextStage(b: Batch) {
  const level = batchStage(b);
  if (
    b.open ||
    b.unexpected ||
    !level ||
    !Number.isInteger(level) ||
    level < 1 ||
    level >= 15 ||
    !b.entries.length ||
    b.entries.length > 30 ||
    b.entries.some((e) => !e.sold && e.after?.level !== level)
  )
    return null;
  return goals.find((n) => n > level) ?? null;
}

/** The previous result grid can have gaps from sold/skipped runes. Continue
 * in grid order and retain those cell numbers, independent of warehouse sort. */
export function carryOptions(
  b: Batch,
  cells: ReturnType<typeof orderResults>,
  overrides: Map<string, boolean>,
) {
  const goal = nextStage(b);
  const options = cells.flatMap(({ entry: e, position }) => {
    const g = e.after;
    if (!goal || !g || e.sold || e.issue || !trackable(g, goal, new Set()))
      return [];
    return [
      {
        id: e.id,
        position,
        picked:
          overrides.get(e.id) ?? (g.action === "强化" && g.target === goal),
      },
    ];
  });
  const picks = options
    .filter((o) => o.picked)
    .map(({ id, position }) => ({ id, position }));
  return { goal, options, picks };
}
export function changes(e: ResultEntry, c: Config) {
  if (!e.before || !e.after) return "";
  const before = e.before;
  const diffs = e.after.subs.flatMap((s) => {
    const old = before.subs.find((a) => a.code === s.code);
    const name = c.metrics[s.code]?.name ?? "#" + s.code;
    if (!old) return ["新增" + name + " " + s.base];
    if (old.base === s.base) return [];
    return [name + " " + old.base + " → " + s.base];
  });
  if (
    !diffs.length &&
    e.after.level === 15 &&
    before.level >= 12 &&
    e.after.main === before.main &&
    before.value < e.after.value
  ) {
    return (
      "主属性 " +
      (c.metrics[before.main]?.name ?? "#" + before.main) +
      " " +
      before.value +
      " → " +
      e.after.value +
      "，副属性不变"
    );
  }
  return diffs.join(" / ") || "副属性未变";
}
export function location(n: number, cols: number) {
  return Math.ceil(n / cols) + " 行 " + (((n - 1) % cols) + 1) + " 列";
}

export function summary(batch: Batch) {
  const total = batch.entries.length;
  const count = batch.entries.filter((e) => received(e, batch.goal)).length;
  const sell = batch.entries.filter((e) => verdict(e) === "出售").length;
  return { count, total, sell };
}

export function displayKey(g: Row, order: Order, c: Config) {
  if (order.key === "stat" || order.key === "raw") {
    const v = subValue(g, order.stat, order.key === "raw");
    return (c.metrics[order.stat]?.name ?? "副属性") + " " + (v ?? "—");
  }
  if (order.key === "grade") return g.stars + "★";
  return (c.metrics[g.main]?.name ?? "未知") + " +" + g.value;
}

// Compare the pre-upgrade rows, never the new values or the user's planned
// order. A request can also reflect tap order, so this is a hint, not proof.
export function matchingSchemes(
  batch: Batch | undefined,
  items: Row[],
  o: Order,
) {
  if (!batch || !ready(batch) || batch.previous || batch.entries.length < 3)
    return null;
  const entries = submission(batch);
  if (
    !entries ||
    entries.some(
      (e) => !e.before || e.issue || e.before.level >= e.after!.level,
    )
  )
    return null;
  const before = new Map(entries.map((e) => [e.id, e.before!]));
  const rows = items
    .filter((g) => before.has(g.id))
    .map((g) => before.get(g.id)!);
  // Keep comparing pre-upgrade keys after sale. Missing source indices
  // disqualify only the import-order variants.
  const missing = rows.length !== entries.length;
  return Object.keys(schemes).filter((scheme) => {
    if (missing && schemes[scheme].steps.some((s) => s.field === "source"))
      return false;
    const values = missing ? [...before.values()] : rows;
    return warehouse(values, noFilter, { ...o, scheme }).every(
      (cell, i) => cell.g.id === entries[i].id,
    );
  });
}

export function distinctSchemes(o: Order, result: boolean) {
  const labels = new Set<string>();
  return Object.keys(schemes).filter((scheme) => {
    const label = orderLabel({ ...o, scheme }, result);
    const first = !labels.has(label);
    labels.add(label);
    return first || scheme === o.scheme;
  });
}

// Only a newly completed, measured upgrade can bring the window forward.
// The startup snapshot, activity from another account and sales are silent.
export function arrived(old: Batch | undefined, latest: Batch | undefined) {
  if (
    !latest ||
    !ready(latest) ||
    !latest.entries.some(
      (e) => !e.sold && e.before && e.after && e.before.level < e.after.level,
    )
  )
    return false;
  if (!old) return true;
  if (latest.number === old.number)
    return old.open || old.entries.some((e) => e.screen);
  if (latest.number < old.number) return false;
  return true;
}

const statNames: Record<number, string> = {
  1: "体",
  2: "体",
  3: "攻",
  4: "攻",
  5: "防",
  6: "防",
  8: "速",
  9: "暴",
  10: "伤",
  11: "抗",
  12: "命",
};
// Odd slots have a fixed main property. Use actual substats to tell
// lookalikes apart, even when the set, slot, level and quality match.
export function statHint(g: Row, o: Order) {
  const key = o.key === "stat" || o.key === "raw" ? o.stat : 8;
  const main = g.subs.find((s) => s.code === key);
  const rest = g.subs.filter((s) => s.code !== key);
  return (
    (main ? [main, ...rest] : rest)
      .slice(0, 2)
      .map(
        (s) =>
          (statNames[s.code] ?? "?") +
          (s.base + s.grind) +
          ([2, 4, 6].includes(s.code) ? "%" : ""),
      )
      .join(" ") || "无副属性"
  );
}

// Several tie-breakers can produce exactly the same visible grid. Cycle the
// distinct layouts once. The dropdown always allows selecting a specific rule.
export function cycleScheme(
  o: Order,
  result: boolean,
  direction: 1 | -1,
  preview: (v: Order) => string,
) {
  const layouts = new Map<string, string>();
  const current = preview(o);
  for (const scheme of distinctSchemes(o, result)) {
    const signature = preview({ ...o, scheme });
    if (!layouts.has(signature)) layouts.set(signature, scheme);
  }
  const index = [...layouts.keys()].indexOf(current);
  if (layouts.size === 1 && index === 0) return null;
  const offset = index === -1 && direction === -1 ? 0 : index;
  const scheme = [...layouts.values()][
    (offset + direction + layouts.size) % layouts.size
  ];
  return { ...o, scheme };
}
export function pageSignature(cells: Cell[], page: number) {
  const p = Math.min(page, cellPage(cells.at(-1)?.position ?? 1));
  return pageCells(cells, p)
    .map((x) => x?.position + "=" + x?.g.id)
    .join("|");
}
