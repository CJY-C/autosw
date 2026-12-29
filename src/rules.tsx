import { useState } from "react";
import { Plus, Trash2 } from "lucide-react";
import { Button } from "./button";
import { Config, Row, Rule, Cutoff, ranks, tiers, label } from "./types";
import { RuneStandard } from "./standard";

export function Rules({
  account,
  revision,
  current,
  defaults,
  cuts,
  items,
  apply,
}: {
  account: string;
  revision: number;
  current: Config;
  defaults: Config;
  cuts: number[][];
  items: Row[];
  apply: (c: Config) => Promise<boolean>;
}) {
  const [c, edit] = useState(() => structuredClone(current));
  const [busy, setBusy] = useState(false);
  const [art, setArt] = useState(false);
  const [saved, setSaved] = useState(false);
  function update() {
    edit({ ...c });
    setSaved(false);
  }
  const codes = Object.keys(c.metrics).map(Number);
  const groups = [
    ...new Set(
      items
        .map((g) => g.group)
        .concat(c.rules.map((r) => r.group))
        .filter(Boolean),
    ),
  ];
  const select = (
    r: Rule | Cutoff,
    k: "quality" | "slot" | "main",
    name: string,
    opts: number[],
  ) => (
    <select
      aria-label={name}
      value={r[k]}
      onChange={(e) => {
        r[k] = +e.target.value;
        update();
      }}
    >
      <option value={0}>{name}</option>
      {opts.map((x) => (
        <option key={x} value={x}>
          {k === "quality"
            ? ranks[x]
            : k === "slot"
              ? x + "号位"
              : "主 · " + label(c, x) + (x >= 100 && x < 200 ? " (神器)" : "")}
        </option>
      ))}
    </select>
  );
  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        setBusy(true);
        setSaved(await apply(c));
        setBusy(false);
      }}
    >
      <div className="toolbar sticky top-0 bg-[#f5f7f6] py-3 z-10">
        <p className="mr-auto">
          {saved ? "已保存并重新评分" : "规则仅应用于当前账号"}
        </p>
        <Button
          type="button"
          variant="outline"
          onClick={() => {
            edit(structuredClone(defaults));
            setSaved(false);
          }}
        >
          恢复默认
        </Button>
        <Button disabled={busy}>保存并重新评分</Button>
      </div>
      <RuneStandard
        account={account}
        revision={revision}
        c={c}
        update={update}
        defaults={defaults}
      />
      <section>
        <h2>基础评分线</h2>
        <p>
          符文须能达到本档评分线。开启高标准后，还要满足上方至少一项。神器仍按本档评分。
        </p>
        <div className="grid grid-cols-5 gap-3 mt-4">
          {tiers.map((t, i) => (
            <button
              type="button"
              key={t}
              className={"tier " + (c.tier === i ? "active" : "")}
              onClick={() => {
                c.tier = i;
                update();
              }}
            >
              <b>
                {i} · {t}
              </b>
              <small>
                符文 {cuts[0][i]}　神器 {cuts[1][i]}
              </small>
            </button>
          ))}
        </div>
      </section>
      <section>
        <div className="toolbar">
          <h2 className="mr-auto">自定义规则</h2>
          <Button
            type="button"
            variant="outline"
            onClick={() => {
              c.rules.push({
                action: "保留",
                group: "",
                quality: 0,
                level: null,
                min: 0,
                main: 0,
                sub: 0,
                slot: 0,
              });
              update();
            }}
          >
            <Plus />
            添加规则
          </Button>
        </div>
        <p>
          先排除受保护和待复核装备。每条规则内须同时满足所有条件，按顺序采用首条适用规则。
          自定义「保留」让未满级符文继续强化，升至 +15
          才显示保留。自定义规则优先于止损线和高标准。
        </p>
        {c.rules.map((r, i) => (
          <div className="toolbar border-t border-[#e3e9e6] pt-3 mt-3" key={i}>
            <b>#{i + 1}</b>
            <select
              value={r.group}
              onChange={(e) => {
                r.group = e.target.value;
                update();
              }}
            >
              <option value="">全部套装 / 类别</option>
              {groups.map((g) => (
                <option key={g}>{g}</option>
              ))}
            </select>
            {select(r, "slot", "不限位置", [1, 2, 3, 4, 5, 6])}
            {select(r, "quality", "不限品质", [1, 2, 3, 4, 5])}
            <select
              value={r.level ?? ""}
              onChange={(e) => {
                r.level = e.target.value === "" ? null : +e.target.value;
                update();
              }}
            >
              <option value="">不限等级</option>
              {Array.from({ length: 16 }, (_, l) => (
                <option key={l} value={l}>
                  +{l}
                </option>
              ))}
            </select>
            {select(r, "main", "不限主属性", [
              ...codes.filter((n) => n < 100),
              100,
              101,
              102,
            ])}
            <select
              aria-label="不限副属性"
              value={r.sub}
              onChange={(e) => {
                r.sub = Number(e.target.value);
                update();
              }}
            >
              <option value={0}>不限副属性</option>
              {codes.map((x) => (
                <option key={x} value={x}>
                  副 · {label(c, x)}
                </option>
              ))}
            </select>
            {r.sub > 0 && (
              <label>
                {" "}
                ≥{" "}
                <input
                  type="number"
                  min="0"
                  step="any"
                  value={r.min}
                  onChange={(e) => {
                    r.min = +e.target.value;
                    update();
                  }}
                />
              </label>
            )}
            <strong>→</strong>
            <select
              value={r.action}
              onChange={(e) => {
                r.action = e.target.value;
                update();
              }}
            >
              {["保留", "忽略", "强化", "出售"].map((a) => (
                <option key={a} value={a}>
                  {a === "保留" ? "强化至 +15 并保留" : a}
                </option>
              ))}
            </select>
            <Button
              type="button"
              variant="ghost"
              aria-label="删除规则"
              onClick={() => {
                c.rules.splice(i, 1);
                update();
              }}
            >
              <Trash2 />
            </Button>
          </div>
        ))}
      </section>
      <section>
        <div className="toolbar">
          <h2 className="mr-auto">符文止损线</h2>
          {c.cutoffs.length === 0 ? (
            <Button
              type="button"
              variant="outline"
              onClick={() => {
                c.first_cutoff_only = false;
                c.cutoffs = [
                  { stat: 8, minima: [0, 12, 16, 18] },
                  { stat: -1, minima: [0, 1, 2, 2] },
                  { stat: -2, minima: [0, 2, 2, 3] },
                ].map((v) => ({
                  ...v,
                  group: "",
                  slot: 0,
                  quality: 0,
                  main: 0,
                  raw: true,
                }));
                update();
              }}
            >
              填入速度、满跳、连跳示例
            </Button>
          ) : (
            <select
              aria-label="止损线组合"
              value={c.first_cutoff_only ? "first" : "any"}
              onChange={(e) => {
                c.first_cutoff_only = e.target.value === "first";
                update();
              }}
            >
              <option value="any">满足任一条件</option>
              <option value="first">仅按首条适用条件</option>
            </select>
          )}
          <Button
            type="button"
            variant="outline"
            onClick={() => {
              c.cutoffs.push({
                group: "",
                slot: 0,
                quality: 0,
                main: 0,
                stat: 0,
                raw: false,
                minima: [0, 0, 0, 0],
              });
              update();
            }}
          >
            <Plus />
            添加止损线
          </Button>
        </div>
        <p className="mt-2">
          先执行保护、复核和自定义规则。按已到达的最高档判断，+12 的门槛沿用到
          +15，0 表示该档不设限。
          {c.first_cutoff_only && c.cutoffs.length
            ? "只判断第一条适用条件。"
            : "只要满足一个适用条件就通过止损检查。"}
          通过后仍按评分线及启用的高标准评估。确定不达标才建议出售，有疑问则复核。
        </p>
        {c.cutoffs.map((r, i) => (
          <div key={i} className="border-t border-[#e3e9e6] mt-4 pt-4">
            <div className="toolbar">
              <b>#{i + 1}</b>
              <select
                aria-label="止损套装"
                value={r.group}
                onChange={(e) => {
                  r.group = e.target.value;
                  update();
                }}
              >
                <option value="">全部套装</option>
                {Array.from(
                  new Set(
                    [
                      ...items
                        .filter((g) => g.kind === "符文")
                        .map((g) => g.group),
                      r.group,
                    ].filter(Boolean),
                  ),
                ).map((g) => (
                  <option key={g}>{g}</option>
                ))}
              </select>
              {select(r, "slot", "不限位置", [1, 2, 3, 4, 5, 6])}
              {select(r, "quality", "不限品质", [1, 2, 3, 4, 5])}
              {select(
                r,
                "main",
                "不限主属性",
                codes.filter((x) => x < 100),
              )}
              <select
                aria-label="止损依据"
                value={r.stat}
                onChange={(e) => {
                  r.stat = +e.target.value;
                  r.minima = [0, 0, 0, 0];
                  update();
                }}
              >
                <option value={0}>综合得分</option>
                <option value={-1}>满跳次数</option>
                <option value={-2}>最长单属性连跳</option>
                {codes
                  .filter((x) => x < 100)
                  .map((x) => (
                    <option key={x} value={x}>
                      副 · {label(c, x)}
                    </option>
                  ))}
              </select>
              <Button
                type="button"
                variant="ghost"
                aria-label="删除止损线"
                onClick={() => {
                  c.cutoffs.splice(i, 1);
                  update();
                }}
              >
                <Trash2 />
              </Button>
            </div>
            <div className="toolbar mt-3">
              {r.minima.map((n, j) => (
                <label key={j}>
                  +{3 * (j + 1)} 档 ≥{" "}
                  <input
                    type="number"
                    min={0}
                    max={r.stat < 0 ? 4 : 10000}
                    step={r.stat < 0 ? 1 : "any"}
                    value={n}
                    onChange={(e) => {
                      r.minima[j] = +e.target.value;
                      update();
                    }}
                  />
                </label>
              ))}
            </div>
            {r.stat < 0 && (
              <small className="mt-2">
                只计强化已有副属性，稀有最多 2 次，英雄 3 次，传说 4
                次。满跳统计所有属性达到单跳上限的次数。连跳统计同一属性连续命中的最长次数。范围跨过止损线时转为复核。
              </small>
            )}
            {r.stat > 0 && (
              <div className="toolbar mt-2">
                <label>
                  <input
                    type="checkbox"
                    checked={r.raw}
                    onChange={(e) => {
                      r.raw = e.target.checked;
                      update();
                    }}
                  />{" "}
                  排除精炼值
                </label>
                <small>
                  缺少该词条按 0
                  计。与主属性、固有属性冲突或位置不允许时跳过本条。
                </small>
              </div>
            )}
          </div>
        ))}
      </section>
      <section>
        <div className="toolbar">
          <h2 className="mr-auto">副属性参数</h2>
          {["符文", "神器"].map((n, i) => (
            <Button
              type="button"
              key={n}
              variant={art === !!i ? "default" : "outline"}
              onClick={() => setArt(!!i)}
            >
              {n}
            </Button>
          ))}
        </div>
        <p>
          分数 =（原始值 + 精炼值）÷ 平均强化值 × 权重。上限用于估算强化潜力。
        </p>
        <table>
          <thead>
            <tr>
              <th>副属性</th>
              <th>平均强化值</th>
              <th>单次上限</th>
              <th>权重</th>
            </tr>
          </thead>
          <tbody>
            {codes
              .filter((n) => art === n >= 200)
              .map((n) => (
                <tr key={n}>
                  <td>{label(c, n)}</td>
                  {(["avg", "max", "weight"] as const).map((k) => (
                    <td key={k}>
                      <input
                        required
                        type="number"
                        min={k === "weight" ? 0 : 0.001}
                        step="any"
                        value={c.metrics[n][k]}
                        onChange={(e) => {
                          c.metrics[n][k] = +e.target.value;
                          update();
                        }}
                      />
                    </td>
                  ))}
                </tr>
              ))}
          </tbody>
        </table>
      </section>
    </form>
  );
}
