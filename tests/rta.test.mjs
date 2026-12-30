import { test } from "node:test";
import assert from "node:assert/strict";
import { findUnits, source, delta } from "../src/rta/model.ts";
const units = [1, 2, 3].map((i) => ({
  name: "风熊猫武士",
  id: String(i),
  master: 21213,
  attribute: 3,
  style: 2,
  stars: i === 3 ? 5 : 6,
  favorite: i === 1,
  arena: { runes: [i === 2 ? "符文-20" : null], artifacts: [] },
}));
test("常用包括收藏和 RTA 装备，实例可单独搜索", () => {
  const aliases = { 1: "主力", 2: "二队" };
  assert.deepEqual(findUnits(units, aliases, "", "常用"), units.slice(0, 2));
  assert.deepEqual(
    findUnits(units, aliases, "二队", "全部"),
    units.slice(1, 2),
  );
  assert.equal(findUnits(units, aliases, "21213", "已装备").length, 1);
  assert.equal(findUnits(units, aliases, "防御", "六星").length, 2);
});
test("普通和竞技场来源分开，面板增减含方向", () => {
  const owners = new Map([["2", "二队"]]);
  assert.equal(source({ owner: "2" }, owners, "1"), "普通 · 二队");
  assert.equal(
    source({ arena_owner: "2", owner: "1" }, owners, "1"),
    "借自 二队",
  );
  assert.equal(source({ arena_owner: "1" }, owners, "1"), "原位");
  assert.deepEqual([-3, 0, 4].map(delta), ["-3", "—", "+4"]);
});
import { capacity, projected, pin, suggested } from "../src/rta/model.ts";
test("套装容量和固定号位按具体符文保存", () => {
  assert.equal(capacity(["迅速", "意志"]), 0);
  assert.equal(capacity(["意志", "意志"]), 2);
  const u = suggested({ ...units[0], arena: { panel: { sets: ["迅速"] } } });
  assert.equal(u.role, "lead");
  const locked = pin(u, 1, "符文-7");
  assert.equal(locked.locks[1], "符文-7");
  assert.equal(u.locks[1], null);
  assert.equal(pin(locked, 1, "符文-7").locks[1], null);
});
test("预升满仅计算 +12 至 +14 主属性，不改原件", () => {
  const g = { level: 12, main: 8, value: 31 };
  assert.equal(projected(g, true).value, 42);
  assert.equal(projected(g, false), g);
  assert.equal(g.level, 12);
  assert.equal(projected({ ...g, level: 9 }, true).level, 9);
});
import { moveMember, shortfall, initialSquad } from "../src/rta/model.ts";
test("队伍只取有基础数据的常用实例，移动后 ID 稳定", () => {
  const ids = initialSquad(units.map((u) => ({ ...u, base: [10000] })));
  assert.deepEqual(ids, ["1", "2"]);
  assert.deepEqual(moveMember(ids, 1, -1), ["2", "1"]);
  assert.equal(moveMember(ids, 0, -1), ids);
});
test("需求超过普通上限会区分远古和需要多件", () => {
  const gap = {
    kind: "stat",
    stat: 3,
    short: 10,
    current: 26,
    need: 36,
    limit: 35,
    ancient_limit: 37,
  };
  assert.match(shortfall(gap), /仅远古/);
  assert.match(shortfall({ ...gap, need: 38 }), /多件/);
});

import { powerCost } from "../src/rta/model.ts";
import { csv, ownedGrinds } from "../src/types.ts";
test("蓝水按当前强化度算到下一档，不重复收取前一档", () => {
  const cost = [
    0, 1000, 2500, 4500, 8000, 13000, 20000, 32000, 50000, 80000, 130000,
    200000, 300000, 480000, 710000, 1000000,
  ];
  assert.deepEqual(
    [0, 3, 6, 9, 12].map((v) => powerCost(cost, [v], v + 3)),
    [4500, 15500, 60000, 220000, 700000],
  );
  assert.equal(powerCost(cost, [1, 3, 4], 6), 46500);
  assert.equal(powerCost(cost, [3, 6], 6), null);
  assert.equal(powerCost([], [12], 15), null);
  assert.equal(powerCost(cost, [14], 15), 290000);
});
test("CSV 同时保留用途、原评分与单枚实有精炼石", () => {
  const g = {
    kind: "符文",
    id: "符文-10",
    group: "暴走",
    quality: 5,
    main: 3,
    slot: 1,
    level: 12,
    value: 118,
    score: 6,
    action: "强化",
    target: 15,
    reasons: ["原建议出售"],
    subs: [{ code: 8, base: 21, grind: 3 }],
    grind: {
      required: true,
      caps: [6],
      max_score: 6.9,
      stock: {
        scores: [6.3, 6.9],
        verdict: "现有石需出高值",
        lines: [{ stack: "333", amount: 2, after: [25, 27] }],
      },
    },
    rta: { reason: "RTA · 风熊猫武士 · 1 号位" },
  };
  const c = { metrics: { 8: { name: "速度" } } };
  assert.equal(ownedGrinds(g, c), "速度 → 25～27 (#333 ×2)");
  const [head, row] = csv([g], c)
    .split("\r\n")
    .map((x) => x.slice(1, -1).split('","'));
  assert.equal(head.length, row.length);
  for (const [header, value] of Object.entries({
    库存达标判断: "现有石需出高值",
    现有石评分范围: "6.30～6.90",
    "RTA 用途": g.rta.reason,
    建议目标: "+15",
    理由: "原建议出售",
  })) {
    assert.equal(row[head.indexOf(header)], value);
  }
});
