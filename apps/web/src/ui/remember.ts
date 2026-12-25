import { useParams } from "@tanstack/react-router";
import { useEffect, useState } from "react";

/** What something was before it was switched off, also on another day in this browser. `key` tells
 * settings apart, those of each account by themselves. */
export function useLast<T>(key: string, value: T | null, start: T): T {
  const { id = "" } = useParams({ strict: false });
  const name = `last ${id} ${key}`;
  const now = value === null ? null : JSON.stringify(value);
  useEffect(() => {
    try {
      if (now !== null) localStorage.setItem(name, now);
    } catch {}
  }, [name, now]);
  if (value !== null) return value;
  try {
    const last = localStorage.getItem(name);
    if (last !== null) return JSON.parse(last) as T;
  } catch {}
  return start;
}

let made = 0;
export const newKey = () => `item-${++made}`;

/** Keys for items without a name of their own, so each stays the same one when it's moved. */
export function useKeys(count: number) {
  const [keys, setKeys] = useState(() => Array.from({ length: count }, newKey));
  // The items follow a moment later, and someone else can add or remove some, too.
  const shown = Array.from({ length: count }, (_, i) => keys[i] ?? `other-${i}`);
  return [shown, setKeys] as const;
}
