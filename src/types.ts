export type Account = { account: string; name: string; time: number };
export type Row = {
  id: string;
  kind: string;
  group: string;
  slot: number;
  stars: number;
  quality: number;
  level: number;
  main: number;
  value: number;
  innate: [number, number] | null;
  subs: { code: number; base: number; grind: number; converted: boolean }[];
  action: string;
  reasons: string[];
  score: number | null;
  parts: (number | null)[];
  potential: number | null;
  target: number | null;
  cut: number;
};
export type Rule = {
  action: string;
  group: string;
  slot: number;
  quality: number;
  main: number;
  sub: number;
  min: number;
  level: number | null;
};
export type Config = {
  tier: number;
  metrics: Record<
    number,
    { name: string; avg: number; max: number; weight: number }
  >;
  rules: Rule[];
};
export type Report = {
  items: Row[];
  config: Config;
  marks: string[];
  history: {
    time: number;
    added: string[];
    removed: string[];
    changed: string[];
  }[];
};
export type Status = [Account[], string | null, boolean, Config, number[][]];
export const ranks = ["不限品质", "普通", "魔法", "稀有", "英雄", "传说"];
export const tiers = ["宽松", "较宽松", "标准", "严格", "极严格"];
export const actions = ["保留", "强化", "出售", "保护", "复核", "忽略"];
export const stamp = (n: number) =>
  new Date(n * 1000).toLocaleString("zh-CN", { hour12: false });
export const fmt = (n: number | null) => (n == null ? "—" : n.toFixed(2));
export const label = (c: Config, k: number) =>
  (({ 100: "体力", 101: "攻击", 102: "防御" }) as Record<number, string>)[k] ??
  c.metrics[k]?.name ??
  "未知 #" + k;
export const title = (g: Row) =>
  g.kind === "符文" ? g.group + " · " + g.slot + "号位" : g.group + "神器";
export const desc = (g: Row, c: Config) =>
  g.subs
    .map(
      (s) =>
        label(c, s.code) +
        " " +
        Number(s.base.toFixed(2)) +
        (s.grind ? "+" + s.grind : "") +
        (s.converted ? " (转换)" : ""),
    )
    .join("  /  ");
export function csv(rows: Row[], c: Config) {
  const lines = [
    [
      "编号",
      "装备",
      "品质",
      "等级",
      "主属性",
      "主属性值",
      "副属性",
      "评分",
      "潜力",
      "建议",
      "理由",
    ],
    ...rows.map((g) => [
      g.id,
      title(g),
      ranks[g.quality],
      g.level,
      label(c, g.main),
      g.value,
      desc(g, c),
      fmt(g.score),
      fmt(g.potential),
      g.action,
      g.reasons.join("，"),
    ]),
  ];
  return lines
    .map((line) =>
      line.map((v) => '"' + String(v).replaceAll('"', '""') + '"').join(","),
    )
    .join("\r\n");
}
