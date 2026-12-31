import { useLocal } from "./useLocal";
import { Entry, preferredSkill, scenario, Scenario } from "./damage";

type Override = Pick<Scenario, "level" | "hits" | "pierce">;

// Scene conditions follow the account. Per-skill overrides are temporary
// and never follow another instance of the same monster or a different move.
export function useBattle(
  account: string,
  unit: string,
  entry: Entry,
  cap?: number,
) {
  const key = account + "." + unit;
  const [selected, choose] = useLocal("autosw.skill.v1." + key, 0);
  const skill = preferredSkill(entry, selected);
  const [conditions, update] = useLocal<Scenario>(
    "autosw.damage.v1." + account,
    scenario,
  );
  const [overrides, adjust] = useLocal<Record<number, Override>>(
    "autosw.skill-scene.v1." + key,
    {},
    true,
  );
  const current = { ...scenario, ...conditions, ...overrides[skill.id], cap };
  function change(patch: Partial<Scenario>) {
    const { cap, level, hits, pierce, ...common } = { ...current, ...patch };
    adjust({ ...overrides, [skill.id]: { level, hits, pierce } });
    update({ ...common, level: 0, hits: 0, pierce: "auto" });
  }
  return { skill, choose, current, change };
}
