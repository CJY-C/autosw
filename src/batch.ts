import type { Batch, Config, ResultEntry, Row } from "./types";

export const goals = [3, 6, 9, 12, 15];

export type Order = {
  key: "acquired" | "grade" | "level" | "stat" | "raw" | "sequence" | "manual";
  desc: boolean;
  stat: number;
};
export const initialOrder: Order = { key: "acquired", desc: true, stat: 8 };
export type StatRange = { sub: number; min: string; max: string };
export type Filter = StatRange & {
  group: string;
  slot: number;
  main: number;
  extra: StatRange[];
  includeInnate: boolean;
  hideEquipped: boolean;
};
export const noFilter: Filter = {
  group: "",
  slot: 0,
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
    (f.slot && g.slot !== f.slot) ||
    (f.main && g.main !== f.main) ||
    (f.hideEquipped && g.protected.includes("已装备"))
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
// IDs can have different lengths or exceed JS's safe integer range.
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
function arrange<T>(items: T[], gear: (e: T) => Row, order: Order) {
  return items
    .map((entry, index) => ({
      entry,
      key: value(gear(entry), order, index),
      id: idOrder(gear(entry).id),
    }))
    .sort((a, b) => {
      const cmp =
        a.key === b.key
          ? a.id === b.id
            ? 0
            : a.id > b.id
              ? 1
              : -1
          : a.key > b.key
            ? 1
            : -1;
      return order.key !== "manual" && order.key !== "sequence" && order.desc
        ? -cmp
        : cmp;
    });
}
export function warehouse(
  items: Row[],
  filter: Filter,
  order: Order,
  swaps: [string, string][] = [],
) {
  const all = arrange(
    items.filter((g) => match(g, filter)),
    (g) => g,
    order,
  );
  for (const [one, two] of swaps) {
    const a = all.findIndex((x) => x.entry.id === one);
    const b = all.findIndex((x) => x.entry.id === two);
    if (a >= 0 && b >= 0) [all[a], all[b]] = [all[b], all[a]];
  }
  return all.map(({ entry: g, key }, i) => ({
    g,
    position: i + 1,
    tie: all[i - 1]?.key === key || all[i + 1]?.key === key,
  }));
}
export function trackable(g: Row, goal: number, marks: Set<string>) {
  return (
    goals.includes(goal) &&
    g.kind === "符文" &&
    g.stars === 6 &&
    !marks.has(g.id) &&
    !g.protected.length &&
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
export function orderResults(
  batch: Batch,
  order: Order,
  manual: string[] = [],
) {
  const pick = (e: ResultEntry) => (e.after ?? e.before)!;
  const all = arrange(batch.entries, pick, order);
  if (order.key === "manual") {
    const positions = new Map(manual.map((id, i) => [id, i]));
    all.sort(
      (a, b) =>
        (positions.get(a.entry.id) ?? Infinity) -
        (positions.get(b.entry.id) ?? Infinity),
    );
  }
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

export function swapOrder(list: string[], one: string, two: string) {
  return list.map((id) => (id === one ? two : id === two ? one : id));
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

// A scan is useful for sorting only if it is a one-to-one match to the
// post-upgrade SWEX rows. Old, partial or duplicate sightings are not evidence.
export function scanOrder(batch: Batch, seen: Row[]) {
  if (!ready(batch) || seen.length !== batch.entries.length) return null;
  const rows = new Map(batch.entries.map((e) => [e.id, e.after!]));
  const ids = seen.map((s) => s.id);
  if (new Set(ids).size !== seen.length) return null;
  const values = (g: Row) =>
    g.subs
      .map((s) => [s.code, s.base + s.grind].join(","))
      .sort()
      .join("|");
  for (const g of seen) {
    const actual = rows.get(g.id);
    if (
      !actual ||
      actual.group !== g.group ||
      actual.slot !== g.slot ||
      actual.level !== g.level ||
      actual.main !== g.main ||
      actual.value !== g.value ||
      values(actual) !== values(g) ||
      String(actual.innate) !== String(g.innate)
    )
      return null;
  }
  return ids;
}
