/** With gaps between thousands, like the game writes them. */
export const number = (value: number) => value.toLocaleString("en").replaceAll(",", " ");
