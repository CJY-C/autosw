import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Eye, Square } from "lucide-react";
import { Button } from "./button";
import { Batch, Config, Row, title, desc, fmt } from "./types";
import { rollSummary } from "./rolls";
import { badge } from "./list";

type Status = {
  account: string;
  running: boolean;
  paused: boolean;
  message: string;
  mode: string;
  reading: unknown;
  review_quote?: { count: number; goal: number; cost: number } | null;
  stage: string;
};
type Identified = { row: Row; provisional: boolean };
type Props = {
  account: string;
  revision: number;
  c: Config;
  batch?: Batch;
  seen: Row[];
  record: (f: (s: Row[]) => Row[]) => void;
  refresh: () => Promise<boolean>;
};

export function Inspect({
  account,
  revision,
  c,
  batch,
  seen,
  record,
  refresh,
}: Props) {
  const [running, setRunning] = useState(false);
  const [status, update] = useState<Status>();
  const [error, fail] = useState("");
  const [lookup, show] = useState<Identified>();
  const [note, tell] = useState("");
  const stop = () => invoke("auto_control", { op: "stop_inspect" });
  async function start() {
    fail("");
    tell("");
    update(undefined);
    show(undefined);
    try {
      await invoke("auto_start", {
        request: {
          account,
          ids: [],
          budget: 0,
          floor: 0,
          advanced: false,
          exact: false,
          mode: "Inspect",
          debug: false,
        },
      });
      setRunning(true);
    } catch (e) {
      fail(String(e));
    }
  }
  useEffect(() => {
    if (!running) return;
    let alive = true;
    let timer: number;
    async function check() {
      try {
        const next = await invoke<Status>("auto_status");
        if (!alive) return;
        if (next.mode !== "Inspect" || next.account !== account) {
          setRunning(false);
          return;
        }
        update(next);
        if (!next.running) {
          setRunning(false);
          return;
        }
        timer = window.setTimeout(check, 350);
      } catch (e) {
        if (alive) {
          fail(String(e));
          setRunning(false);
        }
      }
    }
    void check();
    return () => {
      alive = false;
      window.clearTimeout(timer);
      void stop().catch(() => undefined);
    };
  }, [running, account]);
  // Avoid repeating a lookup per frame. A new event revision triggers a fresh match.
  const reading =
    running && status?.reading && !status.paused
      ? JSON.stringify(status.reading)
      : "";
  const result = status?.stage === "批量结果";
  useEffect(() => {
    let alive = true;
    tell("");
    show(undefined);
    if (!reading) return;
    void invoke<Identified>("identify_review", {
      account,
      revision,
      reading: JSON.parse(reading),
    })
      .then(async (hit) => {
        if (!alive) return;
        show(hit);
        const g = hit.row;
        if (
          result &&
          batch?.entries.some(
            (e) =>
              e.id === g.id &&
              !e.sold &&
              (e.after?.level === g.level || batch.goal === g.level),
          )
        ) {
          record((rows) =>
            rows.some((s) => s.id === g.id) ? rows : [...rows, g],
          );
        }
        if (hit.provisional && batch?.open && batch.goal === g.level) {
          const changed = await invoke<boolean>("record_screen", {
            account,
            revision,
            number: batch.number,
            reading: JSON.parse(reading),
          });
          if (changed && alive) await refresh();
        }
      })
      .catch((e) => {
        if (alive) tell(String(e));
      });
    return () => {
      alive = false;
    };
  }, [reading, result, revision, account, batch?.number, record]);
  const quote = running && !status?.paused ? status?.review_quote : null;
  const remaining = batch?.entries.filter(
    (e) => !e.sold && (!e.after || e.after.level < (batch.goal ?? 0)),
  ).length;
  const mismatch =
    quote &&
    batch?.open &&
    (quote.count !== remaining || quote.goal !== batch.goal);
  const estimated =
    lookup?.provisional ||
    batch?.entries.some((e) => e.screen && e.id === lookup?.row.id);
  return (
    <div className="inspection">
      <div className="toolbar">
        {running ? (
          <Button
            variant="outline"
            onClick={() => void stop().catch((e) => fail(String(e)))}
          >
            <Square /> 停止读屏
          </Button>
        ) : (
          <Button variant="outline" onClick={start}>
            <Eye /> 读屏跟批
          </Button>
        )}
        <p className="mr-auto">
          {error ||
            note ||
            (status?.paused && running ? "当前暂停" : status?.message) ||
            "可直接读取游戏详情 · F12 停止"}
        </p>
        {batch && seen.length > 0 && (
          <Button variant="ghost" onClick={() => record(() => [])}>
            清空读取顺序 {seen.length}/{batch.entries.length}
          </Button>
        )}
        <details>
          <summary>读屏说明</summary>
          <p>
            需安装 Windows 简体中文
            OCR。开启后切回游戏，在符文详情、强化窗口或批量结果逐格停留。切到助手自动暂停，回到游戏继续。窗口移动、F12
            或 30 分钟后停止，不发送输入或保存截图。
          </p>
          <p>
            校准整批时，从结果第 1
            格起按行依次打开。只记录两帧一致、匹配唯一的本批下一档属性。估算可接续下档，保存在本地复评记录，整仓数据以
            SWEX 为准。
          </p>
        </details>
      </div>
      {mismatch && batch && (
        <p role="alert" className="caution">
          游戏数量或档位不符，请先核对。助手还在等 {remaining} 枚升到 +
          {batch.goal}。
        </p>
      )}
      {!!seen.length && (
        <p className="wide-only">
          按首次识别排序　{seen.map((g) => g.id.split("-").at(-1)).join(" → ")}
        </p>
      )}
      {lookup && (
        <>
          <div className="toolbar mt-2">
            <b>{estimated ? "屏读估算" : "匹配当前仓库"}</b>
            {badge(lookup.row.action)}
            <b>
              {title(lookup.row)} +{lookup.row.level}
            </b>
            {lookup.row.id}　{fmt(lookup.row.score)} 分　
            {rollSummary(lookup.row, c)}
          </div>
          <p>
            <span className="wide-only">{desc(lookup.row, c)}　</span>
            {lookup.row.reasons.join("、")}
          </p>
        </>
      )}
    </div>
  );
}
