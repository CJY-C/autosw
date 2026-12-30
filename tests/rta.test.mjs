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
