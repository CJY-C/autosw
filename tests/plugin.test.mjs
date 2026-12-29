import { test } from "node:test";
import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import plugin from "../swex/autosw-review.cjs";

const batch = JSON.parse(
  fs.readFileSync(new URL("../examples/batch-result.json", import.meta.url)),
);
function init(t) {
  const proxy = new EventEmitter();
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "swex-plugin-"));
  const config = {
    Config: {
      Plugins: { AutoSWReview: { enabled: false } },
      App: { filesPath: dir },
    },
  };
  const messages = [];
  t.after(() => {
    config.Config.Plugins.AutoSWReview.enabled = false;
    fs.rmSync(dir, { recursive: true, force: true });
  });
  proxy.log = (x) => messages.push(x.message);
  plugin.init(proxy, config);
  const fire = (req = {}, resp = {}) =>
    proxy.emit(
      "apiCommand",
      { wizard_id: batch.wizard_id, command: "UpgradeRuneList", ...req },
      resp,
    );
  const read = () =>
    fs.existsSync(path.join(dir, "live"))
      ? fs
          .readdirSync(path.join(dir, "live"))
          .sort()
          .map((name) =>
            JSON.parse(fs.readFileSync(path.join(dir, "live", name), "utf8")),
          )
      : [];
  return {
    fire,
    read,
    messages,
    signal: () => {
      const p = path.join(dir, ".autosw-review.status");
      return fs.existsSync(p) ? JSON.parse(fs.readFileSync(p, "utf8")) : null;
    },
    on: () => {
      config.Config.Plugins.AutoSWReview.enabled = true;
    },
  };
}
test("SWEX loader signature, opt-in only and sanitized batch output", (t) => {
  const { fire, read, on } = init(t);
  const p = { rune_id_list: batch.rune_id_list, session: "private-field" };
  const r = {
    rune_info_list: batch.runes.map((rune) => ({
      rune: { ...rune, token: "private-field" },
    })),
    other: "private-field",
  };
  fire(p, r);
  assert.deepEqual(read(), []);
  on();
  fire({ ...p, command: "Login" }, r);
  fire(p, { ...r, ret_code: 1 });
  fire({ ...p, wizard_id: "../../" }, r);
  assert.deepEqual(read(), []);
  fire(p, r);
  const [a] = read();
  assert.equal(a.action, "upgrade_runes");
  assert.deepEqual(a.rune_id_list, p.rune_id_list.map(String));
  assert.deepEqual(a.runes, batch.runes);
  assert.ok(!JSON.stringify(a).includes("private-field"));
});
test("multiple same-second events, sell and partial results", (t) => {
  const { fire, read, messages, on } = init(t);
  on();
  const rune = batch.runes[0];
  const id = rune.rune_id;
  fire({ command: "UpgradeRune", rune_id: id }, { rune });
  fire({ command: "SellRune", rune_id_list: [id] });
  fire({ rune_id_list: [id, 1] }, { rune });
  fire({ rune_id_list: [id] }, { rune: { ...rune, wizard_id: 999 } });
  fire({ rune_id_list: [id] }, { rune: { ...rune, sec_eff: [null] } });
  fire(
    { rune_id_list: [id] },
    { runes: [rune, { ...rune, upgrade_curr: 10 }] },
  );
  const results = read();
  assert.deepEqual(
    results.map((e) => e.action),
    ["upgrade_runes", "sell_rune", ...Array(4).fill("review_required")],
  );
  assert.equal(messages.filter((s) => s.includes("不完整")).length, 4);
  assert.equal(results[2].runes, undefined);
});
test("self-check without a game action, then one rune through the batch entry point", (t) => {
  t.mock.timers.enable({ apis: ["setInterval"] });
  const { fire, read, on, signal } = init(t);
  assert.equal(signal(), null);
  on();
  t.mock.timers.tick(2500);
  assert.equal(signal().outcome, "ready");
  assert.equal(signal().activity, 0);
  assert.deepEqual(read(), []);
  fire({ command: "HubUserLogin" }, { token: "private-field" });
  assert.ok(signal().activity);
  assert.deepEqual(read(), []);
  const r = batch.runes[0];
  fire(
    { command: "UpgradeRuneList_v2", rune_info_list: [{ rune_id: r.rune_id }] },
    { upgrade_result_list: [{ rune_info: r }] },
  );
  assert.equal(read()[0].runes.length, 1);
  assert.equal(signal().outcome, "sent");
  assert.equal(signal().count, 1);
  assert.deepEqual(Object.keys(signal()).sort(), [
    "activity",
    "count",
    "outcome",
    "time",
    "upgrade",
    "version",
  ]);
  fire(
    { command: "PowerUpRunes", rune_id_list: [r.rune_id] },
    { result_list: [] },
  );
  assert.equal(signal().outcome, "partial");
  assert.equal(read()[1].action, "review_required");
});
test("support the two SWEX spellings of UpgradeRune_v2", (t) => {
  const { fire, read, on } = init(t);
  on();
  const rune = batch.runes[0];
  for (const command of ["upgradeRune_v2", "UpgradeRune_v2"])
    fire({ command, rune_id: rune.rune_id }, { rune });
  assert.deepEqual(
    read().map((r) => r.runes[0]),
    [rune, rune],
  );
});

test("batch result containers may change without losing grid order or leaking other fields", (t) => {
  const { fire, read, on } = init(t);
  on();
  const first = batch.runes[0],
    second = batch.runes[1];
  const req = {
    command: "PowerUpItemList",
    rune_upgrade_list: [
      { rune_id: first.rune_id },
      { rune_id: second.rune_id },
    ],
  };
  fire(req, {
    nestedPowerUpResults: [
      { newItem: { ...second, note: "secret" } },
      { newItem: first },
    ],
    unrelated: { token: "secret" },
  });
  const [a] = read();
  assert.deepEqual(
    a.rune_id_list,
    [first, second].map((r) => String(r.rune_id)),
  );
  assert.deepEqual(a.runes, [second, first]);
  assert.ok(!JSON.stringify(a).includes("secret"));
  fire(req, { nestedPowerUpResults: [first] });
  assert.equal(read()[1].action, "review_required");
  fire(
    { command: "HubUserLogin", rune_id_list: [first.rune_id] },
    { runes: [first] },
  );
  assert.equal(read().length, 2);
});
test("buyback is distinct from browsing and sales; keep only the whitelisted rune and price", (t) => {
  const { fire, read, on, signal } = init(t);
  on();
  const rune = { ...batch.runes[0], token: "private" };
  const row = { rune, rid: 777, price: 3232, note: "private" };
  fire(
    { command: "SellRune", rune_id_list: [rune.rune_id] },
    { rune_repurchase_list: [row] },
  );
  fire({ command: "GetRuneRepurchaseList" }, { rune_repurchase_list: [row] });
  fire({ command: "RepurchaseRune", rid: 777 }, { rune });
  fire({ command: "RepurchaseRune", rid: 777 }, { rune, ret_code: 1 });
  fire({ command: "RepurchaseRune", rune_id: 7 }, { rune });
  fire(
    { command: "RepurchaseRune", rid: 777 },
    { rune: { ...rune, wizard_id: 6 } },
  );
  const all = read();
  assert.equal(signal().version, 2);
  assert.deepEqual(
    all.map((o) => o.action),
    ["sell_rune", "rune_buyback_list", "repurchase_rune"],
  );
  assert.equal(all[1].list[0].price, 3232);
  assert.equal(all[2].rid, "777");
  assert.equal(all[2].rune.rune_id, rune.rune_id);
  assert.ok(!JSON.stringify(all).includes("private"));
});
test("equip and unequip write separate ordinary and world arena changes", (t) => {
  const { fire, read, on } = init(t);
  on();
  fire({ command: "EquipRune", unit_id: 44, rune_id: 21 });
  fire({ command: "UnequipRune", rune_id: 21 });
  fire(
    { command: "UpdateRuneEquip", content_type: 1, type: 1, occupied_id: 99 },
    { equip_rune_id_list: [11], unequip_rune_id_list: [12] },
  );
  fire(
    { command: "UpdateRuneEquip", content_type: 2, type: 1, occupied_id: 99 },
    { equip_rune_id_list: [21] },
  );
  fire(
    { command: "EquipRuneList" },
    {
      unit_info: { unit_id: 23, name: "private" },
      equip_rune_id_list: [],
      unequip_rune_id_list: [33],
    },
  );
  fire(
    { command: "AmplifyRune_v2", craft_item_id: 77 },
    { rune: batch.runes[0] },
  );
  const all = read();
  assert.equal(all.length, 5);
  assert.deepEqual(
    all.map((e) => e.mob_id),
    ["44", undefined, "99", "23", undefined],
  );
  assert.equal(all[2].arena, true);
  assert.deepEqual(all[1].unequip_rune_id_list, ["21"]);
  assert.ok(!JSON.stringify(all).includes("private"));
  assert.equal(all[4].action, "amplify_rune");
});
