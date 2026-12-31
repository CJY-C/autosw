import { useState } from "react";
export function useLocal<T>(key: string, initial: T, session = false) {
  const [state, set] = useState<T>(() => {
    try {
      const v = JSON.parse(
        (session ? sessionStorage : localStorage).getItem(key) ?? "null",
      );
      if (
        v != null &&
        typeof v === typeof initial &&
        Array.isArray(v) === Array.isArray(initial)
      )
        return v;
    } catch {
      /* A damaged draft must not prevent opening the account. */
    }
    return initial;
  });
  return [
    state,
    (value: T) => {
      set(value);
      try {
        (session ? sessionStorage : localStorage).setItem(
          key,
          JSON.stringify(value),
        );
      } catch {
        /* Session only. */
      }
    },
  ] as const;
}
