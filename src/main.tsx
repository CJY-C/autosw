import { version as appVersion } from "../package.json";
import { useState, useEffect, useLayoutEffect, useRef } from "react";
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
  Grid2X2Check,
  Swords,
  SlidersHorizontal,
  Gift,
} from "lucide-react";
import { RtaPage } from "./rta/page";
import { ReviewPage } from "./review";
import { arrived, summary } from "./batch";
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
  "仓库复评",
  "RTA 配装",
  "活动自选",
  "理想面板",
];
const icons = [
  LayoutDashboard,
  Hexagon,
  Gem,
  TrendingUp,
  Coins,
  Settings2,
  History,
  Grid2X2Check,
  Swords,
  Gift,
  SlidersHorizontal,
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
  const b = r.review.sessions[0];
  return (
    <>
      <div className="hero">
        <div>
          <div className="eyebrow">仓库装备总数</div>
          <strong>{r.items.length.toLocaleString()}</strong> 件
          <div className="flex gap-6 mt-4">
            <span>
              符文{r.config.high_standard.enabled ? "高标准" : "基础评分"} ·{" "}
              {tiers[r.config.tier]}档
            </span>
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
        <button className="task" onClick={() => go(7)}>
          <Grid2X2Check />
          <b>符文仓库与复评</b>
          <p>
            {b
              ? "第 " +
                b.number +
                " 批 · 收到 " +
                summary(b).count +
                "/" +
                b.entries.length
              : "按游戏格位选批，等强化后看满跳、连跳与出售建议"}
          </p>
          <strong className="ml-auto">
            {b ? "建议出售 " + summary(b).sell + " 枚" : "全仓选批"}
          </strong>
          <ArrowRight />
        </button>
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
                    "查看下一档，合格符文跟踪到 +15",
                    "逐件核对未通过筛选的装备",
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
  const [wake, setWake] = useState(() => {
    try {
      return localStorage.getItem("autosw.wake") !== "off";
    } catch {
      return true;
    }
  });
  const [arrival, setArrival] = useState(0);
  const previous = useRef<{ id: string; review: Report["review"] } | null>(
    null,
  );
  const started = useRef(Date.now());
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
        go(7);
        setArrival(0);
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
      const updated = await refresh(id);
      if (updated && changed) go(7);
      tell(changed ? "导入完成，已更新仓库" : "已跳过重复、较旧或无关的数据");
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
    // One live upgrade may produce both a native event and the batch
    // plugin file. Coalesce bursts without delaying a continuous stream.
    let timer: number | undefined;
    let dirty = false;
    let updating = false;
    let alive = true;
    function schedule() {
      dirty = true;
      if (!alive || timer !== undefined || updating) return;
      timer = window.setTimeout(async () => {
        timer = undefined;
        dirty = false;
        updating = true;
        const ok = await refresh();
        updating = false;
        if (alive && ok) tell("已读取新的 SWEX 仓库数据");
        if (dirty) schedule();
      }, 160);
    }
    const un = [
      listen("refresh", schedule),
      listen<string>("import-error", (e) => fail(e.payload)),
      getCurrentWebview().onDragDropEvent((e) => {
        if (e.payload.type === "drop") void load(e.payload.paths[0]);
      }),
    ];
    void refresh();
    return () => {
      alive = false;
      window.clearTimeout(timer);
      un.forEach((p) => p.then((f) => f()));
    };
  }, []);
  useLayoutEffect(() => {
    const prev = previous.current;
    if (!report) return;
    previous.current = { id: account, review: report.review };
    const latest = report.review.sessions[0];
    if (
      !prev ||
      prev.id !== account ||
      report.review.file_ms < started.current ||
      !arrived(prev.review.sessions[0], latest)
    )
      return;
    setArrival(latest.number);
    // Preserve a rules draft when a background event arrives.
    if (page === 5) {
      tell("强化结果已收齐，规则草稿仍保留");
      return;
    }
    if (wake || page === 7) go(7);
    if (wake) void invoke("focus_results").catch((e) => fail(String(e)));
  }, [account, report, wake, page]);
  const batch = report?.review.sessions[0];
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
        {[7, 10, 8, 9, 0, 1, 2, 3, 4, 5, 6].map((i) => {
          const name = pages[i];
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
              {i === 7 && report?.review.sessions[0]?.open && (
                <span className="ml-auto text-xs">等待中</span>
              )}
            </button>
          );
        })}
        <button className="mt-auto" onClick={() => manage(!folders)}>
          <FolderSync />
          {state?.[2] ? "目录监听中" : state?.[1] ? "目录不可用" : "未开启监控"}
        </button>
        <footer>本地存储　·　v{appVersion}</footer>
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
          {(error ||
            (notice &&
              (page !== 7 || notice !== "已读取新的 SWEX 仓库数据"))) && (
            <div className={"alert " + (error ? "error" : "")}>
              <span>{error || notice}</span>
              {!error && page !== 7 && batch && (
                <button className="toolbar" onClick={() => go(7)}>
                  复评第 {batch.number} 批 · {summary(batch).count}/
                  {batch.entries.length} · 建议出售 {summary(batch).sell} 枚{" "}
                  <ArrowRight />
                </button>
              )}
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
              account={account}
              revision={report.review.revision}
              current={report.config}
              defaults={state[3]}
              cuts={state[4]}
              items={report.items}
              apply={(c) => refresh(account, c)}
            />
          ) : page === 7 ? (
            <ReviewPage
              key={account}
              account={account}
              r={report}
              monitoring={state[2]}
              folder={state[1]}
              chooseFolder={() => folder()}
              refresh={() => refresh()}
              rules={() => go(5)}
              wake={wake}
              arrival={arrival}
              changeWake={(value) => {
                setWake(value);
                try {
                  localStorage.setItem("autosw.wake", value ? "on" : "off");
                } catch {
                  /* Memory only. */
                }
              }}
            />
          ) : [8, 9, 10].includes(page) ? (
            <RtaPage
              page={page}
              go={go}
              key={account}
              account={account}
              report={report}
              refresh={() => refresh()}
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
              account={account}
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
