import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "../button";
import { Health, clock, receiptText, syncMessage } from "../sync";
import type { Batch } from "../types";

export function SyncPanel({
  account,
  folder,
  monitoring,
  batch,
  live,
  choose,
  children,
}: {
  children: React.ReactNode;
  account: string;
  folder: string | null;
  monitoring: boolean;
  batch?: Batch;
  live: number;
  choose: () => void;
}) {
  const [health, update] = useState<Health>();
  const [open, expand] = useState(false);
  const [busy, lock] = useState(false);
  const [error, fail] = useState("");
  const [note, inform] = useState("");
  useEffect(() => {
    update(undefined);
    inform("");
    fail("");
    if (!monitoring) return;
    let active = true;
    let timer: number;
    async function check() {
      try {
        const status = await invoke<Health>("sync_health", { account });
        if (!active) return;
        update(status);
        fail("");
        if (status.pulse) inform("");
      } catch (e) {
        if (active) fail(String(e));
      }
      if (active) timer = window.setTimeout(check, 2000);
    }
    void check();
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [account, folder, monitoring]);
  async function perform(install: boolean, direct = false) {
    if (busy) return;
    lock(true);
    inform("");
    try {
      if (install) {
        if (direct) await invoke("install_review_plugin", { folder });
        if (direct || (await invoke<boolean>("save_review_plugin"))) {
          expand(true);
          inform(
            "已保存。完全退出并重开 SWEX，在 Settings → Plugins 勾选 AutoSWReview。",
          );
        }
      } else {
        await invoke("rescan");
        inform("已请求重扫，文件稳定后会自动复评。");
      }
    } catch (e) {
      expand(true);
      inform(String(e));
    } finally {
      lock(false);
    }
  }
  const needsFolder = !monitoring || (health && health.root !== "root");
  const install =
    health &&
    (!health.pulse || health.pulse.version === 1) &&
    health.plugin !== "current";
  const message =
    error ||
    (!monitoring
      ? "选择 SWEX 输出目录，自动接收强化结果"
      : health
        ? syncMessage(health, batch)
        : "正在检查 SWEX 目录…");
  return (
    <div className="sync-panel">
      <div className="toolbar">
        <button
          className="sync-label mr-auto"
          onClick={() => expand(!open)}
          aria-expanded={open}
        >
          <span>{message}</span> <u>{open ? "收起" : "接入详情"}</u>
        </button>
        {needsFolder ? (
          <Button variant="outline" onClick={choose}>
            选择目录
          </Button>
        ) : (
          install && (
            <Button
              variant="outline"
              title={
                health.plugin === "missing"
                  ? "仅新建 " + folder + "\\plugins\\AutoSWReview.js"
                  : "另存 AutoSWReview.js"
              }
              disabled={busy}
              onClick={() => void perform(true, health.plugin === "missing")}
            >
              {health?.plugin === "missing" ? "安装批量插件" : "更新批量插件"}
            </Button>
          )
        )}
      </div>
      {open && (
        <div className="sync-info">
          <p>监控目录　{folder || "未选择"}</p>
          {health && (
            <>
              <p>最近整仓　{receiptText(health.profile)}</p>
              <p>
                最近增量　{receiptText(health.live)}　
                {health.live_dir ? "已建 live 目录" : "未发现 live 目录"}
              </p>
              <p>最近强化　{receiptText(health.upgrade)}</p>
              <p>
                插件自检　{health.pulse ? clock(health.pulse.time) : "未收到"}
                　整仓后有 {live} 枚符文变化
              </p>
            </>
          )}
          <p>
            选择 SWEX 输出根目录，包含 plugins 和账号 JSON。将 AutoSWReview.js
            保存进 plugins 文件夹，重启 SWEX 后在 Settings → Plugins 启用
            AutoSWReview。插件自检无需强化。
          </p>
          <p>
            已接入时可直接在游戏批量强化。先选批能逐枚跟踪进度。没收到文件时，可导入该账号新整仓补齐，或用下方的读屏功能核对单枚详情。
          </p>
          <div className="toolbar">
            {!needsFolder && (
              <Button variant="outline" onClick={choose}>
                更换目录
              </Button>
            )}
            {(!install || needsFolder) && (
              <Button
                variant="outline"
                disabled={busy}
                onClick={() => void perform(true)}
              >
                保存 AutoSWReview.js
              </Button>
            )}
            {monitoring && (
              <Button
                variant="outline"
                disabled={busy}
                onClick={() => void perform(false)}
              >
                重新扫描
              </Button>
            )}
          </div>
          {children}
          {note && <p className="caution">{note}</p>}
        </div>
      )}
    </div>
  );
}
