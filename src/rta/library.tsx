import { useState } from "react";
import { Copy, Trash2, Check, Plus } from "lucide-react";
import {
  Library,
  Member,
  Target,
  current,
  labelTarget,
  duplicate,
  removePreset,
  editPreset,
  signature,
  defaultLibrary,
} from "./model";

export type LibraryControl = {
  lib: Library;
  write: (lib: Library) => void;
  adopted?: Target;
};
export function Presets({
  u,
  control,
}: {
  u: Member;
  control: LibraryControl;
}) {
  const { lib, write, adopted } = control;
  const [editing, setEditing] = useState(false);
  const [removing, setRemoving] = useState("");
  const p = current(lib);
  const matches = adopted && signature(u, p.target) === signature(u, adopted);
  const defaults = defaultLibrary(u).items;
  const reset = defaults.find((x) => x.key === p.key) ?? defaults[0];
  function pick(lib: Library) {
    setRemoving("");
    write(lib);
  }
  return (
    <div className="presets">
      <div className="rta-line">
        <div className="preset-list">
          {lib.items.map((x, i) => (
            <button
              key={x.key}
              aria-pressed={x.key === p.key}
              title={x.target.sets.join(" + ") || "不限套装"}
              onClick={() => pick({ ...lib, active: x.key })}
            >
              <small>{i + 1}</small> {labelTarget(x.target)}
              {adopted && signature(u, x.target) === signature(u, adopted) && (
                <Check size={15} />
              )}
            </button>
          ))}
        </div>
        <button
          className="rta-link"
          onClick={() => pick(duplicate(lib))}
          disabled={lib.items.length >= 6}
          title="复制当前条件和固定符文"
        >
          <Copy size={14} /> 复制
        </button>
        <button
          className="rta-link ml-auto"
          onClick={() => setEditing(!editing)}
          aria-expanded={editing}
        >
          {editing ? "完成" : "管理方案"}
        </button>
      </div>
      {editing && (
        <div className="preset-editor">
          <div className="rta-line">
            <input
              aria-label="方案名"
              maxLength={32}
              placeholder="默认用套装命名"
              value={p.target.title ?? ""}
              onChange={(e) =>
                write(editPreset(lib, { ...p.target, title: e.target.value }))
              }
            />
            <label>
              <input
                type="checkbox"
                checked={p.compare}
                onChange={(e) =>
                  write({
                    ...lib,
                    items: lib.items.map((x) =>
                      x === p ? { ...x, compare: e.target.checked } : x,
                    ),
                  })
                }
              />{" "}
              作为备选参与自选
            </label>
            {adopted && !matches && lib.items.length < 6 && (
              <button
                className="rta-link"
                onClick={() => pick(duplicate(lib, adopted))}
              >
                <Plus size={14} /> 复制已采用条件
              </button>
            )}
            <button
              className="rta-link ml-auto"
              onClick={() => setRemoving("reset")}
            >
              恢复默认
            </button>
            <button
              className="rta-link worse"
              disabled={lib.items.length < 2}
              onClick={() => setRemoving("remove")}
            >
              <Trash2 size={14} /> 删除
            </button>
          </div>
          {removing && (
            <div className="rta-line mt-2">
              将{removing === "reset" ? "重置" : "删除"}「
              {labelTarget(p.target)}」，已采用的目标不受影响。
              <button
                className="rta-link worse"
                onClick={() =>
                  pick(
                    removing === "remove"
                      ? removePreset(lib)
                      : editPreset(lib, reset.target),
                  )
                }
              >
                确定{removing === "reset" ? "重置" : "删除"}
              </button>
              <button className="rta-link" onClick={() => setRemoving("")}>
                取消
              </button>
            </div>
          )}
          <small>
            每只魔灵最多 6
            套。当前方案始终参与试配。切换后，已采用的目标仍保留原条件。
          </small>
        </div>
      )}
      <small>
        {matches
          ? "与已采用条件一致"
          : adopted
            ? "当前为草稿，仓库仍按已采用的「" + labelTarget(adopted) + "」判断"
            : "草稿自动保存在本机，采用后才影响去留"}
      </small>
    </div>
  );
}
