import type { Batch } from "./types";

type Receipt = {
  time: number;
  kind: "profile" | "single" | "batch" | "partial" | "other" | "unknown";
  outcome: "updated" | "unchanged" | "older" | "ignored" | "error" | "cached";
  different: boolean;
};
export type Health = {
  root: "root" | "unavailable" | "child" | "unconfirmed";
  live_dir: boolean;
  plugin: "missing" | "different" | "current";
  profile: Receipt | null;
  live: Receipt | null;
  upgrade: Receipt | null;
  pulse: {
    version?: number;
    time: number;
    activity: number;
    upgrade: number;
    outcome: "ready" | "sent" | "partial" | "failed";
    count: number;
  } | null;
};

export const clock = (t: number) =>
  new Date(t).toLocaleTimeString("zh-CN", { hour12: false });
export function receiptText(r: Receipt | null) {
  if (!r) return "未发现";
  const kind = {
    profile: "整仓",
    single: "单枚强化",
    batch: "批量强化",
    partial: "强化属性不全",
    other: "其他事件",
    unknown: "事件文件",
  }[r.kind];
  const result = {
    updated: "已更新",
    unchanged: "无新变化",
    older: "早于整仓",
    ignored: "无需导入",
    error: "读取失败",
    cached: "旧版已处理",
  }[r.outcome];
  return [clock(r.time), kind, r.different ? "其他账号" : result].join(" · ");
}

export function syncMessage(h: Health, batch?: Batch, now = Date.now()) {
  const start = batch?.open ? batch.started_ms || batch.time * 1000 : 0;
  const { pulse: p, upgrade: u, live } = h;
  if (h.root === "unavailable") return "目录不可用，请重选 SWEX 输出目录";
  if (h.root === "child") return "选中了子目录，请改选 SWEX 输出根目录";
  if (start && p && p.upgrade >= start && p.outcome === "failed")
    return "插件未能保存强化结果，请检查目录权限";
  if (start && u && u.time >= start) {
    if (u.different) return "收到其他账号的强化结果，请核对账号";
    if (u.kind === "partial") return "强化属性不全，可用读屏跟批";
    if (u.outcome === "error") return "强化文件读取失败，请检查提示或重新扫描";
    if (u.outcome === "older") return "强化文件早于整仓，已跳过";
    if (u.outcome === "unchanged") return "收到强化文件，等级或属性没有新变化";
  }
  if (
    start &&
    p &&
    p.upgrade >= start &&
    p.outcome === "sent" &&
    (!u || u.time + 1000 < p.upgrade) &&
    now - p.upgrade > 4000
  )
    return "插件已写出 " + p.count + " 枚，监听未读到，请重新扫描";
  if (
    start &&
    live &&
    live.time >= start &&
    live.outcome === "error" &&
    (!u || live.time > u.time)
  )
    return "增量文件读取失败，请重新扫描";
  if (!p) {
    if (h.root === "unconfirmed")
      return "未找到 plugins 文件夹，请核对 SWEX 输出目录";
    if (h.plugin === "missing")
      return "缺少批量插件，LiveSync 可能漏掉批量强化";
    if (h.plugin === "different") return "插件版本不同，未收到自检";
    return "插件已保存，请重启 SWEX 并勾选 AutoSWReview";
  }
  if (p.version === 1)
    return h.plugin === "current"
      ? "新版插件已保存，请重启 SWEX 启用回购同步"
      : "旧版插件未同步回购，请更新 AutoSWReview";
  if (!p.activity) return "插件已连接，等待 SWEX 收到游戏事件";
  if (start && (!u || u.time < start)) {
    if (live && live.time >= start) return "已收到其他增量，本批还没有强化文件";
    return "插件已连接，等待本批强化结果";
  }
  return (
    "插件已连接 · " + (u ? receiptText(u) : "游戏事件 " + clock(p.activity))
  );
}
