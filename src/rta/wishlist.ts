import type { Route, Wish, Target } from "./model";

export type Match = {
  route: Route;
  wish: Wish;
  target: Target;
  priority: number;
};
export type Pick = {
  key: string;
  entries: Match[];
  users: number;
  common: number[];
};
export function rankStage(w: Wish) {
  if (w.fallback) return 0;
  if (w.missing === 1) return w.met ? 8 : 7;
  if (w.relief > 0.0001) return w.met ? 6 : 5;
  if (w.ideal_gain > 0.0001) return 4;
  if (w.missing > 1) return 3;
  return 2;
}
export function effect(w: Wish, t: Target) {
  if (w.missing === 1)
    return w.met && t.min.some(Boolean) ? "一枚成套并达线" : "一枚可成套";
  if (w.missing > 1) return "成套还需 " + w.missing + " 枚";
  if (w.relief > 0.0001) return w.met ? "可补齐最低线与间距" : "可缩小达标差距";
  if (w.ideal_gain > 0.0001) return "靠近理想面板";
  return "已配齐，可提升";
}
function compare(a: Match, b: Match) {
  const x = a.wish,
    y = b.wish;
  return (
    rankStage(y) - rankStage(x) ||
    Number(a.route.alternative != null) - Number(b.route.alternative != null) ||
    a.priority - b.priority ||
    x.missing - y.missing ||
    y.relief - x.relief ||
    y.ideal_gain - x.ideal_gain ||
    y.gain - x.gain ||
    x.available - y.available ||
    (x.slot % 2) - (y.slot % 2) ||
    y.value - x.value ||
    x.slot - y.slot ||
    x.main - y.main ||
    x.group.localeCompare(y.group, "zh-CN")
  );
}
export function rankPicks(
  routes: Route[],
  targets: Target[],
  alternatives: Target[],
  slot = 0,
  main = 0,
): Pick[] {
  const grouped = new Map<string, Match[]>();
  for (const route of routes) {
    const priority = targets.findIndex((t) => t.id === route.unit);
    const target =
      route.alternative == null
        ? targets[priority]
        : alternatives[route.alternative];
    if (!target || priority < 0) continue;
    for (const wish of route.choices) {
      if ((slot && wish.slot !== slot) || (main && wish.main !== main))
        continue;
      const key = [wish.group, wish.slot, wish.main].join("/");
      const entries = grouped.get(key) ?? [];
      entries.push({ route, wish, priority, target });
      grouped.set(key, entries);
    }
  }
  const result = Array.from(grouped, ([key, entries]) => {
    entries.sort(compare);
    const users = new Set(entries.map((e) => e.route.unit)).size;
    const common = entries[0].wish.subs
      .map(([n]) => n)
      .filter((n) => entries.every((e) => e.wish.subs.some(([k]) => n === k)));
    return { key, entries, users, common };
  });
  return result.sort((a, b) => {
    const x = a.entries[0],
      y = b.entries[0];
    return (
      rankStage(y.wish) - rankStage(x.wish) ||
      Number(x.route.alternative != null) -
        Number(y.route.alternative != null) ||
      b.users - a.users ||
      Number(b.entries.length > b.users) - Number(a.entries.length > a.users) ||
      compare(x, y)
    );
  });
}
