export type Account = { account: string; name: string; time: number };
export type Bounds = [number, number];
export type Rolls = {
  hits: number;
  remaining: number;
  reveals: number;
  maxed: Bounds;
  chain: Bounds;
  lines: {
    code: number;
    hits: Bounds;
    maxed: Bounds;
    chain: Bounds;
    cap: number;
    ceiling: number;
  }[];
  order: (number | null)[];
  gains: (number | null)[];
};
export const interval = ([a, b]: Bounds) => (a === b ? String(a) : a + "–" + b);
export const roleNames = {
  lead: "抢速",
  control: "控制",
  support: "耐久辅助",
  attack: "攻击输出",
  defense: "防御输出",
  bruiser: "体力输出",
} as const;
export type Role = keyof typeof roleNames;
export const roles = Object.keys(roleNames) as Role[];
export type Row = {
  rta?: import("./rta/model").Need;
  fits: { role: Role; points: number }[];
  split: {
    role: Role;
    stats: number[];
    pattern: string;
    strength: number;
    certain: boolean;
    passes: boolean;
  } | null;
  rolls: Rolls | null;
  assessment: string | null;
  grind: {
    caps: number[];
    max_score: number;
    current_pct: number;
    max_pct: number;
    required: boolean;
    stock?: {
      verdict: string | null;
      scores: [number, number];
      lines: ({
        stack: string;
        amount: number;
        after: [number, number];
      } | null)[];
    };
  } | null;
  ancient?: boolean;
  id: string;
  kind: string;
  owner?: string;
  arena_owner?: string;
  protected: string[];
  warnings: string[];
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
  effective_pct: number | null;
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
export type Cutoff = {
  group: string;
  slot: number;
  quality: number;
  main: number;
  stat: number;
  raw: boolean;
  minima: number[];
};
export type ResultEntry = {
  id: string;
  pending: boolean;
  position: number | null;
  before: Row | null;
  after: Row | null;
  sold: boolean;
  repurchased?: boolean;
  issue: string | null;
  screen: boolean;
};
export type Batch = {
  number: number;
  time: number;
  started_ms: number;
  source: string;
  goal: number | null;
  open: boolean;
  unexpected: boolean;
  entries: ResultEntry[];
  submitted?: string[];
  previous: number | null;
};
export type Config = {
  high_standard: {
    enabled: boolean;
    use_grind: boolean;
    use_split: boolean;
    split_pct: number;
    combo_accuracy: boolean;
    roles: Role[];
    grind_speed: number;
    grind_pct: number;
    speed: number[];
    chain: number;
    quality_pct: number;
    efficiency_pct: number;
    effective: number[];
  };
  cutoffs: Cutoff[];
  first_cutoff_only: boolean;
  tier: number;
  metrics: Record<
    number,
    { name: string; avg: number; max: number; weight: number }
  >;
  rules: Rule[];
};
export type Sale = {
  at: number;
  row: Row;
  advice: string;
  listed: number | null;
  price: number | null;
  restored: number | null;
  guard: boolean;
  count: number;
  conflict: string | null;
};
export type Report = {
  tracking?: import("./rta/model").Tracked | null;
  roster: import("./rta/model").Roster;
  review: {
    revision: number;
    live: number;
    file_ms: number;
    sessions: Batch[];
    sales: Sale[];
  };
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
export const originName = (g: Row) => (g.ancient ? "远古" : "普通");
export const title = (g: Row) =>
  g.kind === "符文"
    ? originName(g) + " · " + g.group + " · " + g.slot + "号位"
    : g.group + "神器";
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
export const assessmentText = (g: Row) =>
  g.assessment === "出售"
    ? "未达标"
    : g.assessment === "保留"
      ? "成品达标"
      : g.assessment === "强化"
        ? "值得强化"
        : g.assessment;
export const fullStats = (g: Row, c: Config) =>
  g.subs
    .map((s, i) => {
      const current = s.base + s.grind;
      const limit = g.grind?.caps[i];
      return (
        label(c, s.code) +
        " " +
        current +
        (limit ? " → " + (s.base + limit) : "")
      );
    })
    .join(" / ");
export function ownedGrinds(g: Row, c: Config) {
  const data = g.grind?.stock;
  if (!data) return "";
  const parts = data.lines.flatMap((stone, i) => {
    if (!stone) return [];
    const [lo, hi] = stone.after;
    return [
      label(c, g.subs[i].code) +
        " → " +
        lo +
        (lo === hi ? "" : "～" + hi) +
        " (#" +
        stone.stack +
        " ×" +
        stone.amount +
        ")",
    ];
  });
  return parts.join(" / ") || "无可提升的匹配精炼石";
}
export function csv(rows: Row[], c: Config, positions?: Map<string, number>) {
  const lines = [
    [
      "编号",
      "全仓预排格位",
      "装备",
      "品质",
      "等级",
      "主属性",
      "主属性值",
      "副属性",
      "评分",
      "副属性现值 → 满精炼",
      "满精炼评分",
      "精炼后效率现值（%）",
      "满精炼效率（%）",
      "需精炼才能达标",
      "现有精炼石（仅看本枚）",
      "现有石评分范围",
      "库存达标判断",
      "受保护符文评估",
      "潜力",
      "多属性效率（%）",
      "已强化副属性次数",
      "分跳组合",
      "组合强度（%）",
      "角色适配",
      "满跳次数",
      "最长连跳",
      "副属性强化明细（不含精炼）",
      "RTA 用途",
      "建议",
      "建议目标",
      "理由",
    ],
    ...rows.map((g) => [
      g.id,
      positions?.get(g.id) ?? "",
      title(g),
      ranks[g.quality],
      g.level,
      label(c, g.main),
      g.value,
      desc(g, c),
      fmt(g.score),
      g.grind ? fullStats(g, c) : "",
      g.grind ? fmt(g.grind.max_score) : "",
      g.grind ? fmt(g.grind.current_pct) : "",
      g.grind ? fmt(g.grind.max_pct) : "",
      g.grind?.required ? "是" : "",
      ownedGrinds(g, c),
      g.grind?.stock?.scores.map(fmt).join("～") ?? "",
      g.grind?.stock?.verdict ?? "",
      g.kind === "符文" ? (assessmentText(g) ?? "") : "",
      fmt(g.potential),
      fmt(g.effective_pct),
      g.rolls?.hits ?? "",
      g.split
        ? g.split.pattern +
          " " +
          g.split.stats.map((k) => label(c, k)).join("、")
        : "",
      g.split ? (g.split.certain ? "" : "最高 ") + fmt(g.split.strength) : "",
      g.fits?.map((f) => roleNames[f.role] + f.points).join("、") ?? "",
      g.rolls ? interval(g.rolls.maxed) : "",
      g.rolls ? interval(g.rolls.chain) : "",
      g.rolls?.lines
        .map(
          (s) =>
            label(c, s.code) +
            " 命中 " +
            interval(s.hits) +
            " 满跳 " +
            interval(s.maxed) +
            " 连跳 " +
            interval(s.chain) +
            " 可达 " +
            s.ceiling,
        )
        .join(" / ") ?? "",
      g.rta?.reason ?? "",
      g.action,
      g.action === "强化" ? "+" + g.target : "",
      g.reasons.join("，"),
    ]),
  ];
  return lines
    .map((line) =>
      line.map((v) => '"' + String(v).replaceAll('"', '""') + '"').join(","),
    )
    .join("\r\n");
}
