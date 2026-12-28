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
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const config = {
    Config: {
      Plugins: { AutoSWReview: { enabled: false } },
      App: { filesPath: dir },
    },
  };
  const messages = [];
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
  assert.equal(messages.length, 4);
  assert.equal(results[2].runes, undefined);
});
