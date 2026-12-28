import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Pin, PinOff } from "lucide-react";
import { Inspect } from "./inspect";
import { Button } from "./button";
import { Report, Row } from "./types";
import { summary } from "./batch";
import { Results } from "./review/results";
import { Warehouse } from "./review/warehouse";
import { SyncPanel } from "./review/sync";
import "./review.css";

type Props = {
  account: string;
  r: Report;
  monitoring: boolean;
  folder: string | null;
  refresh: () => Promise<boolean>;
  rules: () => void;
  chooseFolder: () => void;
};

export function ReviewPage({
  r,
  account,
  monitoring,
  folder,
  refresh,
  rules,
  chooseFolder,
}: Props) {
  const batches = r.review.sessions;
  const latest = batches[0];
  const [results, setResults] = useState(!!latest);
  const [history, choose] = useState(0);
  const [seen, record] = useState<Row[]>([]);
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
      document.querySelector("main")?.scrollTo(0, 0);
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
        {compact ? <b className="compact-title">复评</b> : null}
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
        <Button className="ml-auto" variant="outline" onClick={pin}>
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
      </div>
      {error && (
        <div role="alert" className="alert error">
          {error}
        </div>
      )}
      <SyncPanel
        account={account}
        folder={folder}
        monitoring={monitoring}
        batch={latest}
        live={r.review.live}
        choose={chooseFolder}
      />
      <Inspect
        c={r.config}
        revision={r.review.revision}
        account={account}
        seen={seen}
        record={record}
        refresh={refresh}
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
    </div>
  );
}
