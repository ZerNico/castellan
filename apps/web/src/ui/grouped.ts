// Numbers with gaps between thousands while they're typed. The gaps are only there to read them:
// the cursor goes past them, and they aren't copied.

import type { ClipboardEvent } from "react";
import { number } from "./format";

const plain = (text: string) => text.replaceAll(/\s/g, "");

/** With gaps, or as it is while it's something else, like `1.5m`. */
const grouped = (text: string) => {
  const digits = plain(text);
  return /^\d+$/.test(digits) ? number(Number(digits)) : text;
};

/** What a field shows after a change, and where the cursor goes: behind as many digits as before. */
export function retyped(text: string, cursor: number, before: string) {
  let [left, right] = [plain(text.slice(0, cursor)), plain(text.slice(cursor))];
  // Only a gap was deleted, so the digit before it was meant.
  if (text.length < before.length && left + right === plain(before)) {
    left = left.slice(0, -1);
  }
  const shown = grouped(left + right);
  let at = 0;
  for (let count = 0; at < shown.length && count < left.length; at++) {
    if (shown[at] !== " ") count++;
  }
  return { text: shown, cursor: at };
}

/** Puts a number without its gaps on the clipboard. */
export function copyPlain(event: ClipboardEvent<HTMLInputElement>) {
  const { value, selectionStart, selectionEnd } = event.currentTarget;
  const chosen = plain(value.slice(selectionStart ?? 0, selectionEnd ?? 0));
  if (!chosen) return;
  event.preventDefault();
  event.clipboardData.setData("text/plain", chosen);
}
