// A list of units in an order, like those that are placed before all others.

import type { Unit } from "../generated";
import { AddName, RemoveButton } from "../ui/controls";
import { Icon } from "../ui/icon";
import { Sortable } from "../ui/sortable";

export function FirstUnits({
  label: title = "Deploy first",
  add = "Add a unit",
  first,
  units,
  onChange,
}: {
  label?: string;
  add?: string;
  first: string[];
  units: Unit[];
  onChange: (first: string[]) => void;
}) {
  const label = (unit: string) => units.find(({ name }) => name === unit)?.label ?? unit;
  return (
    <>
      <Sortable
        label={title}
        value={first}
        name={label}
        onChange={onChange}
        render={(unit) => (
          <>
            <Icon name={unit} />
            <span className="min-w-0 flex-1 truncate">{label(unit)}</span>
            <RemoveButton
              label={`Remove ${label(unit)}`}
              onClick={() => onChange(first.filter((other) => other !== unit))}
            />
          </>
        )}
      />
      {units.length > 0 && (
        <AddName
          label={add}
          options={units
            .filter(({ name }) => !first.includes(name))
            .map(({ name, label: text }) => ({ value: name, label: text, icon: name }))}
          onAdd={(unit) => onChange([...first, unit])}
        />
      )}
    </>
  );
}
