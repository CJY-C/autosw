import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Eye, ScanSearch, Play, Square, Pause, Trash2 } from "lucide-react";
import { Button } from "./button";
import { Report, Row, stamp, desc, title, label } from "./types";
export function eligible(g: Row) {
  return (
    g.kind === "符文" &&
    g.action === "强化" &&
    g.level < 12 &&
    g.stars === 6 &&
    g.subs.every((s) => !s.converted && !s.grind)
  );
}
type Status = {
  running: boolean;
  paused: boolean;
  account: string;
  mode: string;
  message: string;
  stage: string;
  preview: string;
  spent: number;
  estimates: { id: string; target: number; cost: number }[];
  initial: number | null;
  done: string[];
  logs: string[];
  current?: string;
  ready: boolean;
  diagnostics: string;
};
type Attempt = {
  id: string;
  time: number;
  before: number;
  target: number;
  cost: number;
  verdict: string;
  reconciliation: string;
  observed: Row | null;
};
export function Automation({
  account,
  r,
  queue,
  change,
  choose,
}: {
  account: string;
  r: Report;
  queue: string[];
  change: (q: string[]) => void;
  choose: () => void;
}) {
  const [budget, setBudget] = useState(""),
    [floor, setFloor] = useState("1000000"),
    [filter, search] = useState("keep"),
    [automatic, setAutomatic] = useState(false),
    [debug, save] = useState(false),
    [confirmed, confirm] = useState(false),
    [status, update] = useState<Status>(),
    [history, list] = useState<Attempt[]>([]),
    [error, fail] = useState(""),
    [pending, wait] = useState(false);
  const advanced = filter === "stats";
  const exact = filter === "exact";
  const running = status?.running || pending;
  const ours = status?.account === account;
  const selected = queue.map((id) => r.items.find((g) => g.id === id));
  const valid =
    !!queue.length &&
    queue.length <= 3 &&
    selected.every((g) => g && eligible(g)) &&
    Number.isSafeInteger(+budget) &&
    +budget > 0 &&
    +budget <= 9999999999 &&
    floor !== "" &&
    Number.isSafeInteger(+floor) &&
    +floor >= 0 &&
    +floor <= 9999999999;
  useEffect(() => {
    let alive = true;
    let timer: number;
    async function poll() {
      try {
        const s = await invoke<Status>("auto_status");
        if (alive) update(s);
      } catch (e) {
        if (alive) fail(String(e));
      }
      if (alive) timer = window.setTimeout(poll, 700);
    }
    void poll();
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, []);
  useEffect(() => {
    if (!running)
      invoke<Attempt[]>("auto_history", { account })
        .then(list)
        .catch((e) => fail(String(e)));
  }, [account, r, running]);
  useEffect(() => {
    confirm(false);
  }, [r, queue]);
  async function start(mode: string) {
    wait(true);
    fail("");
    confirm(false);
    try {
      await invoke("auto_start", {
        request: {
          account,
          ids: queue,
          budget: Number(budget) || 0,
          floor: Number(floor) || 0,
          advanced,
          exact,
          mode,
          debug,
        },
      });
      update(await invoke("auto_status"));
    } catch (e) {
      fail(String(e));
    } finally {
      wait(false);
    }
  }
  function control(op: string) {
    invoke("auto_control", { op }).catch((e) => fail(String(e)));
  }
  return (
    <>
      <section>
        <div className="toolbar">
          <h2 className="mr-auto">符文强化 · 实验功能</h2>
          <Button disabled={running} variant="outline" onClick={choose}>
            从强化建议勾选
          </Button>
        </div>
        <p className="my-3">
          仅支持 Windows 简中 3:2 窗口。请先导入本次登录的 SWEX
          文件，打开游戏「符文管理」。每枚只强化到下一个 +3 / +6 / +9 / +12
          档位。
        </p>
        {!queue.length && (
          <p className="bg-[#f5f7f6] p-4 my-4">
            尚未添加符文。勾选 1 至 3 枚未研磨的强化候选，再点击「加入自动化」。
          </p>
        )}
        {selected.map((g, i) => (
          <div key={queue[i]} className="task">
            <div className="mr-auto">
              <b>
                {g
                  ? title(g) +
                    "  +" +
                    g.level +
                    (g.target ? " → +" + g.target : " · " + g.action)
                  : "已不在快照中"}
                　{queue[i]}
              </b>
              <small>
                {g &&
                  [label(r.config, g.main) + " " + g.value, desc(g, r.config)]
                    .filter(Boolean)
                    .join("　·　")}
              </small>
              {ours &&
                status?.estimates
                  ?.filter((e) => e.id === queue[i])
                  .map((e) => (
                    <small key={e.id}>
                      演练报价　+{e.target}　{e.cost.toLocaleString()} 蓝水
                    </small>
                  ))}
            </div>
            {ours && status?.done.includes(queue[i])
              ? "已核验"
              : ours && status?.current === queue[i]
                ? "当前目标"
                : ""}
            <Button
              disabled={running}
              variant="ghost"
              onClick={() => {
                change(queue.filter((id) => id !== queue[i]));
                confirm(false);
              }}
            >
              <Trash2 />
              移除
            </Button>
          </div>
        ))}
        <div className="toolbar my-4">
          <label>
            蓝水总预算　
            <input
              disabled={running}
              style={{ width: 155 }}
              type="number"
              min="1"
              max="9999999999"
              placeholder="必填"
              value={budget}
              onChange={(e) => {
                setBudget(e.target.value);
                confirm(false);
              }}
            />
          </label>
          <label>
            最低保留蓝水　
            <input
              type="number"
              disabled={running}
              value={floor}
              min={0}
              style={{ width: 154 }}
              onChange={(e) => {
                setFloor(e.target.value);
                confirm(false);
              }}
            />
          </label>
        </div>
        <div className="toolbar my-4">
          <label>
            定位方式　
            <select
              disabled={running}
              value={filter}
              onChange={(e) => {
                search(e.target.value);
                confirm(false);
              }}
            >
              <option value="keep">保留游戏当前筛选</option>
              <option value="stats">自动勾选副属性类型</option>
              <option value="exact">精确定位（重设筛选和数值）</option>
            </select>
          </label>
          <label>
            <input
              disabled={running}
              type="checkbox"
              checked={debug}
              onChange={(e) => save(e.target.checked)}
            />{" "}
            本机保存前 20 帧和识别文字（可能含聊天）
          </label>
        </div>
        <p className="mb-3">
          {exact
            ? "逐枚选择套装、位置、主属性，再把副属性搜索上下限设为实际值。会输入数字并保留最后一组条件。请关闭多选套装、选项除外和包含前缀。"
            : advanced
              ? "演练和正式运行都会覆盖原有副属性筛选，按每枚的副属性类型勾选。套装、位置和主属性需覆盖全队。"
              : "保留游戏现有筛选。可用副属性详细搜索把数值上下限设成同一值，缩小范围。"}{" "}
          仅使用蓝水，不使用红水晶。
        </p>
        <div className="alert error">
          自动操作存在 Steam
          账号受限风险。演练会移动鼠标、翻页和选择档位，正式运行会消耗蓝水。倒计时
          5 秒内切回游戏，运行中勿操作。
        </div>
        <div className="my-4 grid gap-2">
          <label>
            <input
              type="checkbox"
              disabled={running}
              checked={automatic}
              onChange={(e) => {
                setAutomatic(e.target.checked);
                confirm(false);
              }}
            />{" "}
            一次启动，整批演练通过后立即自动强化
          </label>
          {(automatic || (ours && status?.ready)) && !running && (
            <label>
              <input
                type="checkbox"
                disabled={!valid}
                checked={confirmed}
                onChange={(e) => confirm(e.target.checked)}
              />{" "}
              已核对账号和目标，允许本批消耗最多 {(+budget).toLocaleString()}{" "}
              蓝水，至少保留 {(+floor).toLocaleString()}。
              {automatic ? "全程不再询问。" : "演练有效期 15 分钟。"}
            </label>
          )}
        </div>
        <div className="toolbar">
          <Button
            disabled={running}
            variant="outline"
            onClick={() => start("Preview")}
          >
            <Eye />
            只读预览
          </Button>
          <Button
            disabled={running || !valid}
            onClick={() => start("Rehearse")}
          >
            <ScanSearch />
            全队演练
          </Button>
          <Button
            disabled={
              running ||
              !valid ||
              !confirmed ||
              (!automatic && (!ours || !status?.ready))
            }
            onClick={() => start(automatic ? "Auto" : "Run")}
          >
            <Play />
            {automatic ? "演练并自动强化" : "启动自动强化"}
          </Button>
          <Button
            variant="outline"
            disabled={!running}
            onClick={() => control(status?.paused ? "resume" : "pause")}
          >
            <Pause />
            F8 暂停 / 继续
          </Button>
          <Button
            className="bg-red-700 hover:bg-red-800"
            disabled={!running}
            onClick={() => control("stop")}
          >
            <Square />
            F12 急停
          </Button>
        </div>
        {error && <div className="alert error mt-4">{error}</div>}
      </section>
      <section>
        <div className="toolbar">
          <h2 className="mr-auto">
            {status?.paused
              ? "已暂停"
              : running
                ? status?.mode === "Auto"
                  ? "自动扣费前演练中"
                  : status?.mode === "Run"
                    ? "自动强化中"
                    : "运行中"
                : "会话状态"}
          </h2>
          <b>
            {ours ? status?.done.length : 0} / {queue.length}　
            {status?.mode === "Run" ? "已预留" : "预计费用"}{" "}
            {(ours ? status?.spent : 0)?.toLocaleString()}
          </b>
        </div>
        <p className="my-3">
          {ours
            ? status?.message
            : running
              ? "其他账号正在运行，请勿操作"
              : "等待绑定游戏窗口"}
          　{ours && status?.stage}
        </p>
        {ours && status && status.initial != null && (
          <div className="summary rounded-xl mb-4">
            <div>
              开始蓝水<b className="block">{status.initial.toLocaleString()}</b>
            </div>
            <div>
              预计剩余
              <b className="block">
                {(status.initial - status.spent).toLocaleString()}
              </b>
            </div>
            <div>
              本批剩余额度
              <b className="block">
                {Math.max(
                  0,
                  Math.min(+budget, status.initial - +floor) - status.spent,
                ).toLocaleString()}
              </b>
            </div>
          </div>
        )}
        {ours && status?.preview && (
          <div className="grid grid-cols-2 gap-4">
            <img
              className="w-full rounded-lg"
              alt="游戏窗口最近画面"
              src={status.preview}
            />
            <div className="overflow-auto max-h-80 break-words">
              <small>{status.diagnostics}</small>
              {status.logs.map((l, i) => (
                <p className="mt-2" key={i}>
                  {stamp(+l.slice(0, 10))}
                  {l.slice(10)}
                </p>
              ))}
            </div>
          </div>
        )}
      </section>
      <section>
        <h2>扣费与快照核对</h2>
        <p>
          运行后重新导出 SWEX
          文件。未核对的符文禁止重复提交。重新启动程序不会续跑。
        </p>
        {history.map((a) => (
          <details key={a.time + a.id}>
            <summary>
              {stamp(a.time)}　{a.id}　+{a.before} → +{a.target}　
              {a.cost.toLocaleString()} 蓝水　{a.reconciliation || "待核对"}
            </summary>
            <p>{a.verdict}</p>
            {a.observed && <p>{desc(a.observed, r.config)}</p>}
          </details>
        ))}
      </section>
    </>
  );
}
