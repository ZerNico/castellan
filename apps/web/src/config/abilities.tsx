// When each hero uses the ability: at low health, after some time, or never.

import type { Abilities as All, Ability, Part } from "../generated";
import { OptionalNumberField, Row, Switch } from "../ui/controls";
import { Icon } from "../ui/icon";

/** Only this one's helps the others. */
const WARDEN = "Grand Warden";

/** What a hero does as long as the user doesn't change it. The bot has the same. */
const usual = (hero: string): Ability => ({ below: 50, after: null, protect: hero === WARDEN });

export function Abilities({
  heroes,
  abilities,
  onChange,
}: {
  heroes: Part[];
  abilities: All;
  onChange: (abilities: All) => void;
}) {
  const of = (hero: string) => abilities.heroes[hero] ?? usual(hero);
  const set = (hero: string, change: Partial<Ability>) =>
    onChange({
      ...abilities,
      heroes: { ...abilities.heroes, [hero]: { ...of(hero), ...change } },
    });
  return (
    <>
      <Row label="Use hero abilities">
        <Switch checked={abilities.on} onChange={(on) => onChange({ ...abilities, on })} />
      </Row>
      {abilities.on && (
        <>
          <div
            aria-hidden="true"
            className="flex items-end justify-end gap-2 border-t border-line pt-3 text-right text-muted"
          >
            <span className="w-20">Health (%)</span>
            <span className="w-20">Time (s)</span>
          </div>
          {heroes.map(({ name, label }) => {
            const { below, after } = of(name);
            return (
              <div key={name} className="flex min-h-12 items-center gap-2">
                <span className="flex min-w-0 flex-1 items-center gap-2">
                  <Icon name={name} small />
                  <span className="truncate">{label}</span>
                </span>
                <OptionalNumberField
                  label={`${label}, below health in percent`}
                  value={below}
                  min={1}
                  max={100}
                  empty="Off"
                  onChange={(next) => set(name, { below: next })}
                />
                <OptionalNumberField
                  label={`${label}, after seconds`}
                  value={after}
                  min={1}
                  max={180}
                  empty="Off"
                  onChange={(next) => set(name, { after: next })}
                />
              </div>
            );
          })}
          <Row label="Grand Warden protects others">
            <Switch checked={of(WARDEN).protect} onChange={(protect) => set(WARDEN, { protect })} />
          </Row>
        </>
      )}
    </>
  );
}
