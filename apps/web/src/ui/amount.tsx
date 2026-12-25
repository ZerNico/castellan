import { number, rounded } from "./format";
import { Icon, RESOURCES } from "./icon";

const NAMES = {
  gold: "Gold",
  elixir: "Elixir",
  dark_elixir: "Dark elixir",
  builder_gold: "Builder Gold",
  builder_elixir: "Builder Elixir",
};

export type Resource = keyof typeof NAMES;

/** A number with its resource in front. */
export function Amount({
  of,
  value,
  brief = false,
}: {
  of: Resource;
  value: number;
  /** Where there's little room. */
  brief?: boolean;
}) {
  const name = NAMES[of];
  return (
    <span className="inline-flex items-center gap-1.5 whitespace-nowrap" title={name}>
      <Icon name={RESOURCES[of]} small />
      <span className="sr-only">{name}</span>
      {brief ? rounded(value) : number(value)}
    </span>
  );
}
