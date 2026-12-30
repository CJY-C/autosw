import { test } from "node:test";
import assert from "node:assert/strict";
import {
  batchStage,
  arrived,
  statHint,
  cycleScheme,
  pageSignature,
  candidate,
  carryOptions,
  nextStage,
  changes,
  initialOrder,
  location,
  noFilter,
  orderResults,
  ready,
  matchingSchemes,
  pageCells,
  planFor,
  schemes,
  validOrder,
  orderLabel,
  resultOrder,
  restoredResultOrder,
  submission,
  summary,
  trackable,
  verdict,
  warehouse,
} from "../src/batch.ts";

const row = (id, speed, grind = 0, props = {}) => ({
  name: "测试",
  kind: "符文",
  id: "符文-" + id,
  protected: [],
  warnings: [],
  stars: 6,
  slot: 6,
  main: 4,
  value: 47,
  group: "迅速",
  action: "强化",
  level: 9,
  target: 12,
  innate: null,
  subs: [{ code: 8, base: speed, grind }],
  ...props,
});
const item = (id, spd, grind = 0, mark = "强化") => ({
  id: "符文-" + id,
  before: row(id, spd - 6, grind),
  after: row(id, spd, grind, { level: 12, action: mark, target: 15 }),
  sold: false,
  issue: null,
});
const batch = () => ({
  number: 2,
  goal: 12,
  open: false,
  unexpected: false,
  entries: [
    item(9, 11, 0, "出售"),
    item(1, 10, 5),
    item(11, 11),
    item(4, 20),
    item(10, 13),
    item(8, 7, 0, "出售"),
  ],
});
const spd = { ...initialOrder, key: "stat", desc: true };

test("next stage carries kept runes in previous grid order and excludes sold, protected, flagged and sell suggestions", () => {
  const b = batch();
  b.goal = 3;
  b.entries.forEach((e) => Object.assign(e.after, { level: 3, target: 6 }));
  b.entries[2].sold = true;
  b.entries[1].issue = "属性变化";
  b.entries[4].after.protected = ["已锁定"];
  b.entries[3].after.action = "强化";
  const cells = orderResults(b, spd);
  assert.equal(nextStage(b), 6);
  const opts = carryOptions(b, cells, new Map());
  assert.deepEqual(opts.picks, [{ id: "符文-4", position: 1 }]);
  const adjusted = carryOptions(
    b,
    cells,
    new Map([
      ["符文-4", false],
      ["符文-9", true],
      ["符文-11", true],
    ]),
  );
  assert.deepEqual(adjusted.picks, [{ id: "符文-9", position: 5 }]);
  b.entries[3].screen = true;
  assert.equal(ready(b), false);
  assert.equal(nextStage(b), 6);
  assert.equal(nextStage({ ...b, open: true }), null);
  assert.equal(nextStage({ ...b, unexpected: true }), null);
  b.entries[5].after = null;
  assert.equal(nextStage(b), null);
  assert.equal(nextStage(batch()), 15);
});

test("+12 carries recommendations in grid order to +15 and stops with no fifth substat hit", () => {
  const b = batch();
  b.goal = null;
  const cells = orderResults(b, spd);
  assert.equal(batchStage(b), 12);
  const { goal, picks } = carryOptions(b, cells, new Map());
  assert.equal(goal, 15);
  assert.deepEqual(
    picks.map((p) => [p.id, p.position]),
    [
      ["符文-4", 1],
      ["符文-1", 2],
      ["符文-10", 3],
      ["符文-11", 4],
    ],
  );
  const e = b.entries[1];
  assert.ok(candidate(e.after, 15, new Set()));
  assert.ok(!candidate(e.after, 12, new Set()));
  assert.ok(!trackable(e.after, 18, new Set()));
  assert.equal(verdict({ ...e, pending: true, issue: null }), "等待");
  assert.equal(verdict({ ...e, pending: true, issue: "已锁定" }), "复核");
  for (const level of [13, 14]) {
    assert.equal(
      nextStage({ ...b, entries: [{ ...e, after: { ...e.after, level } }] }),
      15,
    );
  }
  e.before = e.after;
  e.after = { ...e.after, value: 63, level: 15, target: null, action: "保留" };
  assert.equal(batchStage(b), null);
  assert.equal(nextStage(b), null);
  assert.equal(
    changes(e, { metrics: { 4: { name: "攻击%" } } }),
    "主属性 攻击% 47 → 63，副属性不变",
  );
  b.entries = [e];
  assert.equal(batchStage(b), 15);
  assert.equal(nextStage(b), null);
  assert.deepEqual(
    carryOptions(b, orderResults(b, spd), new Map([[e.id, true]])).options,
    [],
  );
});

test("warehouse retains ineligible and marked cells, numeric IDs and ties across a page", () => {
  const rows = Array.from({ length: 44 }, (_, i) => row(i + 1, i > 3 ? 20 : 8));
  rows[2].protected = ["已装备"];
  rows[3].warnings = ["资料缺失"];
  rows.push(
    row("9223372036854775807", 25),
    row("9223372036854775806", 25),
    row(4, 20, 0, { kind: "神器" }),
  );
  const all = warehouse(rows, noFilter, {
    ...initialOrder,
    key: "acquired",
    desc: true,
  });
  assert.equal(all.length, 46);
  assert.equal(all[0].g.id, "符文-9223372036854775807");
  assert.equal(all[1].g.id, "符文-9223372036854775806");
  assert.equal(all[2].g.id, "符文-44");
  const sorted = warehouse(rows, noFilter, spd);
  assert.equal(sorted[39].tie, true);
  assert.equal(sorted[40].tie, true);
  assert.equal(sorted[40].position, 41);
  assert.equal(location(41, 8), "6 行 1 列");
  assert.equal(
    warehouse(rows, { ...noFilter, hideEquipped: true }, spd).length,
    45,
  );
  const marks = new Set(["符文-2"]);
  assert.equal(candidate(rows[0], 12, marks), true);
  for (const x of rows.slice(1, 4))
    assert.equal(candidate(x, 12, marks), false);
  const retained = row(1, 15, 0, { action: "保留" });
  assert.equal(candidate(retained, 12, marks), false);
  assert.equal(trackable(retained, 12, marks), false);
  assert.equal(trackable(retained, 9, marks), false);
});

test("match advanced filters without silently conflating innate or grind", () => {
  const rows = [
    row(1, 6, 3),
    row(2, 12),
    row(3, 0, 0, { innate: [8, 6], subs: [] }),
  ];
  const f = { ...noFilter, group: "迅速", sub: 8, min: "6", max: "9" };
  assert.deepEqual(
    warehouse(rows, f, spd).map((x) => x.g.id),
    ["符文-1"],
  );
  assert.equal(warehouse(rows, { ...f, includeInnate: true }, spd).length, 2);
  assert.equal(warehouse(rows, { ...f, slots: [5] }, spd).length, 0);
});
test("use post-upgrade stats, preserve SOLD placeholders and tie ranges", () => {
  const b = batch();
  b.entries[1].before.subs[0].base = 30;
  b.entries[1].sold = true;
  const cells = orderResults(b, spd);
  assert.deepEqual(
    cells.map((x) => x.entry.id),
    [4, 1, 10, 11, 9, 8].map((n) => "符文-" + n),
  );
  assert.equal(verdict(cells[1].entry), "已售出");
  assert.deepEqual(
    cells.slice(3, 5).map((x) => [x.start, x.end]),
    [
      [4, 5],
      [4, 5],
    ],
  );
  assert.deepEqual(
    cells.filter((x) => verdict(x.entry) === "出售").map((x) => x.position),
    [5, 6],
  );
  assert.equal(location(6, 5), "2 行 1 列");
  assert.deepEqual(
    orderResults(b, { ...spd, key: "raw" }).map((x) => x.entry.id),
    [4, 10, 11, 9, 1, 8].map((n) => "符文-" + n),
  );
  assert.deepEqual(
    orderResults(b, { ...spd, key: "sequence" }).map((x) => x.entry.id),
    b.entries.map((x) => x.id),
  );
  assert.deepEqual(summary(b), { count: 6, total: 6, sell: 2 });
  assert.equal(
    changes(b.entries[0], { metrics: { 8: { name: "速度" } } }),
    "速度 5 → 11",
  );
});
test("block incomplete, mismatched and oversized results", () => {
  const b = batch();
  assert.equal(ready(b), true);
  assert.equal(ready({ ...b, unexpected: true }), false);
  assert.equal(ready({ ...b, open: true }), false);
  assert.equal(ready({ ...b, entries: Array(31).fill(b.entries[0]) }), false);
  b.entries[0].issue = "已保护";
  assert.equal(verdict(b.entries[0]), "复核");
  b.entries[0].after.level = 10;
  assert.equal(ready(b), false);
  b.entries[0].after = null;
  assert.equal(ready(b), false);
  assert.equal(summary(b).count, 5);
});
test("warehouse combinations and combined advanced search retain original coordinates", () => {
  const rows = [row(1, 18), row(2, 16), row(3, 16), row(4, 15)];
  rows[2].subs.push({ code: 2, base: 8, grind: 3 });
  rows[3].subs.push({ code: 2, base: 6, grind: 0 });
  const f = {
    ...noFilter,
    sub: 8,
    min: "15",
    extra: [{ sub: 2, min: "10", max: "11" }],
  };
  assert.deepEqual(
    warehouse(rows, f, spd).map((x) => x.g.id),
    ["符文-3"],
  );

  const switched = warehouse(rows, noFilter, { ...spd, scheme: "B" });
  assert.equal(switched[1].g.id, "符文-2");
  assert.equal(switched[1].position, 2);
  assert.equal(switched[1].tie, true);
  assert.equal(switched[3].g.id, "符文-4");
});
test("level ascending with new slot rows preserves empty cells across page boundaries", () => {
  const rows = Array.from({ length: 48 }, (_, i) =>
    row(100 + i, 5, 0, {
      slot: i < 29 ? 1 : i < 36 ? 2 : 3,
      level: i % 2 ? 0 : 15,
      ancient: i % 2 === 0,
    }),
  ).reverse();
  const w = warehouse(rows, noFilter, initialOrder);
  assert.equal(initialOrder.key, "level");
  assert.equal(initialOrder.desc, false);
  assert.equal(w[0].g.level, 0);
  assert.equal(w[28].g.level, 15);
  assert.equal(w[29].position, 33);
  assert.equal(w[35].position, 39);
  assert.equal(w[36].position, 41);
  const page = pageCells(w, 0);
  assert.equal(page.length, 40);
  assert.deepEqual(page.slice(29, 32), [null, null, null]);
  assert.equal(page[39], null);
  assert.equal(pageCells(w, 1).length, 12);
  assert.equal(pageCells(w, 1)[0].position, 41);
  assert.equal(
    warehouse(rows, { ...noFilter, slots: [1, 2] }, initialOrder).length,
    36,
  );
  assert.equal(
    warehouse(rows, { ...noFilter, origin: "ancient" }, initialOrder).length,
    24,
  );
  assert.equal(
    warehouse(rows, { ...noFilter, origin: "normal" }, initialOrder).length,
    24,
  );
  const packed = {
    ...initialOrder,
    scheme: "custom",
    custom: { ...planFor(initialOrder), layout: "packed" },
  };
  assert.equal(warehouse(rows, noFilter, packed)[29].position, 30);
  const all = warehouse(rows, noFilter, { ...initialOrder, scheme: "Q" });
  assert.equal(all[24].g.level, 15);
  assert.equal(all[47].position, 48);
});
test("sets follow game order, ties can use quality, source or either ID direction", () => {
  const rows = [
    row(2, 6, 0, { group: "意志", quality: 5 }),
    row(11, 4, 0, { group: "祝福", quality: 4 }),
    row(10, 6, 0, { group: "祝福", quality: 5 }),
    row(4, 6, 0, { group: "祝福", quality: 5, ancient: true }),
    row(7, 6, 0, { group: "意志", quality: 5, level: 0 }),
  ];
  const ids = (scheme) =>
    warehouse(rows, noFilter, { ...initialOrder, scheme }).map(
      (x) => +x.g.id.split("-")[1],
    );
  assert.deepEqual(ids("A"), [7, 10, 4, 11, 2]);
  assert.deepEqual(ids("B"), [7, 4, 10, 11, 2]);
  assert.deepEqual(ids("C"), [7, 4, 10, 11, 2]);
  assert.deepEqual(ids("D"), [7, 11, 10, 4, 2]);
  assert.deepEqual(ids("E"), [10, 4, 11, 7, 2]);
  assert.deepEqual(ids("M"), [7, 2, 11, 10, 4]);
  assert.deepEqual(ids("I"), [7, 4, 10, 11, 2]);
  assert.deepEqual(ids("T"), [7, 4, 10, 2, 11]);
  for (const scheme of Object.keys(schemes)) {
    const order = { ...initialOrder, scheme };
    assert.equal(validOrder(order, false, [8]), true);
    assert.equal(new Set(ids(scheme)).size, rows.length);
    assert.match(orderLabel(order, false), /强化度↑/);
  }
  assert.ok(
    !validOrder({ ...initialOrder, scheme: "constructor" }, false, [8]),
  );
  assert.ok(
    !validOrder(
      {
        ...initialOrder,
        scheme: "custom",
        custom: { layout: "rows", steps: [] },
      },
      false,
      [8],
    ),
  );
  assert.equal(resultOrder.key, "level");
  assert.ok(!validOrder({ ...resultOrder, key: "submitted" }, false, [8]));
  assert.ok(validOrder(resultOrder, true, [8]));
});
test("request order keeps planned cells intact and suggests only consistent pre-upgrade orders", () => {
  const b = batch();
  b.submitted = b.entries.map((e) => e.id).reverse();
  const items = b.entries.map((e) => e.after).reverse();
  const submissionOrder = { ...resultOrder, key: "submitted" };
  const results = orderResults(b, submissionOrder);
  assert.deepEqual(
    results.map((x) => x.entry.id),
    b.submitted,
  );
  assert.equal(results[0].entry.id, "符文-8");
  assert.equal(b.entries[0].id, "符文-9");
  const match = matchingSchemes(b, items, initialOrder);
  assert.ok(match.includes("M") && !match.includes("A"));
  assert.equal(
    matchingSchemes({ ...b, previous: 1 }, items, initialOrder),
    null,
  );
  b.submitted[0] = b.submitted[1];
  assert.equal(submission(b), null);
  assert.deepEqual(
    orderResults(b, submissionOrder).map((x) => x.entry.id),
    b.entries.map((e) => e.id),
  );
  assert.equal(matchingSchemes(b, items, initialOrder), null);
});

test("bring forward only a newly completed, measured upgrade", () => {
  const b = batch(),
    wait = { ...b, open: true };
  assert.equal(arrived(wait, b), true);
  assert.equal(arrived(b, { ...b, number: 3 }), true);
  assert.equal(arrived(b, b), false);
  assert.equal(arrived(undefined, wait), false);
  assert.equal(arrived(undefined, { ...b, unexpected: true }), false);
  assert.equal(
    arrived(wait, {
      ...b,
      entries: b.entries.map((e) => ({ ...e, after: null, sold: true })),
    }),
    false,
  );
  const screen = {
    ...b,
    entries: b.entries.map((e) => ({ ...e, screen: true })),
  };
  assert.equal(arrived(wait, screen), false);
  assert.equal(arrived(screen, b), true);
  const sold = { ...b, entries: b.entries.map((e) => ({ ...e, sold: true })) };
  assert.equal(arrived(b, sold), false);
  assert.equal(arrived(b, { ...b, number: 1 }), false);
});
test("matching uses pre-upgrade rows even after sales and skips unavailable source order", () => {
  const b = batch();
  b.submitted = ["符文-11", "符文-10", "符文-9", "符文-8", "符文-4", "符文-1"];
  b.entries[0].sold = true;
  const items = b.entries.slice(1).map((e) => e.after);
  const result = matchingSchemes(b, items, initialOrder);
  assert.ok(
    result.includes("A") && !result.includes("M") && !result.includes("B"),
  );
  assert.equal(statHint(row(7, 18, 3), initialOrder), "速21");
});
test("arrows skip all equivalent visible rankings, including nonadjacent presets", () => {
  const rows = [row(1, 6), row(2, 6), row(3, 6)];
  const preview = (o) => pageSignature(warehouse(rows, noFilter, o), 0);
  const next = cycleScheme(initialOrder, false, 1, preview);
  assert.equal(next.scheme, "B");
  assert.equal(cycleScheme(next, false, 1, preview).scheme, "A");
  assert.equal(
    cycleScheme({ ...next, scheme: "M" }, false, -1, preview).scheme,
    "A",
  );
  assert.equal(
    cycleScheme(next, false, 1, () => "same"),
    null,
  );
});
test("result default migrates the old SWEX key while retaining the selected tie-breakers", () => {
  const b = batch();
  const key = { ...resultOrder, key: "submitted", scheme: "A" };
  b.submitted = b.entries.map((e) => e.id).reverse();
  assert.deepEqual(restoredResultOrder(key), { ...initialOrder, scheme: "A" });
  assert.equal(resultOrder.desc, false);
  const cells = orderResults(b, resultOrder);
  assert.deepEqual(
    cells.map((x) => x.entry.id),
    ["符文-11", "符文-10", "符文-9", "符文-8", "符文-4", "符文-1"],
  );
  b.entries[0].issue = "冲突";
  assert.equal(ready(b), false);
  assert.equal(verdict(b.entries[0]), "复核");
  assert.equal(carryOptions(b, cells, new Map()).picks.length, 4);
});
test("batch visibility removes equipped runes before positioning and distinguishes locked from worn", () => {
  const rows = [
    row(12, 9, 0, { protected: ["已装备"] }),
    row(9, 10, 0, { protected: ["RTA 装备"] }),
    row(8, 12, 0, { protected: ["已锁定或标记"] }),
    row(1, 7, 0, { level: 15 }),
  ];
  const grid = warehouse(
    rows,
    { ...noFilter, hideEquipped: true, hideRta: true, hideMax: true },
    initialOrder,
  );
  assert.equal(grid.length, 1);
  assert.equal(grid[0].position, 1);
  assert.ok(candidate(grid[0].g, 12, new Set()));
  assert.equal(warehouse(rows, noFilter, initialOrder).length, 4);
});
