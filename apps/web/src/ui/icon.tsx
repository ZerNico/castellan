// A picture from the game: a unit, a building or a resource, by its name.

export const RESOURCES = {
  gold: "Gold",
  elixir: "Elixir",
  dark_elixir: "DarkElixir",
  builder_gold: "Gold2",
  builder_elixir: "Elixir2",
};

/** Beside its name, so it says nothing itself. Leaves its place empty if there's none. */
export function Icon({
  name,
  small = false,
  large = false,
}: {
  name: string;
  small?: boolean;
  large?: boolean;
}) {
  return (
    <img
      src={`/api/icons/${encodeURIComponent(name)}`}
      alt=""
      loading="lazy"
      onError={(event) => {
        event.currentTarget.style.visibility = "hidden";
      }}
      className={`shrink-0 object-contain ${small ? "size-4.5" : large ? "size-12" : "size-8"}`}
    />
  );
}
