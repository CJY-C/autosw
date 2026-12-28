import { useEffect, useState, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FolderSync, FileDown, Pin, PinOff } from "lucide-react";
import { Inspect } from "./inspect";
import { Button } from "./button";
import { Report, Row } from "./types";
import { summary } from "./batch";
import { Results } from "./review/results";
import { Warehouse } from "./review/warehouse";
import "./review.css";

type Props = {
  account: string;
  r: Report;
  monitoring: boolean;
  folder: string | null;
  refresh: () => Promise<boolean>;
  rules: () => void;
};

export function ReviewPage({
  r,
  account,
  monitoring,
  folder,
  refresh,
  rules,
}: Props) {
  const setup = useRef<HTMLDetailsElement>(null);
  const batches = r.review.sessions;
  const latest = batches[0];
  const [results, setResults] = useState(!!latest);
  const [history, choose] = useState(0);
  const [seen, record] = useState<Row[]>([]);
  const [busy, lock] = useState(false);
  const [error, fail] = useState("");
  const [installed, setInstalled] = useState(false);
  const [compact, setCompact] = useState(false);
  useEffect(() => {
    if (!compact) return;
    document.documentElement.classList.add("compact-review");
    const leave = (e: KeyboardEvent) => {
      if (e.key === "Escape") setCompact(false);
    };
    window.addEventListener("keydown", leave);
    return () => {
      document.documentElement.classList.remove("compact-review");
      window.removeEventListener("keydown", leave);
      void invoke("review_compact", { enabled: false }).catch((e) =>
        fail(String(e)),
      );
    };
  }, [compact]);
  async function pin() {
    if (compact) {
      setCompact(false);
      return;
    }
    try {
      await invoke("review_compact", { enabled: true });
      setCompact(true);
      document.querySelector("main")?.scrollTo(0, 0);
    } catch (e) {
      await invoke("review_compact", { enabled: false }).catch(() => undefined);
      fail(String(e));
    }
  }
  const selected = batches.find((x) => x.number === history) ?? latest;
  useEffect(() => {
    if (latest) {
      setResults(true);
      record([]);
      choose(0);
    }
  }, [latest?.number]);
  async function run(job: () => Promise<unknown>, update = true) {
    if (busy) return;
    lock(true);
    fail("");
    try {
      await job();
      if (update) await refresh();
    } catch (e) {
      fail(String(e));
    } finally {
      lock(false);
    }
  }
  return (
    <div className="review">
      <div className="toolbar mb-4 review-navigation">
        {compact ? (
          <b>批量复评 · {account}</b>
        ) : (
          <div className="switch-review">
            <button
              className={!results ? "active" : ""}
              onClick={() => setResults(false)}
            >
              全仓选批
            </button>
            <button
              className={results ? "active" : ""}
              onClick={() => setResults(true)}
            >
              强化结果
              {latest?.open &&
                " " + summary(latest).count + "/" + latest.entries.length}
            </button>
          </div>
        )}
        {results && !!latest && (
          <select
            value={selected.number}
            aria-label="选择批次"
            onChange={(e) => choose(+e.target.value)}
          >
            {batches.map((b, i) => (
              <option key={b.number} value={b.number}>
                {i || compact ? "" : "最新 · "}第 {b.number} 批 ·{" "}
                {b.entries.length} 枚
              </option>
            ))}
          </select>
        )}
        {!compact && (
          <Button variant="ghost" onClick={rules}>
            调整止损线
          </Button>
        )}
        {results && (
          <Button variant="outline" onClick={pin}>
            {compact ? (
              <>
                <PinOff /> 恢复窗口
              </>
            ) : (
              <>
                <Pin /> 精简置顶
              </>
            )}
          </Button>
        )}
        <button
          className={"watch-state ml-auto " + (monitoring ? "on" : "")}
          disabled={compact}
          title="查看 SWEX 接入说明"
          onClick={() => {
            if (setup.current) {
              setup.current.open = true;
              setup.current.scrollIntoView({ block: "nearest" });
            }
          }}
        >
          <FolderSync />
          {monitoring
            ? "监控中 · 增量 " + r.review.live + " 枚"
            : "未监控 · 可手动导入"}
          {!compact && <u>接入说明</u>}
        </button>
      </div>
      {error && (
        <div role="alert" className="alert error">
          {error}
        </div>
      )}
      <Inspect
        c={r.config}
        revision={r.review.revision}
        account={account}
        seen={seen}
        record={record}
        batch={latest}
      />
      <div hidden={!results}>
        {selected ? (
          <Results
            account={account}
            key={selected.number}
            batch={selected}
            seen={selected === latest ? seen : []}
            c={r.config}
            latest={selected === latest}
            busy={busy}
            stop={() =>
              run(() =>
                invoke("stop_review", { account, number: selected.number }),
              )
            }
          />
        ) : (
          <section className="text-center !py-12">
            <h2>等待第一次强化</h2>
            <p className="my-3">
              可先在全仓选批，或直接导入强化后的同账号完整档案。
            </p>
            {!compact && (
              <Button onClick={() => setResults(false)}>全仓选批</Button>
            )}
          </section>
        )}
      </div>
      <div hidden={results}>
        <Warehouse
          account={account}
          r={r}
          open={!!latest?.open}
          busy={busy}
          plan={(goal, picks) =>
            run(() =>
              invoke("plan_review", {
                account,
                revision: r.review.revision,
                goal,
                picks,
              }),
            )
          }
        />
      </div>
      <section className="review-setup">
        <details ref={setup} open={!monitoring || undefined}>
          <summary>接入 SWEX 实时结果与手动复评</summary>
          <p className="break-all mt-2">当前监控目录　{folder ?? "未选择"}</p>
          <p>
            1. 在右上角选择 SWEX 输出目录，先导入完整账号 JSON。监控包含其 live
            子目录。
          </p>
          <p>
            2. 可启用 SWEX 的 LiveSync 读取单枚强化。批量可尝试将下方插件保存至
            SWEX 输出目录的 plugins 文件夹，重启 SWEX 并在插件设置启用
            AutoSWReview。
          </p>
          <p>
            3.
            在全仓勾选后点「等待结果」，按相同顺序在游戏里选择强化。目录收到带副属性的数据才会自动刷新。若一直未收到，重新导出整仓
            JSON 即可按 ID 对比。
          </p>
          <p>
            导入的整仓差异可能包含多次操作。请在游戏里选择相同排序，核对同值次序。游戏分数与这里的综合得分算法不同。
          </p>
          <div className="toolbar mt-3">
            <Button
              variant="outline"
              disabled={busy}
              onClick={() =>
                run(async () => {
                  setInstalled(await invoke<boolean>("save_review_plugin"));
                }, false)
              }
            >
              <FileDown /> 保存 AutoSWReview.js
            </Button>
            {installed && <p>已保存，请重启 SWEX 并启用插件。</p>}
          </div>
        </details>
      </section>
    </div>
  );
}
