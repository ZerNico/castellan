// The order units are placed in: groups, and units that are pulled out of theirs.

import type { Entry, Group, Unit } from "../generated";
import { AddName, RemoveButton } from "../ui/controls";
import { Sortable } from "../ui/sortable";

const GROUPS: Record<Group, string> = {
  tanks: "Tanks",
  wall_breakers: "Wall breakers",
  sieges: "Siege machines",
  damage: "Damage",
  heroes: "Heroes",
  healers: "Healers",
};

/** How many of a group's units are shown, also on a phone. */
const SHOWN = 6;
const FEW = 4;

const keyOf = (entry: Entry) => ("group" in entry ? `group:${entry.group}` : `unit:${entry.unit}`);

export function DeployOrder({
  order,
  units,
  onChange,
}: {
  order: Entry[];
  units: Unit[];
  onChange: (order: Entry[]) => void;
}) {
  const entries = new Map(order.map((entry) => [keyOf(entry), entry]));
  const own = new Set(order.flatMap((entry) => ("unit" in entry ? [entry.unit] : [])));
  const label = (unit: string) => units.find(({ name }) => name === unit)?.label ?? unit;
  const name = (key: string) => {
    const entry = entries.get(key);
    if (!entry) return key;
    return "group" in entry ? GROUPS[entry.group] : label(entry.unit);
  };
  const render = (key: string) => {
    const entry = entries.get(key);
    if (!entry) return null;
    if ("unit" in entry) {
      return (
        <>
          <Icon unit={entry.unit} />
          <span className="min-w-0 flex-1 truncate font-semibold">{name(key)}</span>
          <RemoveButton
            label={`Put ${name(key)} back in its group`}
            onClick={() => onChange(order.filter((other) => other !== entry))}
          />
        </>
      );
    }
    const members = units.filter((unit) => unit.group === entry.group && !own.has(unit.name));
    return (
      <>
        <span className="min-w-0 flex-1 truncate font-semibold">{name(key)}</span>
        <span
          className="flex shrink-0 items-center gap-0.5"
          title={members.map((unit) => unit.label).join(", ")}
        >
          {members.slice(0, SHOWN).map((unit, i) => (
            <span key={unit.name} className={i < FEW ? "" : "max-sm:hidden"}>
              <Icon unit={unit.name} />
            </span>
          ))}
          <span className="w-8 text-right text-muted">
            {members.length > SHOWN && (
              <span className="max-sm:hidden">+{members.length - SHOWN}</span>
            )}
            {members.length > FEW && <span className="sm:hidden">+{members.length - FEW}</span>}
          </span>
        </span>
      </>
    );
  };
  /** Right before its group, where it can be moved from. */
  const pullOut = (unit: string) => {
    const group = units.find((other) => other.name === unit)?.group;
    const at = order.findIndex((entry) => "group" in entry && entry.group === group);
    onChange(order.toSpliced(Math.max(at, 0), 0, { unit }));
  };
  return (
    <>
      <Sortable
        label="Deploy order"
        value={order.map(keyOf)}
        name={name}
        render={render}
        onChange={(keys) => onChange(keys.flatMap((key) => entries.get(key) ?? []))}
      />
      <AddName
        label="Pull a unit out of its group"
        options={units
          .filter((unit) => !own.has(unit.name))
          .map((unit) => ({ value: unit.name, label: unit.label }))}
        onAdd={pullOut}
      />
    </>
  );
}

function Icon({ unit }: { unit: string }) {
  return (
    <img
      src={`/api/units/${encodeURIComponent(unit)}/icon`}
      alt=""
      loading="lazy"
      className="size-7 rounded object-cover object-top"
    />
  );
}
