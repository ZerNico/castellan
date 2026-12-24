import { useState } from "react";

/** What something was before it was switched off, for as long as the page is open. */
export function useLast<T>(value: T | null, start: T): T {
  const [last, setLast] = useState(value ?? start);
  if (value !== null && value !== last) setLast(value);
  return last;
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
