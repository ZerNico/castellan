/** With gaps between thousands, like the game writes them. */
export const number = (value: number) => value.toLocaleString("en").replaceAll(",", " ");

/** The same, short enough for a glance: `850`, `241k` or `23.5m`. */
export const rounded = (value: number) =>
  value < 1000
    ? `${value}`
    : value < 999_500
      ? `${Math.round(value / 1000)}k`
      : `${(value / 1_000_000).toFixed(1).replace(".0", "")}m`;

/** A text whose long numbers are easier to read. */
export const spaced = (text: string) =>
  text.replaceAll(/\b\d{4,}\b/g, (digits) => number(Number(digits)));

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
