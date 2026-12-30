import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "./button";
import { Config, label, roleNames, roles } from "./types";

type Totals = Record<
  "upgrade" | "finish" | "keep" | "sell" | "check" | "excluded",
  number
>;
type Preview = { revision: number; basic: Totals; high: Totals };

export function RuneStandard({
  account,
  revision,
  c,
  defaults,
  update,
}: {
  account: string;
  revision: number;
  c: Config;
  defaults: Config;
  update: () => void;
}) {
  const h = c.high_standard;
  const [busy, setBusy] = useState(false);
  const [result, show] = useState<{
    draft: Config;
    data?: Preview;
    error?: string;
  }>();
  const preview = result?.draft === c ? result : undefined;
  async function compare() {
    setBusy(true);
    try {
      const data = await invoke<Preview>("preview_rules", {
        account,
        config: c,
      });
      show({ draft: c, data });
    } catch (e) {
      show({ draft: c, error: String(e) });
    } finally {
      setBusy(false);
    }
  }
  const input = (
    name: string,
    n: number,
    change: (v: number) => void,
    max = 100,
  ) => (
    <input
      type="number"
      min={1}
      max={max}
      step={1}
      required
      aria-label={name}
      value={n || ""}
      onChange={(e) => {
        change(+e.target.value);
        update();
      }}
    />
  );
  return (
    <section className="rune-standard">
      <div className="toolbar">
        <h2 className="mr-auto">符文筛选</h2>
        <Button
          variant="ghost"
          type="button"
          onClick={() => {
            c.high_standard = structuredClone(defaults.high_standard);
            update();
          }}
        >
          重置高标准
        </Button>
        <Button
          type="button"
          variant="outline"
          disabled={busy}
          onClick={compare}
        >
          {busy ? "计算中…" : "预览全仓"}
        </Button>
      </div>
      <div className="toolbar my-2">
        <label className="font-semibold">
          <input
            type="checkbox"
            checked={h.enabled}
            onChange={(e) => {
              h.enabled = e.target.checked;
              update();
            }}
          />{" "}
          启用高标准
        </label>
        <p>+12 决定是否升满。+15 达标保留，不达标建议出售。</p>
      </div>
      {preview?.error && (
        <p role="alert" className="alert error">
          {preview.error}
        </p>
      )}
      {preview?.data &&
        (preview.data.revision === revision ? (
          <div className="standard-preview">
            <table aria-label="全仓符文预览">
              <thead>
                <tr>
                  {[
                    "规则",
                    "强化至 +3～12",
                    "升 +15",
                    "+15 保留",
                    "出售",
                    "复核",
                    "排除",
                  ].map((k) => (
                    <th key={k}>{k}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {[preview.data.basic, preview.data.high].map((v, i) => (
                  <tr
                    key={i}
                    className={
                      !!i === h.enabled ? "font-semibold text-emerald-900" : ""
                    }
                  >
                    <td>{i ? "高标准" : "基础评分"}</td>
                    <td>{v.upgrade}</td>
                    <td>{v.finish}</td>
                    <td>{v.keep}</td>
                    <td>{v.sell}</td>
                    <td>{v.check}</td>
                    <td>{v.excluded}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            <small>
              按当前编辑值计算，已排除保护、标记和忽略项。预览不会保存规则。
            </small>
          </div>
        ) : (
          <p>仓库有更新，请重新预览。</p>
        ))}
      {h.enabled ? (
        <>
          <p>
            通过基础评分和止损检查后，下列条件满足其一即可。除满精炼外均按精炼前数值计算，+12
            至 +15 使用同一门槛。
          </p>
          <div className="standard-row">
            <b>高速</b>
            <div>
              <div className="toolbar">
                {h.speed.map((v, i) => (
                  <label key={i}>
                    +{i * 3} ≥{" "}
                    {input(
                      "+" + i * 3 + " 档速度",
                      v,
                      (n) => (h.speed[i] = n),
                      7 + 6 * i,
                    )}
                  </label>
                ))}
              </div>
              <small>
                初速和各档门槛逐档持平或升高。剩余跳数即使全中速度也够不到后续门槛时，提前淘汰这条路径。
              </small>
            </div>
          </div>
          <div className="standard-row">
            <b>有效连跳</b>
            <div>
              <div className="toolbar">
                <label>
                  同一非速度词条至少{" "}
                  <select
                    aria-label="目标连跳"
                    value={h.chain}
                    onChange={(e) => {
                      h.chain = +e.target.value;
                      update();
                    }}
                  >
                    {[2, 3, 4].map((v) => (
                      <option key={v}>{v}</option>
                    ))}
                  </select>{" "}
                  连跳
                </label>
                <label>
                  单条强度 ≥{" "}
                  {input(
                    "单条强度百分比",
                    h.quality_pct,
                    (n) => (h.quality_pct = n),
                  )}{" "}
                  %
                </label>
              </div>
              <small>
                从初值试起，+3 看首跳，+6
                看两连，直到目标连跳数。强度为该条原始值除以初值和实际命中次数对应的满值总和。
              </small>
            </div>
          </div>
          <div className="standard-row">
            <b>多属性</b>
            <div>
              <label>
                至少 3 条有效，效率 ≥{" "}
                {input(
                  "多属性效率百分比",
                  h.efficiency_pct,
                  (n) => (h.efficiency_pct = n),
                )}{" "}
                %
              </label>
              <small>
                各条原始值除以各自单跳上限后相加，再除以同档传说符文的满值份数（初始
                4 份，+12 共 8 份）。
              </small>
            </div>
          </div>
          <div className="standard-row">
            <b>组合强化</b>
            <div>
              <div className="toolbar">
                <label>
                  <input
                    type="checkbox"
                    checked={h.use_split}
                    onChange={(e) => {
                      h.use_split = e.target.checked;
                      update();
                    }}
                  />{" "}
                  接受同一角色需要的分跳
                </label>
                {h.use_split && (
                  <>
                    <label>
                      强度 ≥{" "}
                      {input(
                        "组合强度百分比",
                        h.split_pct,
                        (n) => (h.split_pct = n),
                      )}{" "}
                      %
                    </label>
                    <label>
                      <input
                        type="checkbox"
                        checked={h.combo_accuracy}
                        onChange={(e) => {
                          h.combo_accuracy = e.target.checked;
                          update();
                        }}
                      />{" "}
                      组合额外计入命中
                    </label>
                  </>
                )}
              </div>
              {h.use_split && (
                <div className="toolbar mt-2">
                  {roles.map((role) => (
                    <label key={role}>
                      <input
                        type="checkbox"
                        checked={h.roles.includes(role)}
                        onChange={(e) => {
                          h.roles = e.target.checked
                            ? [...h.roles, role]
                            : h.roles.filter((k) => k !== role);
                          update();
                        }}
                      />{" "}
                      {roleNames[role]}
                    </label>
                  ))}
                </div>
              )}
              <small>
                只看实际命中的词条和原始数值。体防各两跳，23%＋21% 对应普通满值
                48% 的 91.7%。精炼和固有不计入。+0、+3 先看两条的试升价值。
              </small>
            </div>
          </div>
          <div className="standard-row">
            <b>满精炼</b>
            <div>
              <div className="toolbar">
                <label>
                  <input
                    type="checkbox"
                    checked={h.use_grind}
                    onChange={(e) => {
                      h.use_grind = e.target.checked;
                      update();
                    }}
                  />{" "}
                  允许 +12 至 +15 按满精炼潜力达标
                </label>
                {h.use_grind && (
                  <>
                    <label>
                      速度 ≥{" "}
                      {input(
                        "满精炼速度",
                        h.grind_speed,
                        (v) => (h.grind_speed = v),
                        37,
                      )}
                    </label>
                    <label>
                      或至少 3 条有效，效率 ≥{" "}
                      {input(
                        "满精炼效率",
                        h.grind_pct,
                        (v) => (h.grind_pct = v),
                        200,
                      )}{" "}
                      %
                    </label>
                  </>
                )}
              </div>
              <small>
                按已有副属性和对应精炼石理论上限计算，效率沿用精炼前的分母，可超过
                100%。不假设持有精炼石，不能绕过自定义止损线。
              </small>
            </div>
          </div>
          <div className="standard-row">
            <b>有效副属性</b>
            <div>
              <div className="toolbar">
                {Object.keys(c.metrics)
                  .map(Number)
                  .filter((k) => k < 100)
                  .map((k) => (
                    <label key={k}>
                      <input
                        type="checkbox"
                        checked={h.effective.includes(k)}
                        onChange={(e) => {
                          h.effective = e.target.checked
                            ? [...h.effective, k]
                            : h.effective.filter((n) => n !== k);
                          update();
                        }}
                      />{" "}
                      {label(c, k)}
                    </label>
                  ))}
              </div>
              <small>
                权重为 0 的属性不参与高标准。分跳可单独选择额外计入命中。
              </small>
            </div>
          </div>
        </>
      ) : (
        <p>已选基础评分。仍会应用自定义规则、止损线及保护条件。</p>
      )}
    </section>
  );
}
