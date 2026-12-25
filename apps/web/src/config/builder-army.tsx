// The army for the Builder Base, put together like in the game: a hero, and a troop for each place.

import type { BuilderArmy as Army, Unit } from "../generated";
import { Icon } from "../ui/icon";

const PLACES = 8;
const picture =
  "rounded-xl border border-line p-1.5 hover:bg-tint disabled:pointer-events-none disabled:opacity-45";

export function BuilderArmy({
  army: { hero, troops },
  heroes,
  units,
  onChange,
}: {
  army: Army;
  heroes: Unit[];
  units: Unit[];
  onChange: (army: Army) => void;
}) {
  const labelOf = (name: string) => units.find((unit) => unit.name === name)?.label ?? name;
  const last = troops.at(-1) ?? "";
  return (
    <div className="grid gap-4 border-t border-line pt-3">
      <div className="flex gap-2" role="group" aria-label="Hero">
        {heroes.map(({ name, label }) => (
          <button
            key={name}
            type="button"
            aria-pressed={name === hero}
            aria-label={label}
            title={label}
            onClick={() => onChange({ hero: name, troops })}
            className="rounded-xl border border-line p-1.5 opacity-45 grayscale hover:opacity-80 aria-pressed:border-accent aria-pressed:bg-tint aria-pressed:opacity-100 aria-pressed:grayscale-0"
          >
            <Icon name={name} large />
          </button>
        ))}
      </div>
      <section>
        <h3 className="mb-2 text-muted">Places</h3>
        <ol className="grid max-w-lg grid-cols-8 gap-1.5">
          {Array.from({ length: PLACES }, (_, place) => {
            const troop = troops[place];
            const label = labelOf(troop ?? last);
            return (
              // Places never move.
              <li key={place}>
                <button
                  type="button"
                  // An army can't be empty, so the last one stays.
                  disabled={!troop || troops.length === 1}
                  aria-label={troop ? `Remove ${label} from place ${place + 1}` : `${label} again`}
                  title={label}
                  onClick={() => onChange({ hero, troops: troops.toSpliced(place, 1) })}
                  className={`grid aspect-square w-full place-items-center overflow-hidden rounded-lg border border-line [&_img]:size-4/5 ${troop ? "bg-tint hover:border-danger" : "border-dashed opacity-45"}`}
                >
                  <Icon name={troop ?? last} />
                </button>
              </li>
            );
          })}
        </ol>
      </section>
      <section>
        <h3 className="mb-2 text-muted">Add a troop</h3>
        <div className="flex flex-wrap gap-1.5">
          {units.map(({ name, label }) => (
            <button
              key={name}
              type="button"
              aria-label={label}
              title={label}
              disabled={troops.length >= PLACES}
              onClick={() => onChange({ hero, troops: [...troops, name] })}
              className={picture}
            >
              <Icon name={name} />
            </button>
          ))}
        </div>
      </section>
    </div>
  );
}
