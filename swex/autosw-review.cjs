// Standalone SWEX external plugin. Install as plugins/AutoSWReview.js.
// Allowlist only rune changes, equipment IDs and a local health signal.
// Never serialize a whole event or persist login data. No network or input.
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
  if (
    !payload ||
    found.invalid ||
    found.size > 30 ||
    typeof payload !== "object"
  )
    return;
  if (depth > 8 || ++found.visits > 2000) {
    found.invalid = true;
    return;
  }
  if (Array.isArray(payload)) {
    for (const item of payload) collect(item, found, wizard, depth + 1);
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
  // SWEX versions can wrap the same rune in different result containers.
  // Only visit response objects of a rune power-up. Never export wrappers.
  for (const value of Object.values(payload)) {
    collect(value, found, wizard, depth + 1);
  }
}
function one(raw, wizard) {
  const runes = new Map();
  runes.visits = 0;
  if (!raw?.rune_id) return;
  collect(raw, runes, wizard);
  if (!runes.invalid && runes.size === 1) return runes.values().next().value;
}
function listed(resp, wizard) {
  const rows = resp.rune_repurchase_list ?? resp.runes;
  if (!Array.isArray(rows) || rows.length > 1000) return;
  const seen = new Set();
  const list = [];
  for (const row of rows) {
    const rune = one(row?.rune ?? row, wizard);
    if (
      !rune ||
      (row.wizard_id != null && String(row.wizard_id) !== wizard) ||
      seen.has(String(rune.rune_id))
    )
      return;
    seen.add(String(rune.rune_id));
    list.push({
      rune,
      rid: positive(row.rid) ? String(row.rid) : undefined,
      price: positive(row.price) ? Number(row.price) : undefined,
    });
  }
  return list;
}
function equipment(req, resp, command, wizard_id) {
  const owner = req.unit_id ?? req.occupied_id ?? resp.unit_info?.unit_id;
  const arena = command === "updateruneequip";
  if (arena && (Number(req.content_type) !== 1 || Number(req.type) !== 1))
    return;
  const equip =
    command === "equiprune" ? [req.rune_id] : (resp.equip_rune_id_list ?? []);
  const remove =
    command === "unequiprune"
      ? [req.rune_id]
      : (resp.unequip_rune_id_list ?? []);
  if (
    ![equip, remove].every(
      (a) => Array.isArray(a) && a.length <= 1000 && a.every(positive),
    ) ||
    (!equip.length && !remove.length)
  )
    return;
  if (
    resp.unit_info?.wizard_id != null &&
    String(resp.unit_info.wizard_id) !== wizard_id
  )
    return;
  return {
    wizard_id,
    action: "equip_rune_list",
    arena,
    mob_id: positive(owner) ? String(owner) : undefined,
    equip_rune_id_list: equip.map(String),
    unequip_rune_id_list: remove.map(String),
  };
}
function event(req, resp) {
  if (
    !req ||
    !resp ||
    !positive(req.wizard_id) ||
    (resp.ret_code != null && Number(resp.ret_code) !== 0)
  )
    return;
  const command = String(req.command || resp.command || "")
    .replace(/_/g, "")
    .toLowerCase();
  const ids =
    req.rune_id_list ??
    req.rune_ids ??
    req.rune_list ??
    req.rune_info_list ??
    req.rune_upgrade_list ??
    req.upgrade_rune_list ??
    (req.rune_id ? [req.rune_id] : []);
  const order = Array.isArray(ids)
    ? ids
        .map((x) => x?.rune_id ?? x?.rune?.rune_id ?? x)
        .filter(positive)
        .map(String)
    : [];
  const wizard_id = String(req.wizard_id);
  if (resp.wizard_id != null && String(resp.wizard_id) !== wizard_id) return;
  if (command === "getrunerepurchaselist") {
    const list = listed(resp, wizard_id);
    if (list) return { wizard_id, action: "rune_buyback_list", list };
    return;
  }
  if (command === "repurchaserune") {
    // The purchase record (rid) and the rune ID are unrelated.
    const rune = one(resp.rune ?? resp.rune_info, wizard_id);
    if (
      !rune ||
      (req.rune_id != null && String(req.rune_id) !== String(rune.rune_id)) ||
      (req.rid != null && !positive(req.rid))
    )
      return;
    return {
      wizard_id,
      action: "repurchase_rune",
      rune,
      rid: req.rid != null ? String(req.rid) : undefined,
    };
  }
  if (
    ["equiprune", "unequiprune", "equiprunelist", "updateruneequip"].includes(
      command,
    )
  )
    return equipment(req, resp, command, wizard_id);
  if (
    command === "updateunitequip" &&
    resp.EquipRuneList &&
    !Number(resp.EquipRuneList.ret_code)
  )
    return equipment(req, resp.EquipRuneList, "equiprunelist", wizard_id);
  if (/^amplifyrune(v[0-9]+)?$/.test(command)) {
    const rune = one(resp.rune, wizard_id);
    if (rune && String(req.rune_id ?? rune.rune_id) === String(rune.rune_id))
      return {
        wizard_id,
        action: "amplify_rune",
        rune_id: rune.rune_id,
        rune,
        craft_id: positive(req.craft_item_id)
          ? String(req.craft_item_id)
          : undefined,
      };
    return;
  }
  const broken =
    !Array.isArray(ids) ||
    order.length !== ids.length ||
    new Set(order).size !== order.length;
  if (
    !broken &&
    /^sellrunes?(?:list)?(?:v\d+)?$/.test(command) &&
    order.length
  ) {
    return {
      wizard_id,
      action: "sell_rune",
      rune_id_list: order,
      list: resp.rune_repurchase_list ? listed(resp, wizard_id) : undefined,
    };
  }
  if (
    (!command.includes("rune") && !order.length) ||
    !/(upgrade|powerup|enhance|levelup|reinforce)/.test(command)
  )
    return;
  const runes = new Map();
  runes.visits = 0;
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

// Keep this out of live/*.json so native LiveSync consumers do not mistake
// a connectivity check for a game result. No event payloads or player IDs.
function health(proxy, config) {
  let root;
  let lastWrite = 0;
  let signal;
  let warned = false;
  function update(activity = false, outcome, count = 0) {
    if (!config.Config.Plugins.AutoSWReview?.enabled) {
      root = undefined;
      return false;
    }
    const now = Date.now();
    if (!root || root !== config.Config.App.filesPath) {
      root = config.Config.App.filesPath;
      signal = {
        version: 2,
        activity: 0,
        upgrade: 0,
        outcome: "ready",
        count: 0,
      };
      lastWrite = 0;
    }
    const first = activity && !signal.activity;
    if (activity) signal.activity = now;
    if (outcome) Object.assign(signal, { upgrade: now, outcome, count });
    if (!first && !outcome && lastWrite && now - lastWrite < 10000) return true;
    lastWrite = now;
    try {
      const target = path.join(root, ".autosw-review.status");
      const temp = target + "." + process.pid + ".tmp";
      fs.writeFileSync(temp, JSON.stringify({ ...signal, time: now }));
      fs.renameSync(temp, target);
      warned = false;
    } catch {
      if (!warned)
        proxy.log({
          type: "error",
          source: "plugin",
          name: "AutoSWReview",
          message: "无法写入本地插件自检状态，请检查 SWEX 输出目录。",
        });
      warned = true;
    }
    return true;
  }
  update();
  const timer = setInterval(update, 2500);
  timer.unref?.();
  return update;
}

module.exports = {
  pluginName: "AutoSWReview",
  pluginDescription:
    "在本机 live 目录记录符文强化、出售、回购、装备和精炼，用于本地复评。",
  defaultConfig: { enabled: false },
  defaultConfigDetails: {},
  init(proxy, config) {
    const update = health(proxy, config);
    proxy.on("apiCommand", (req, resp) => {
      if (!update(true)) return;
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
          update(true, "partial");
          proxy.log({
            type: "info",
            source: "plugin",
            name: "AutoSWReview",
            message: "强化结果不完整，已通知 AutoSW，未更新仓库。",
          });
        } else if (data.action === "upgrade_runes") {
          update(true, "sent", data.runes.length);
          proxy.log({
            type: "success",
            source: "plugin",
            name: "AutoSWReview",
            message: "已导出 " + data.runes.length + " 枚符文强化结果。",
          });
        }
      } catch {
        update(true, "failed");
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
