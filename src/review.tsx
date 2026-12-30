import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Minimize2, Maximize2 } from "lucide-react";
import { Inspect } from "./inspect";
import { Button } from "./button";
import { Report } from "./types";
import { summary } from "./batch";
import { Buyback } from "./review/buyback";
import { Results } from "./review/results";
import { Warehouse } from "./review/warehouse";
import { SyncPanel } from "./review/sync";
import "./review.css";

type Props = {
  account: string;
  r: Report;
  monitoring: boolean;
  arrival: number;
  wake: boolean;
  changeWake: (value: boolean) => void;
  folder: string | null;
  refresh: () => Promise<boolean>;
  rules: () => void;
  chooseFolder: () => void;
};

export function ReviewPage({
  r,
  account,
  monitoring,
  arrival,
  wake,
  changeWake,
  folder,
  refresh,
  rules,
  chooseFolder,
}: Props) {
  const batches = r.review.sessions;
  const latest = batches[0];
  const [results, setResults] = useState(
    !!latest?.open || (!!arrival && arrival === latest?.number),
  );
  const [receipts, sales] = useState(false);
  const [history, choose] = useState(0);
  const [busy, lock] = useState(false);
  const [error, fail] = useState("");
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
  async function toggleSize() {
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
    if (latest && (latest.open || arrival === latest.number)) {
      sales(false);
      setResults(true);
      choose(0);
      document.querySelector("main")?.scrollTo(0, 0);
    }
  }, [latest?.number, arrival]);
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
        {compact ? <b className="compact-title">复评</b> : null}
        <div className="switch-review">
          <button
            className={!receipts && !results ? "active" : ""}
            onClick={() => {
              sales(false);
              setResults(false);
            }}
          >
            符文仓库
          </button>
          <button
            className={!receipts && results ? "active" : ""}
            onClick={() => {
              sales(false);
              setResults(true);
            }}
          >
            强化结果
            {latest?.open &&
              " " + summary(latest).count + "/" + latest.entries.length}
          </button>
          <button
            className={receipts ? "active" : ""}
            onClick={() => sales(true)}
          >
            回购
          </button>
        </div>
        {!receipts && results && !!latest && (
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
            筛选规则
          </Button>
        )}
        <label className="wake-setting ml-auto">
          <input
            type="checkbox"
            checked={wake}
            onChange={(e) => changeWake(e.target.checked)}
          />{" "}
          收齐时聚焦
        </label>
        <Button variant="outline" onClick={toggleSize}>
          {compact ? (
            <>
              <Maximize2 /> 恢复窗口
            </>
          ) : (
            <>
              <Minimize2 /> 小窗
            </>
          )}
        </Button>
      </div>
      {error && (
        <div role="alert" className="alert error">
          {error}
        </div>
      )}
      {r.tracking?.error && (
        <div className="alert error">RTA 目标暂停 · {r.tracking.error}</div>
      )}
      <SyncPanel
        account={account}
        folder={folder}
        monitoring={monitoring}
        batch={latest}
        live={r.review.live}
        choose={chooseFolder}
      >
        <Inspect
          c={r.config}
          revision={r.review.revision}
          account={account}
          refresh={refresh}
          batch={latest}
        />
      </SyncPanel>
      {receipts && (
        <Buyback
          r={r}
          busy={busy}
          release={(id) =>
            run(() =>
              invoke("release_buyback", {
                account,
                id,
                revision: r.review.revision,
              }),
            )
          }
        />
      )}
      <div hidden={receipts || !results}>
        {selected ? (
          <Results
            account={account}
            key={selected.number}
            batch={selected}
            roster={r.roster}
            c={r.config}
            latest={selected === latest}
            busy={busy}
            selectBatch={() => {
              setResults(false);
              document.querySelector("main")?.scrollTo(0, 0);
            }}
            advance={(picks) =>
              run(() =>
                invoke("advance_review", {
                  account,
                  number: selected.number,
                  revision: r.review.revision,
                  picks,
                }),
              )
            }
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
              在游戏里批量强化后，SWEX
              会把结果送到这里。也可以先在符文仓库选批。
            </p>
            {!compact && (
              <Button onClick={() => setResults(false)}>符文仓库</Button>
            )}
          </section>
        )}
      </div>
      <div hidden={receipts || results}>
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
    </div>
  );
}
