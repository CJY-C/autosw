import { Roster, powerCost } from "../rta/model";
export function Cost({
  roster,
  levels,
  goal,
}: {
  roster: Roster;
  levels: number[];
  goal: number;
}) {
  const sum = powerCost(roster?.upgrade_cost, levels, goal);
  if (sum == null || !levels.length) return null;
  const mana = roster.mana;
  return (
    <small className={mana != null && mana < sum ? "caution" : ""}>
      预计消耗 {sum.toLocaleString()} 蓝水
      {mana != null && " · 整仓余额 " + mana.toLocaleString()}
      {mana != null && mana < sum && " · 余额可能不足"}，以游戏报价为准。
    </small>
  );
}
