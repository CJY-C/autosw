import test from "node:test";
import assert from "node:assert/strict";
import {
  defaultLibrary,
  matchingPreset,
  current,
  signature,
  editPreset,
  duplicate,
  removePreset,
  alternativesFor,
  fromPanel,
  setStat,
  speedFor,
  withSpeed,
  suggested,
  timingFor,
  towerValue,
  initialTiming,
  findUnits,
} from "../src/rta/model.ts";
import { effect, rankStage, rankPicks } from "../src/rta/wishlist.ts";

const unit = {
  id: "611",
  name: "风龙骑士",
  master: 16613,
  leo: true,
  attribute: 3,
  style: 4,
  arena: { panel: null, artifacts: [], runes: [] },
};
const ally = {
  ...unit,
  id: "612",
  leo: false,
  master: 16612,
  name: "火龙骑士",
};
const base = suggested(unit);
const other = suggested(ally);
const secondary = { ...base, sets: ["暴走", "封印"] };

test("风龙骑按实例建两套零速方案，旧版草稿可编辑，不会遗失旧锁定或自动带给同家族", () => {
  const defaults = defaultLibrary(unit);
  assert.deepEqual(
    defaults.items.map((p) => p.target.sets),
    [base.sets, secondary.sets],
  );
  assert.equal(speedFor(unit, base), "zero");
  assert.equal(speedFor(ally, other), "normal");
  assert.equal(findUnits([unit, ally], {}, "leo", "全部")[0], unit);
  const old = {
    ...base,
    sets: ["吸血"],
    speed: undefined,
    focus: 3,
    locks: ["符文-5", null, null, null, null, null],
  };
  const lib = defaultLibrary(unit, old);
  assert.equal(lib.active, "legacy");
  assert.equal(current(lib).target.focus, 0);
  assert.deepEqual(current(lib).target.locks, old.locks);
  assert.equal(old.focus, 3);
  assert.equal(lib.items.length, 3);
  const forced = withSpeed(unit, old, "normal");
  assert.equal(forced.focus, 3);
  assert.equal(speedFor(unit, forced), "normal");
  const from = defaultLibrary({
    ...unit,
    arena: { panel: { sets: ["暴走"] } },
  });
  assert.deepEqual(current(from).target.sets, ["暴走", "封印"]);
});

test("复制与编辑互相独立，只有配装条件不同才算备选，同名不同 ID 不混用", () => {
  const lib = defaultLibrary(unit);
  const next = duplicate(lib);
  assert.equal(next.items.length, 3);
  assert.equal(signature(unit, current(next).target), signature(unit, base));
  assert.equal(
    signature(unit, base),
    signature(unit, {
      ...base,
      sets: [...base.sets].reverse(),
      speed: "zero",
      title: "相同",
    }),
  );
  const alts = (l) => alternativesFor([unit, ally], [base, other], { 611: l });
  assert.equal(alts(next).length, 1);
  const edited = editPreset(
    next,
    setStat(current(next).target, "ideal", 0, 22000, 11850),
  );
  assert.equal(current(edited).target.ideal[0], 33850);
  assert.equal(current(lib).target.ideal, undefined);
  assert.equal(alts(edited).length, 2);
  assert.equal(
    alts({
      ...edited,
      items: edited.items.map((p) => ({ ...p, compare: false })),
    }).length,
    0,
  );
  assert.equal(editPreset(lib, other), lib);
  assert.equal(duplicate(lib, other), lib);
  assert.deepEqual(removePreset(edited), lib);
  let full = lib;
  for (let i = 0; i < 10; i++) full = duplicate(full);
  assert.equal(full.items.length, 6);
  assert.equal(new Set(full.items.map((x) => x.key)).size, 6);
  assert.equal(duplicate(full), full);
  const last = defaultLibrary(ally);
  assert.equal(removePreset(last), last);
});

test("复制面板时零速不录入速度，目标允许清空且限制暴率与命中，最低线独立", () => {
  const p = { stats: [30000, 1400, 1240, 178, 106, 145, 15, 120] };
  assert.deepEqual(
    fromPanel(unit, base, p),
    [30000, 1400, 1240, 0, 100, 145, 15, 100],
  );
  assert.equal(fromPanel(ally, other, p)[3], 178);
  const t = setStat(setStat(base, "ideal", 4, 60, 15), "min", 4, 40);
  assert.equal(t.ideal[4], 75);
  assert.equal(t.min[4], 40);
  assert.equal(setStat(t, "ideal", 4, 0, 15).ideal[4], 0);
  assert.notEqual(
    signature(unit, base),
    signature(unit, { ...base, artifacts: ["神器-22", null] }),
  );
});

test("出手顺序按 ID 去重，切单只继承队长、速度塔与半级，无档案不假定满塔", () => {
  const timing = {
    ...initialTiming,
    leader: 24,
    order: ["612", "old", "612", "611"],
    spacing: 2,
  };
  const single = timingFor(["611"], timing);
  assert.deepEqual(single.order, ["611"]);
  assert.equal(single.leader, 24);
  assert.equal(towerValue(single, {}), 0);
  assert.equal(towerValue(single, { speed_tower: { tenths: 145 } }), 14.5);
  assert.equal(
    towerValue({ tower_auto: false, tower: 9, tower_half: true }, {}),
    9.5,
  );
  assert.deepEqual(timingFor(["611", "612", "613"], timing).order, [
    "612",
    "611",
    "613",
  ]);
  assert.deepEqual(timing.order, ["612", "old", "612", "611"]);
});

const w = {
  group: "封印",
  slot: 4,
  main: 10,
  subs: [
    [2, 21],
    [4, 7],
    [6, 7],
    [9, 15],
  ],
  missing: 1,
  met: true,
  relief: 0,
  ideal_gain: 0,
  gain: 0,
  value: 51,
  available: 0,
  busy: 0,
  below: [],
  fallback: false,
};
const route = (unit, alternative, choices) => ({ unit, alternative, choices });
test("活动合并相同主属性，去重受益魔灵，只列共同副属性，支持按号位与主属性筛选", () => {
  const routes = [
    route("611", 0, [
      {
        ...w,
        subs: [
          [2, 14],
          [4, 7],
          [11, 7],
          [9, 15],
        ],
      },
    ]),
    route("611", null, [w, { ...w, slot: 2, main: 4 }]),
    route("612", null, [{ ...w, main: 9 }]),
  ];
  const rank = (slot, main) =>
    rankPicks(routes, [base, other], [secondary], slot, main);
  const first = rank()[0];
  assert.equal(first.key, "封印/4/10");
  assert.equal(first.users, 1);
  assert.equal(first.entries.length, 2);
  assert.equal(first.entries[0].target, base);
  assert.equal(first.entries[1].target, secondary);
  assert.deepEqual(first.common, [2, 4, 9]);
  assert.equal(rank(4, 10).length, 1);
  assert.equal(rank(2, 10).length, 0);
  routes.push(route("612", null, [{ ...w, slot: 2, main: 4 }]));
  assert.equal(rank()[0].users, 2);
  assert.equal(rank()[0].key, "封印/2/4");
});
test("自选按成套、最低线、理想值、多件缺口、普通提升排序，库存有替代时降级", () => {
  const options = [
    w,
    { ...w, met: false },
    { ...w, missing: 0, relief: 1 },
    { ...w, missing: 0, relief: 0.8, met: false },
    { ...w, missing: 0, ideal_gain: 4 },
    { ...w, missing: 2, met: false },
    { ...w, missing: 0, gain: 99 },
    { ...w, fallback: true },
  ];
  assert.deepEqual(options.map(rankStage), [8, 7, 6, 5, 4, 3, 2, 0]);
  assert.equal(effect(w, base), "一枚可成套");
  assert.equal(effect(w, setStat(base, "min", 0, 30000)), "一枚成套并达线");
  const picks = rankPicks(
    [
      route(
        "611",
        null,
        options.map((x, i) => ({ ...x, group: "套" + i })).reverse(),
      ),
    ],
    [base],
    [],
  );
  assert.deepEqual(
    picks.map((p) => rankStage(p.entries[0].wish)),
    [8, 7, 6, 5, 4, 3, 2, 0],
  );
});

test("从已采用目标回到理想面板，按实际条件找原方案，无匹配时保留当前草稿", () => {
  const lib = defaultLibrary(unit);
  const chosen = { ...lib, active: "暴走" };
  assert.equal(matchingPreset(unit, chosen, base).key, "绝望");
  const changed = setStat(secondary, "ideal", 0, 30000);
  assert.equal(matchingPreset(unit, chosen, changed), undefined);
  const copy = duplicate(chosen, changed);
  assert.equal(matchingPreset(unit, copy, changed), current(copy));
  assert.equal(current(chosen).target.ideal, undefined);
  const dup = duplicate(lib);
  assert.equal(matchingPreset(unit, dup, base).key, dup.active);
});
