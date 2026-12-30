import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Plan, Request } from "./model";

export function usePlan(
  account: string,
  revision: number,
  request: Request | null,
  marks: string[],
) {
  const [answer, set] = useState<{
    key: string;
    inputs?: string;
    plan?: Plan;
    error?: string;
  }>();
  const key = request
    ? JSON.stringify({ account, revision, request, marks })
    : "";
  // All three single-unit previews share the same search. Changing only
  // the chosen variant must not collapse the sheet while its advice loads.
  const inputs =
    request?.members.length === 1
      ? JSON.stringify({
          account,
          revision,
          request: { ...request, variant: 0 },
          marks,
        })
      : "";
  useEffect(() => {
    if (!key) return;
    let active = true;
    const timer = window.setTimeout(() => {
      const { account, revision, request } = JSON.parse(key);
      invoke<Plan>("rta_plan", { account, revision, request })
        .then((plan) => {
          if (active)
            set(
              plan.revision === revision
                ? { key, plan, inputs }
                : { key, error: "仓库已变化，等待最新快照" },
            );
        })
        .catch((e) => {
          if (active) set({ key, error: String(e) });
        });
    }, 220);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [key, inputs]);
  if (!key || key !== answer?.key)
    return {
      pending: !!key,
      previous:
        inputs && inputs === answer?.inputs
          ? answer.plan?.previews[0]
          : undefined,
    };
  return { pending: false, plan: answer.plan, error: answer.error };
}
