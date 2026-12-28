import assert from "node:assert/strict";
import { test } from "node:test";
import { syncMessage } from "../src/sync.ts";

const batch = { open: true, time: 10, started_ms: 10500 };
const health = {
  root: "root",
  live_dir: true,
  plugin: "current",
  pulse: {
    activity: 10100,
    time: 11000,
    upgrade: 0,
    outcome: "ready",
    count: 0,
  },
  upgrade: null,
  profile: null,
  live: null,
};

test("a file watcher, a responding plugin and an upgrade are separate states", () => {
  assert.match(syncMessage({ ...health, root: "child" }, batch), /根目录/);
  assert.match(
    syncMessage({ ...health, plugin: "missing", pulse: null }, batch),
    /缺少批量插件/,
  );
  assert.match(
    syncMessage({ ...health, pulse: null }, batch),
    /勾选 AutoSWReview/,
  );
  assert.match(syncMessage(health, batch), /等待本批/);
  const earlier = {
    time: 10200,
    kind: "batch",
    outcome: "updated",
    different: false,
  };
  assert.match(syncMessage({ ...health, upgrade: earlier }, batch), /等待本批/);
  assert.match(
    syncMessage({ ...health, live: { time: 11000 } }, batch),
    /其他增量/,
  );
  const pulse = { ...health.pulse, outcome: "sent", count: 3, upgrade: 15000 };
  assert.match(syncMessage({ ...health, pulse }, batch, 21000), /写出 3 枚/);
});
test("separate missing data, wrong account, read error, stale snapshot and duplicates", () => {
  const status = (props) =>
    syncMessage(
      { ...health, upgrade: { time: 11000, kind: "batch", ...props } },
      batch,
    );
  assert.match(status({ kind: "partial" }), /属性不全/);
  assert.match(status({ outcome: "error" }), /读取失败/);
  assert.match(status({ outcome: "older" }), /早于整仓/);
  assert.match(status({ different: true }), /其他账号/);
  assert.match(status({ outcome: "unchanged" }), /没有新变化/);
  assert.match(status({ outcome: "updated" }), /批量强化 · 已更新/);
});
