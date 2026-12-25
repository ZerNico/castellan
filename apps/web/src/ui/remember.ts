import { createContext, useContext, useEffect, useState } from "react";

/** Whose settings a page is about, by their id. */
export const ConfigId = createContext("");

/** `useLast` for one of those settings. */
export const useLastSetting = <T>(key: string, value: T | null, start: T): T =>
  useLast(`${useContext(ConfigId)} ${key}`, value, start);

/** What something was before it was switched off, also on another day in this browser. `key` tells
 * apart what it is. */
export function useLast<T>(key: string, value: T | null, start: T): T {
  const name = `last ${key}`;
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
