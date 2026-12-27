import { useState } from "react";
import { Plus, Trash2 } from "lucide-react";
import { Button } from "./button";
import { Config, Row, Rule, ranks, tiers, label } from "./types";

export function Rules({
  current,
  defaults,
  cuts,
  items,
  apply,
}: {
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
    r: Rule,
    k: "quality" | "slot" | "main" | "sub",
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
              : (k === "sub" ? "副 · " : "主 · ") +
                label(c, x) +
                (x >= 100 && x < 200 ? " (神器)" : "")}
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
      <section>
        <h2>筛选强度</h2>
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
            {select(r, "sub", "不限副属性", codes)}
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
                <option key={a}>{a}</option>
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
          分数 =（原始值 + 研磨值）÷ 平均强化值 × 权重。上限用于估算强化潜力。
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
