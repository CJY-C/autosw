import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  displayDamage,
  forecast,
  scenario,
  multiplier,
  allowedArt,
  rankArtifacts,
  fightSpeed,
  wornArts,
  swapArts,
  speedLead,
  liveLevel,
  preferredSkill,
  unavailable,
} from "../src/rta/damage.ts";
const catalog = JSON.parse(
  readFileSync(new URL("../data/catalog.json", import.meta.url)),
);
const unit = catalog.units[16613];
const skills = unit.skills.map((ref) => catalog.skills[ref]);
const [first, torrent, passive] = skills;
const member = {
  id: "611",
  master: 16613,
  leo: true,
  level: 40,
  style: 4,
  attribute: 3,
  skills: [
    [7803, 5],
    [7808, 6],
    [7813, 1],
  ],
  base: [11850, 714, 637, 100, 15, 50, 40, 0],
  arena: { artifacts: [] },
};
const panel = { stats: [20000, 2000, 1000, 100, 50, 150, 40, 0], sets: [] };
const input = {
  member,
  skill: torrent,
  panel,
  arts: [undefined, undefined],
  timing: {},
  tower: 15,
  scenario,
};
const run = (condition = {}, patch = {}) =>
  forecast({ ...input, ...patch, scenario: { ...scenario, ...condition } });
const art = (id, slot, values = {}, other = {}) => ({
  kind: "神器",
  slot,
  id: "神器-" + id,
  level: 15,
  protected: [],
  warnings: [],
  group: slot === 1 ? "风" : "辅助型",
  main: 100,
  value: 1500,
  subs: Object.entries(values).map(([code, base]) => ({ code: +code, base })),
  ...other,
});
const close = (a, b) => assert.ok(Math.abs(a - b) < 1e-6, a + " ≠ " + b);

test("按导出 ID 取等级，缺失、越界或重复时只按一级估计，手动覆盖可撤回", () => {
  assert.equal(preferredSkill({ unit, skills }, 0).id, 7808);
  assert.equal(preferredSkill({ unit, skills }, 7803), first);
  assert.equal(liveLevel(member, torrent), 6);
  assert.equal(run().bonus, 30);
  assert.equal(run({ level: 4 }).bonus, 20);
  assert.equal(run({ level: 7 }), null);
  for (const entries of [
    [],
    [[1, 5]],
    [[7808, 7]],
    [
      [7808, 1],
      [7808, 3],
    ],
  ]) {
    const patch = { member: { ...member, skills: entries } };
    assert.equal(run({}, patch).estimated, true);
    assert.equal(run({}, patch).level, 1);
    assert.equal(run({}, patch).bonus, 0);
    assert.equal(run({ level: 3 }, patch).estimated, false);
  }
});

test("风龙骑二技按自身血量计算，30% 仍吃防御，29% 无视防御且保留防御零时的系数", () => {
  const low = run({ hp: 29 });
  const edge = run({ hp: 30 });
  assert.equal(low.ignore, true);
  assert.equal(edge.ignore, false);
  assert.equal(edge.defense, 1200);
  close(low.hits[0].raw, 2000 * (7.5 - 2 * 0.29));
  close(low.body, (low.hits[0].raw * 2.05 * 1000) / 1142);
  close(edge.body, (13800 * 2.05 * 1000) / (1142 + 3.572 * 1200));
  const broken = run({ hp: 30, broken: true });
  assert.equal(broken.defense, 360);
  assert.ok(broken.total > edge.total && low.total > broken.total);
  assert.equal(run({ hp: 1, pierce: "off" }).ignore, false);
  assert.equal(run({ hp: 100, pierce: "on" }).ignore, true);
  close(
    run().total,
    (run({ crit: "always" }).total + run({ crit: "never" }).total) / 2,
  );
  assert.equal(run({ hp: 29 }, { skill: first }).ignore, false);
});

test("逐击累加两件神器四维追伤，追伤独立于暴击、防御和对属性增伤，受烙印和减伤影响", () => {
  const patch = {
    arts: [
      art(1, 1, { 218: 0.3, 219: 4, 300: 10 }),
      art(2, 2, { 218: 0.2, 220: 5, 221: 100 }),
    ],
  };
  const x = run({ hits: 3 }, patch);
  assert.deepEqual(x.sources, [100, 80, 50, 115]);
  close(x.extra, 345 * 3);
  assert.ok(x.hits.every((h) => h.extra === 345));
  const y = run(
    { hits: 3, crit: "always", enemyElement: 2, enemyDef: 0, broken: true },
    patch,
  );
  assert.equal(y.extra, x.extra);
  close(run({ hits: 3, enemyElement: 2 }, patch).body, x.body * 1.1);
  close(run({ hits: 3, enemyElement: 1 }, patch).body, x.body);
  const z = run({ hits: 3, brand: true, reduction: 15 }, patch);
  close(z.extra, x.extra * 1.1);
  close(z.body, x.body * 1.1);
  close(
    z.total,
    z.hits.reduce((v, h) => v + h.total, 0),
  );
  assert.ok(z.hits[2].ratio < z.hits[1].ratio);
});

test("单体、技能、首击、高低血、夹攻和反击词条按每击条件生效", () => {
  const patch = {
    arts: [
      art(1, 1, { 222: 10, 223: 30, 224: 12, 225: 8 }),
      art(2, 2, { 401: 15, 411: 20, 410: 10 }),
    ],
  };
  const a = run({ hits: 2, enemyLeft: 50 }, patch);
  assert.equal(a.hits[0].cd, 150 + 12 + 15 + 20 + 20);
  close(a.hits[1].cd, 150 + 12 + 15 + 30 - 20 * a.hits[1].ratio);
  assert.equal(
    run({ startFirst: false }, patch).hits[0].cd,
    150 + 12 + 15 + 10,
  );
  assert.equal(
    run({}, { ...patch, skill: { ...torrent, aoe: true } }).hits[0].cd,
    150 + 15 + 20 + 10,
  );
  assert.equal(
    run({}, { ...patch, skill: { ...first, slot: 3 } }).hits[0].cd,
    150 + 12 + 10 + 20 + 10,
  );
  assert.equal(run({ action: "coop" }, patch).hits[0].cd, 150 + 15 + 20 + 10);
  close(run({ action: "trigger" }, patch).body, run({}, patch).body * 1.08);
  close(
    run({ action: "counter", crit: "never" }, patch).body,
    run({ crit: "never" }, patch).body * 1.08,
  );
  assert.equal(run({ critUp: true, cdReduction: 500 }, patch).crit, 0.8);
  assert.equal(run({ cdReduction: 500 }, patch).hits[0].cd, 0);
});

test("损血按基础属性加成，强化效果修正攻击、防御和最终速度，风龙骑限速后再算追伤", () => {
  const patch = {
    arts: [
      art(1, 1, { 200: 20, 201: 10, 202: 10, 226: 10 }),
      art(2, 2, { 206: 20, 221: 100 }),
    ],
  };
  const x = run(
    { hp: 50, attackUp: true, defenseUp: true, speedUp: true },
    patch,
  );
  close(x.stats[1], (2000 + 714 * 0.1) * 1.55);
  close(x.stats[2], (1000 + 637 * 0.05) * 1.77);
  close(x.stats[3], 120 * 1.36);
  close(x.extra, x.stats[3]);
  const ally = { ...member, leo: false };
  assert.equal(
    run({ speedUp: true, cap: 115 }, { ...patch, member: ally }).extra,
    115,
  );
  assert.equal(run({ cap: 105 }, { ...patch, combat: 127 }).stats[3], 127);
  assert.equal(
    run({ cap: 105 }, { ...patch, combat: 127, member: ally }).stats[3],
    105,
  );
});

test("迅速、速度塔和队长技合并取整，属性队长只加同属性，活动试算取后端战速一次", () => {
  const swift = {
    ...panel,
    stats: [20000, 2000, 1000, 198, 50, 150, 40, 0],
    sets: ["迅速"],
  };
  assert.equal(
    fightSpeed(101, swift, 24, 14.5),
    198 - 26 + Math.ceil(101 * 0.635),
  );
  const lead = (area, element, attribute = "Attack Speed") =>
    speedLead({ unit: { leader: { area, element, attribute, amount: 24 } } });
  assert.equal(lead("Dungeon"), null);
  assert.equal(lead("Element", "unknown"), null);
  assert.equal(lead("General", null, "Defense"), null);
  assert.deepEqual(lead("Arena"), { leader: 24, leader_element: 0 });
  assert.equal(run({}, { timing: lead("Element", "Wind") }).stats[3], 139);
  assert.equal(run({}, { timing: lead("Element", "Fire") }).stats[3], 115);
  assert.equal(
    run({}, { timing: lead("Element", "Wind"), combat: 135 }).stats[3],
    135,
  );
});

test("固定伤害不吃暴击与防御，技能伤害加成和神器追伤分开计算", () => {
  const skill = { ...first, terms: [["ATTACK_TOT_HP", "*", 0.1, "FIXED"]] };
  const patch = { skill, arts: [art(1, 1, { 218: 0.5, 301: 20 }), undefined] };
  const x = run({ enemyElement: 1, crit: "always", enemyDef: 5000 }, patch);
  assert.equal(x.fixed, true);
  assert.equal(x.crit, 0);
  assert.equal(x.body, 2400);
  assert.equal(x.extra, 100);
  const noCrit = { ...first, effects: ["Cannot Critical Hit"] };
  assert.equal(run({ crit: "always" }, { skill: noCrit }).crit, 0);
  assert.equal(
    run({}, { skill: { ...first, effects: ["Guaranteed Critical Hit"] } }),
    null,
  );
});

test("未知符号、非攻击、随机段数、混合固定伤害及待确认的无视防御均不编造结果", () => {
  assert.equal(
    multiplier(
      [["ATK", "*", 2], ["*"], ["ATTACK_SPEED", "+", 100], ["/"], [40]],
      { ATK: 1000, ATTACK_SPEED: 200 },
    ),
    15000,
  );
  assert.equal(
    multiplier([["TARGET_TOT_HP", "*", 0.7, "FIXED", "CEIL"]], {
      TARGET_TOT_HP: 101,
    }),
    71,
  );
  for (const terms of [
    [],
    [[]],
    [["ATK"], ["*"]],
    [["ATK", "/", 0]],
    [["constructor"]],
    [["ATK", "**", 2]],
    [["alert(1)"]],
  ]) {
    assert.equal(multiplier(terms, { ATK: 100 }), null);
  }
  for (const skill of [
    passive,
    { ...first, hits: 0 },
    { ...first, terms: undefined },
    { ...first, terms: [["ATK"], ["+"], ["DEF", "FIXED"]] },
    { ...first, random: true },
    { ...first, effects: ["Ignore DEF"] },
  ]) {
    assert.ok(unavailable(skill, scenario));
    assert.equal(run({}, { skill }), null);
  }
  assert.equal(run({ hits: 3 }, { skill: { ...first, hits: 0 } }), null);
  assert.equal(
    run({ hits: 3 }, { skill: { ...first, random: true } }).hits.length,
    3,
  );
  assert.equal(run({ hits: 31 }), null);
  assert.equal(run({ enemyHP: 0 }), null);
});

test("神器按两侧归属与标记过滤，更换主属性只扣旧加新，完整枚举且不恶化已填面板", () => {
  const a = art(1, 1),
    b = art(2, 2, { 401: 10 });
  const d = art(3, 1, { 221: 300 }, { main: 101, value: 100 }),
    e = art(4, 2, { 221: 100 });
  const pool = [a, b, d, e];
  const byId = new Map(pool.map((g) => [g.id, g]));
  const pair = wornArts(
    { ...member, arena: { artifacts: [b.id, a.id] } },
    byId,
  );
  assert.deepEqual(pair, [a, b]);
  const next = swapArts(panel, pair, [d, b]);
  assert.deepEqual(next.stats.slice(0, 3), [18500, 2100, 1000]);
  assert.equal(panel.stats[0], 20000);
  const other = { ...e, arena_owner: "612" };
  assert.equal(allowedArt(member, other, false, new Set()), false);
  assert.equal(allowedArt(member, other, true, new Set()), true);
  for (const g of [
    { ...d, group: "火" },
    { ...e, group: "攻击型" },
    { ...b, level: 9 },
    { ...d, value: 1500 },
    { ...b, protected: ["RTA 装备"] },
    { ...d, warnings: ["归属冲突"] },
  ]) {
    assert.equal(allowedArt(member, g, true, new Set()), false);
  }
  assert.equal(allowedArt(member, e, true, new Set([e.id])), false);
  const rank = (floor, ideal) =>
    rankArtifacts({ ...input, arts: pair }, pool, floor, ideal).next().value;
  assert.equal(rank().checked, 4);
  assert.equal(rank().best[0].arts[0], d);
  const goal = [20000, 0, 0, 0, 0, 0, 0, 0];
  assert.equal(rank(goal).checked, 2);
  assert.equal(rank(undefined, goal).checked, 2);
  assert.equal(rank(goal).best[0].arts[0], a);
});

test("离线图鉴的形态引用完整，所有可解析技能均输出有限数值", () => {
  for (const u of Object.values(catalog.units)) {
    assert.ok(u.skills.length);
    assert.ok(u.skills.every((k) => catalog.skills[k]?.ref === k));
  }
  let direct = 0;
  for (const skill of Object.values(catalog.skills)) {
    const v = run({}, { skill });
    if (!v) continue;
    assert.ok(!skill.passive && skill.hits > 0 && v.hits.length === skill.hits);
    assert.ok(Number.isFinite(v.total) && v.total >= 0, String(skill.ref));
    direct++;
  }
  assert.ok(direct > 3300);
});

test("大仓神器分段比较可中断，最终结果覆盖每一对且只保留前五", () => {
  const pool = Array.from({ length: 80 }, (_, i) =>
    art(i + 1, (i % 2) + 1, { 221: i + 1 }),
  );
  const start = () =>
    rankArtifacts({ ...input, arts: [pool[0], pool[1]] }, pool);
  const partial = start();
  assert.equal(partial.next().done, false);
  assert.equal(partial.return().done, true);
  const all = start();
  let progress = 0,
    row = all.next();
  while (!row.done) {
    assert.ok(row.value > progress && row.value < 1);
    progress = row.value;
    row = all.next();
  }
  assert.equal(row.value.checked, 1600);
  assert.equal(row.value.best.length, 5);
  assert.deepEqual(
    row.value.best[0].arts.map((g) => g.id),
    ["神器-79", "神器-80"],
  );
});

test("展示数值按合计分配取整差额，逐击、本体与四维追伤可以相互复核", () => {
  const arts = [
    art(1, 1, { 218: 0.5, 219: 7, 220: 7, 221: 70 }),
    art(2, 2, { 218: 0.5, 219: 7, 401: 10, 411: 10 }),
  ];
  const p = { ...panel, stats: [13350, 814, 637, 100, 15, 50, 40, 0] };
  for (const hits of [1, 2, 3, 5, 7, 20]) {
    const x = run({ hits }, { arts, panel: p }),
      d = displayDamage(x);
    assert.equal(d.total, Math.round(x.total));
    assert.equal(d.total, d.body + d.extra);
    assert.equal(
      d.extra,
      d.sources.reduce((v, n) => v + n, 0),
    );
    for (const key of ["total", "body", "extra"])
      assert.equal(
        d[key],
        d.hits.reduce((v, h) => v + h[key], 0),
      );
    for (const h of d.hits) assert.equal(h.total, h.body + h.extra);
  }
});
