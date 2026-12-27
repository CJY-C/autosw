import { useState, useEffect, useRef } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import {
  LayoutDashboard,
  Hexagon,
  Gem,
  TrendingUp,
  Coins,
  Settings2,
  History,
  FolderOpen,
  Upload,
  ArrowRight,
  X,
  ShieldCheck,
  FolderSync,
  ScanSearch,
} from "lucide-react";
import { Automation } from "./automation";
import { Button } from "./button";
import { Report, Status, Config, Row, tiers, stamp, actions } from "./types";
import { Rules } from "./rules";
import { Items } from "./list";
import "./style.css";
const pages = [
  "数据总览",
  "符文管理",
  "神器管理",
  "强化建议",
  "出售建议",
  "规则配置",
  "历史记录",
  "自动化",
];
const icons = [
  LayoutDashboard,
  Hexagon,
  Gem,
  TrendingUp,
  Coins,
  Settings2,
  History,
  ScanSearch,
];
function Overview({
  r,
  go,
}: {
  r: Report;
  go: (page: number, filter?: string) => void;
}) {
  const counts = (items: Row[]) =>
    actions.map((a) => items.filter((g) => g.action === a).length);
  const n = counts(r.items);
  return (
    <>
      <div className="hero">
        <div>
          <div className="eyebrow">仓库装备总数</div>
          <strong>{r.items.length.toLocaleString()}</strong> 件
          <div className="flex gap-6 mt-4">
            <span>筛选强度 · {tiers[r.config.tier]}</span>
            <button className="flex items-center gap-2" onClick={() => go(5)}>
              调整规则 <ArrowRight />
            </button>
          </div>
        </div>
        <div className="orbit">
          <img src="/icon.svg" width="82" />
        </div>
      </div>
      <div className="grid grid-cols-2 gap-5 my-5">
        {["符文", "神器"].map((k, i) => {
          const items = r.items.filter((g) => g.kind === k),
            Icon = icons[i + 1];
          return (
            <section className="!mb-0" key={k}>
              <button className="toolbar w-full" onClick={() => go(i + 1)}>
                <Icon />
                <h2>{k}</h2>
                <b className="ml-auto">{items.length} 件</b>
                <ArrowRight />
              </button>
              <div className="bar">
                {counts(items).map(
                  (v, j) =>
                    v > 0 && (
                      <div
                        key={j}
                        className={"a" + j}
                        title={actions[j] + " " + v}
                        style={{ width: (v / items.length) * 100 + "%" }}
                      />
                    ),
                )}
              </div>
              <div className="grid grid-cols-3 gap-3">
                {counts(items).map((v, j) => (
                  <button
                    key={j}
                    className={"legend a" + j}
                    onClick={() => go(i + 1, actions[j])}
                  >
                    {actions[j]} <b>{v}</b>
                  </button>
                ))}
              </div>
            </section>
          );
        })}
      </div>
      <section>
        <h2>待处理</h2>
        {[1, 2, 4].map((i, j) => {
          const Icon = [TrendingUp, Coins, ShieldCheck][j];
          return (
            <button
              key={i}
              className="task"
              onClick={() => go([3, 4, 0][j], actions[i])}
            >
              <Icon />
              <b>{["强化建议", "出售建议", "人工复核"][j]}</b>
              <p>
                {
                  [
                    "查看下一阶段和潜力上限",
                    "逐件核对低于保留线的装备",
                    "检查未知属性和缺失的保护信息",
                  ][j]
                }
              </p>
              <strong className="ml-auto">{n[i]} 件</strong>
              <ArrowRight />
            </button>
          );
        })}
      </section>
    </>
  );
}
function App() {
  const [state, set] = useState<Status>(),
    [report, show] = useState<Report>(),
    [account, select] = useState(""),
    [page, nav] = useState(0),
    [filter, setFilter] = useState(""),
    [error, fail] = useState(""),
    [notice, tell] = useState(""),
    [folders, manage] = useState(false);
  const [queue, change] = useState<string[]>([]);
  const version = useRef(0),
    current = useRef("");
  function go(p: number, f = "") {
    nav(p);
    setFilter(f);
    document.querySelector("main")?.scrollTo(0, 0);
  }
  async function refresh(prefer?: string, config?: Config) {
    const seq = ++version.current;
    try {
      const status = await invoke<Status>("status");
      const id = prefer || current.current || status[0][0]?.account;
      const r = id
        ? await invoke<Report>("report", { account: id, config })
        : undefined;
      if (seq !== version.current) return false;
      if (id !== current.current) {
        go(0);
        change([]);
        current.current = id || "";
      }
      set(status);
      select(id || "");
      show(r);
      return true;
    } catch (e) {
      fail(String(e));
      return false;
    }
  }
  async function run(f: () => Promise<void>) {
    fail("");
    tell("");
    try {
      await f();
    } catch (e) {
      fail(String(e));
    }
  }
  function load(path?: string) {
    return run(async () => {
      const p =
        path ||
        (await open({
          filters: [{ name: "SWEX JSON", extensions: ["json"] }],
        }));
      if (!p) return;
      const [id, changed] = await invoke<[string, boolean]>("import_file", {
        path: p,
      });
      await refresh(id);
      tell(changed ? "导入完成，已更新仓库" : "与最新快照相同，已跳过");
    });
  }
  function folder(stop = false) {
    return run(async () => {
      const path = stop ? "" : await open({ directory: true });
      if (path === null) return;
      await invoke("directory", { path });
      await refresh();
      manage(false);
    });
  }
  useEffect(() => {
    const un = [
      listen("refresh", () => {
        void refresh();
        tell("监控目录有新数据，已刷新账号列表");
      }),
      listen<string>("import-error", (e) => fail(e.payload)),
      getCurrentWebview().onDragDropEvent((e) => {
        if (e.payload.type === "drop") void load(e.payload.paths[0]);
      }),
    ];
    void refresh();
    return () => un.forEach((p) => p.then((f) => f()));
  }, []);
  const acc = state?.[0].find((a) => a.account === account);
  const buttons = (
    <>
      <Button
        variant="outline"
        onClick={() => (state?.[1] ? manage(!folders) : folder())}
      >
        <FolderOpen />
        {state?.[1] ? "监控设置" : "选择目录"}
      </Button>
      <Button onClick={() => load()}>
        <Upload />
        导入 JSON
      </Button>
    </>
  );
  return (
    <>
      <aside>
        <div className="brand">
          <img src="/icon.svg" width="39" />
          AutoSW
        </div>
        <select
          aria-label="切换账号"
          disabled={!acc}
          value={account}
          onChange={(e) => refresh(e.target.value)}
        >
          {acc ? (
            state?.[0].map((a) => (
              <option key={a.account} value={a.account}>
                {a.name} · {a.account}
              </option>
            ))
          ) : (
            <option>尚未导入账号</option>
          )}
        </select>
        <small>仓库分析</small>
        {pages.map((name, i) => {
          const Icon = icons[i];
          return (
            <button
              key={i}
              className={page === i ? "active" : ""}
              disabled={!acc && !!i}
              onClick={() => go(i)}
            >
              <Icon />
              {name}
            </button>
          );
        })}
        <button className="mt-auto" onClick={() => manage(!folders)}>
          <FolderSync />
          {state?.[2] ? "正在监控" : state?.[1] ? "目录不可用" : "未开启监控"}
        </button>
        <footer>本地存储　·　v0.2.4</footer>
      </aside>
      <main>
        <div className="containerMain">
          <header>
            <div className="mr-auto">
              <h1>{pages[page]}</h1>
              <p>{acc ? "最近导入　" + stamp(acc.time) : "Steam · 魔灵召唤"}</p>
            </div>
            {buttons}
          </header>
          {(error || notice) && (
            <div className={"alert " + (error ? "error" : "")}>
              {error || notice}
              <button
                onClick={() => {
                  fail("");
                  tell("");
                }}
              >
                <X />
              </button>
            </div>
          )}
          {folders && (
            <section>
              <h2>SWEX 导出目录</h2>
              <p className="my-3 break-all">
                {state?.[1] || "请选择专用目录，将读取其中的 JSON 文件。"}
              </p>
              <div className="toolbar">
                <Button onClick={() => folder()}>选择目录</Button>
                {state?.[1] && (
                  <Button variant="outline" onClick={() => folder(true)}>
                    停止监控
                  </Button>
                )}
                <Button variant="ghost" onClick={() => manage(false)}>
                  关闭
                </Button>
              </div>
            </section>
          )}
          {!report || !state ? (
            <section className="empty">
              <div className="orbit">
                <img src="/icon.svg" width="74" />
              </div>
              <h1>导入你的第一份仓库快照</h1>
              <p className="my-3">
                将 SWEX 导出的账号 JSON 拖到这里，或选择导出目录自动更新。
              </p>
              <div className="toolbar justify-center my-6">{buttons}</div>
              <small>仅在本机分析 · 不登录游戏 · 不会自动出售装备</small>
            </section>
          ) : page === 0 && !filter ? (
            <Overview r={report} go={go} />
          ) : page === 5 ? (
            <Rules
              key={account}
              current={report.config}
              defaults={state[3]}
              cuts={state[4]}
              items={report.items}
              apply={(c) => refresh(account, c)}
            />
          ) : page === 7 ? (
            <Automation
              key={account}
              account={account}
              r={report}
              queue={queue}
              change={change}
              choose={() => go(3)}
            />
          ) : page === 6 ? (
            <section>
              <h2>仓库快照</h2>
              <p>按导入时间排序。消失表示本次快照未包含该装备。</p>
              {report.history.map((h, i) => (
                <details key={i}>
                  <summary>
                    {stamp(h.time)}　　新增 {h.added.length}　　消失{" "}
                    {h.removed.length}　　变化 {h.changed.length}
                  </summary>
                  {[h.added, h.removed, h.changed].map(
                    (a, j) =>
                      a.length > 0 && (
                        <p key={j}>
                          {["新增", "消失", "变化"][j]}　{a.join("、")}
                        </p>
                      ),
                  )}
                </details>
              ))}
            </section>
          ) : (
            <Items
              key={account + page + filter}
              enqueue={(ids) => {
                change(ids);
                go(7);
              }}
              report={report}
              page={page}
              initial={filter}
              mark={(ids) =>
                run(async () => {
                  await invoke("mark", { account, ids });
                  await refresh();
                })
              }
              download={(content) =>
                run(() => invoke("export_csv", { content }))
              }
            />
          )}
        </div>
      </main>
    </>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
