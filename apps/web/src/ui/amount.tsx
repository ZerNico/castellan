import { number } from "./format";
import { Icon, RESOURCES } from "./icon";

const NAMES = { gold: "Gold", elixir: "Elixir", dark_elixir: "Dark elixir" };

export type Resource = keyof typeof NAMES;

/** A number with its resource in front. */
export function Amount({ of, value }: { of: Resource; value: number }) {
  const name = NAMES[of];
  return (
    <span className="inline-flex items-center gap-1.5 whitespace-nowrap" title={name}>
      <Icon name={RESOURCES[of]} small />
      <span className="sr-only">{name}</span>
      {number(value)}
    </span>
  );
}
