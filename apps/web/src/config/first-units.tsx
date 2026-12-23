// A list of units in an order, like those that are placed before all others.

import type { Unit } from "../generated";
import { AddName, RemoveButton } from "../ui/controls";
import { Sortable } from "../ui/sortable";

export function FirstUnits({
  label: title = "Place first",
  first,
  units,
  onChange,
}: {
  label?: string;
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
            <img
              src={`/api/units/${encodeURIComponent(unit)}/icon`}
              alt=""
              className="size-7 rounded object-cover object-top"
            />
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
          label="Add a unit"
          options={units
            .filter(({ name }) => !first.includes(name))
            .map(({ name, label: text }) => ({ value: name, label: text }))}
          onAdd={(unit) => onChange([...first, unit])}
        />
      )}
    </>
  );
}
