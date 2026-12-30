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
