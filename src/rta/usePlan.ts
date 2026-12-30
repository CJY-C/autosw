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
    plan?: Plan;
    error?: string;
  }>();
  const key = request
    ? JSON.stringify({ account, revision, request, marks })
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
                ? { key, plan }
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
  }, [key]);
  if (!key || key !== answer?.key) return { pending: !!key };
  return { pending: false, plan: answer.plan, error: answer.error };
}
