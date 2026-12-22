import { number } from "./format";

const LOOKS = {
  gold: { name: "Gold", dot: "bg-gold" },
  elixir: { name: "Elixir", dot: "bg-elixir" },
  dark_elixir: { name: "Dark elixir", dot: "bg-dark" },
};

export type Resource = keyof typeof LOOKS;

/** A number with its resource's color in front. */
export function Amount({ of, value }: { of: Resource; value: number }) {
  const { name, dot } = LOOKS[of];
  return (
    <span className="inline-flex items-center gap-1.5 whitespace-nowrap" title={name}>
      <span className={`size-2.5 shrink-0 rounded-full ${dot}`} aria-label={name} role="img" />
      {number(value)}
    </span>
  );
}
