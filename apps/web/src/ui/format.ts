/** With gaps between thousands, like the game writes them. */
export const number = (value: number) => value.toLocaleString("en").replaceAll(",", " ");

/** Minutes after midnight as a clock shows them. */
export const clock = (minutes: number) =>
  [Math.floor(minutes / 60), minutes % 60].map((part) => String(part).padStart(2, "0")).join(":");
