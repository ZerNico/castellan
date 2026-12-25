/** With gaps between thousands, like the game writes them. */
export const number = (value: number) => value.toLocaleString("en").replaceAll(",", " ");

/** Minutes after midnight as a clock shows them. */
export const clock = (minutes: number) =>
  [Math.floor(minutes / 60), minutes % 60].map((part) => String(part).padStart(2, "0")).join(":");

/** A whole number as people write it: `500000`, `500 000`, `500.000`, `500,000`, `500k` or `1.5m`.
 * `null` if it's none. */
export function readNumber(text: string): number | null {
  const plain = text.replaceAll(/\s/g, "").toLowerCase();
  const short = /^(\d+(?:[.,]\d+)?)([km])$/.exec(plain);
  if (short) {
    return Math.round(Number(short[1]!.replace(",", ".")) * (short[2] === "k" ? 1000 : 1_000_000));
  }
  const grouped = /^\d{1,3}(?:([.,'])\d{3})(?:\1\d{3})*$/.test(plain);
  const digits = grouped ? plain.replaceAll(/[.,']/g, "") : plain;
  return /^\d+$/.test(digits) ? Number(digits) : null;
}
