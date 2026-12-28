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
};

export function Inspect({ account, revision, c, batch, seen, record }: Props) {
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
      .then((hit) => {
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
      })
      .catch((e) => {
        if (alive) tell(String(e));
      });
    return () => {
      alive = false;
    };
  }, [reading, result, revision, account, batch, record]);
  return (
    <div className="inspection">
      <div className="toolbar">
        {running ? (
          <Button
            variant="outline"
            onClick={() => void stop().catch((e) => fail(String(e)))}
          >
            <Square /> 结束只读
          </Button>
        ) : (
          <Button variant="outline" onClick={start}>
            <Eye /> 只读核对 · 试验
          </Button>
        )}
        <p className="mr-auto">
          {error ||
            note ||
            (status?.paused && running ? "当前暂停" : status?.message) ||
            "5 秒内切到游戏前台 · 简中 3∶2 · F12 停止"}
        </p>
        {batch && seen.length > 0 && (
          <Button variant="ghost" onClick={() => record(() => [])}>
            清空读取顺序 {seen.length}/{batch.entries.length}
          </Button>
        )}
        <details>
          <summary>核对方法</summary>
          <p>
            需安装 Windows 简体中文
            OCR。开启后切回游戏，停在符文详情、强化窗口或批量结果。窗口移动、失焦或
            30 分钟后会结束。不会发送输入或保存截图。
          </p>
          <p>
            校准整批时，从结果第 1
            格起按行依次打开，停到读数稳定，自上而下读完。只记录本批首次识别的各枚顺序。同属性重复或缺项时请手动核对。未同步的单档结果为临时估算，不写入库存。
          </p>
        </details>
      </div>
      {!!seen.length && (
        <p>
          按首次识别排序　{seen.map((g) => g.id.split("-").at(-1)).join(" → ")}
        </p>
      )}
      {lookup && (
        <>
          <div className="toolbar mt-2">
            <b>{lookup.provisional ? "临时估算 · 需等导出" : "匹配当前仓库"}</b>
            {badge(lookup.row.action)}
            <b>
              {title(lookup.row)} +{lookup.row.level}
            </b>
            {lookup.row.id}　{fmt(lookup.row.score)} 分　
            {rollSummary(lookup.row, c)}
          </div>
          <p>
            {desc(lookup.row, c)}　{lookup.row.reasons.join("、")}
          </p>
        </>
      )}
    </div>
  );
}
