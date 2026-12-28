// Standalone SWEX external plugin. Install as plugins/AutoSWReview.js.
// Only local rune results and the ordered list of IDs are exported. Never
// serialize a whole event or persist login data. This module sends no input.
"use strict";
const fs = require("node:fs");
const path = require("node:path");
let seq = 0;
const fields = [
  "rune_id",
  "set_id",
  "slot_no",
  "class",
  "extra",
  "upgrade_curr",
  "occupied_id",
  "unit_id",
  "variation",
  "locked",
  "is_locked",
  "lock",
];
function positive(x) {
  return (
    (Number.isSafeInteger(x) && x > 0) ||
    (typeof x === "string" && /^[1-9][0-9]{0,18}$/.test(x))
  );
}
function scalar(x) {
  return (
    Number.isSafeInteger(x) ||
    typeof x === "boolean" ||
    (typeof x === "string" && /^[0-9]{1,19}$/.test(x))
  );
}
function stat(x, n) {
  if (!Array.isArray(x) || x.length < n || !x.slice(0, n).every(scalar)) return;
  return x.slice(0, n);
}
function collect(payload, found, wizard, depth = 0) {
  if (!payload || depth > 5 || found.size > 30 || typeof payload !== "object")
    return;
  if (Array.isArray(payload)) {
    for (const item of payload.slice(0, 31))
      collect(item, found, wizard, depth + 1);
    return;
  }
  if (
    positive(payload.rune_id) &&
    scalar(payload.upgrade_curr) &&
    Array.isArray(payload.sec_eff)
  ) {
    if (
      (payload.wizard_id != null && String(payload.wizard_id) !== wizard) ||
      payload.sec_eff.some((x) => !Array.isArray(x) || !scalar(x[0]))
    ) {
      found.invalid = true;
      return;
    }
    const rune = {};
    for (const key of fields)
      if (scalar(payload[key])) rune[key] = payload[key];
    rune.pri_eff = stat(payload.pri_eff, 2);
    rune.prefix_eff = stat(payload.prefix_eff, 2);
    rune.sec_eff = payload.sec_eff
      .filter((x) => Array.isArray(x) && +x[0] !== 0)
      .map((x) => stat(x, 4));
    if (
      rune.pri_eff &&
      rune.sec_eff.length <= 4 &&
      rune.sec_eff.every(Boolean)
    ) {
      const id = String(payload.rune_id);
      if (
        found.has(id) &&
        JSON.stringify(found.get(id)) !== JSON.stringify(rune)
      )
        found.invalid = true;
      found.set(id, rune);
    } else {
      found.invalid = true;
    }
    return;
  }
  // Allow common SWEX single, list, nested-info and ID-keyed representations.
  for (const key of Object.keys(payload)) {
    if (
      /^(?:runes?|.*_rune(?:s|_info|_list)?|rune_(?:info|list|info_list|upgrade_list|upgrade_result_list|result_list|data|data_list)|results?|result_list|info|changed_item_list|\d+)$/i.test(
        key,
      )
    )
      collect(payload[key], found, wizard, depth + 1);
  }
}
function event(req, resp) {
  if (
    !req ||
    !resp ||
    !positive(req.wizard_id) ||
    (resp.ret_code != null && Number(resp.ret_code) !== 0)
  )
    return;
  const command = String(req.command || "")
    .replace(/_/g, "")
    .toLowerCase();
  const ids =
    req.rune_id_list ??
    req.rune_ids ??
    req.rune_list ??
    (req.rune_id ? [req.rune_id] : []);
  const order = Array.isArray(ids)
    ? ids
        .map((x) => x?.rune_id ?? x)
        .filter(positive)
        .map(String)
    : [];
  const wizard_id = String(req.wizard_id);
  if (resp.wizard_id != null && String(resp.wizard_id) !== wizard_id) return;
  const broken =
    !Array.isArray(ids) ||
    order.length !== ids.length ||
    new Set(order).size !== order.length;
  if (
    !broken &&
    /^sellrunes?(?:list)?(?:v\d+)?$/.test(command) &&
    order.length
  ) {
    return { wizard_id, action: "sell_rune", rune_id_list: order };
  }
  if (
    !command.includes("rune") ||
    !/(upgrade|powerup|enhance|levelup)/.test(command)
  )
    return;
  const runes = new Map();
  collect(resp, runes, wizard_id);
  if (
    broken ||
    runes.invalid ||
    !runes.size ||
    runes.size > 30 ||
    (order.length &&
      (order.length !== runes.size || !order.every((k) => runes.has(k))))
  ) {
    return { wizard_id, action: "review_required" };
  }
  const result = {
    wizard_id,
    action: "upgrade_runes",
    runes: [...runes.values()],
  };
  if (order.length) result.rune_id_list = order;
  return result;
}
module.exports = {
  pluginName: "AutoSWReview",
  pluginDescription:
    "仅在本地 live 目录输出符文强化和出售结果，供 AutoSW 复评。",
  defaultConfig: { enabled: false },
  defaultConfigDetails: {},
  init(proxy, config) {
    proxy.on("apiCommand", (req, resp) => {
      if (!config.Config.Plugins.AutoSWReview?.enabled) return;
      try {
        const data = event(req, resp);
        if (!data) return;
        const dir = path.join(config.Config.App.filesPath, "live");
        fs.mkdirSync(dir, { recursive: true });
        const timestamp = Date.now();
        const file = path.join(
          dir,
          "autosw-" +
            data.wizard_id +
            "-" +
            timestamp +
            "-" +
            process.pid +
            "-" +
            String(++seq).padStart(6, "0") +
            ".json",
        );
        fs.writeFileSync(file, JSON.stringify({ ...data, timestamp }), {
          flag: "wx",
        });
        if (data.action === "review_required") {
          proxy.log({
            type: "info",
            source: "plugin",
            name: "AutoSWReview",
            message: "未收到完整的强化属性，请重新导出完整档案。",
          });
        }
      } catch {
        proxy.log({
          type: "error",
          source: "plugin",
          name: "AutoSWReview",
          message: "无法保存符文结果，请检查本地输出目录。",
        });
      }
    });
  },
};
