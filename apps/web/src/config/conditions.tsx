// Conditions that only count once they're added, most of them with a number.

import { Add, NumberField, RemoveButton, Segments } from "../ui/controls";
import { number } from "../ui/format";
import { Icon } from "../ui/icon";

export type Condition<Key extends string> = {
  key: Key;
  name: string;
  unit?: string;
  /** The game's names of what it's about. */
  icons?: string[];
  /** What it starts with and the most it can be. Without, it holds or it doesn't. */
  start?: number;
  max?: number;
};

/** `null` and `false` are the ones that don't count. */
type Values<Key extends string> = Record<Key, number | boolean | null>;

const isSet = (value: number | boolean | null) => value !== null && value !== false;

/** Those that count, in a line. */
export function summary<Key extends string>(
  all: Condition<Key>[],
  values: Values<Key>,
  between = ", ",
): string {
  const parts = all.flatMap(({ key, name, unit = "" }) => {
    const value = values[key];
    if (!isSet(value)) return [];
    return [typeof value === "number" ? `${name} ${number(value)}${unit && ` ${unit}`}` : name];
  });
  return parts.join(between);
}

export function Conditions<Key extends string, All extends Values<Key>>({
  title,
  any,
  onAny,
  all,
  values,
  onChange,
}: {
  title: string;
  /** Whether one of them is enough, if the user can choose that. */
  any?: boolean;
  onAny?: (any: boolean) => void;
  all: Condition<Key>[];
  values: All;
  onChange: (change: All) => void;
}) {
  const change = (key: Key, value: number | boolean | null) =>
    onChange({ ...values, [key]: value });
  const missing = all.filter(({ key }) => !isSet(values[key]));
  return (
    <div>
      {onAny ? (
        <div className="mt-3 mb-1 flex items-center justify-between gap-3">
          <h3 className="text-muted">{title}</h3>
          <Segments
            label="Conditions"
            value={any ? "any" : "all"}
            options={[
              { value: "all", label: "All match" },
              { value: "any", label: "Any matches" },
            ]}
            onChange={(next) => onAny(next === "any")}
          />
        </div>
      ) : (
        <h3 className="text-muted">{title}</h3>
      )}
      {all.map(({ key, name, unit, icons = [], start, max = 0 }) => {
        const value = values[key];
        if (!isSet(value)) return null;
        return (
          <div
            key={key}
            className="flex min-h-12 items-center gap-2 border-b border-line last:border-0"
          >
            <span className="flex min-w-0 flex-1 items-center gap-2">
              {icons.map((icon) => (
                <Icon key={icon} name={icon} small />
              ))}
              {name}
            </span>
            {typeof value === "number" && (
              <>
                <NumberField
                  label={name}
                  value={value}
                  min={1}
                  max={max}
                  onChange={(next) => change(key, next)}
                />
                {unit && <span className="w-3 text-muted">{unit}</span>}
              </>
            )}
            <RemoveButton
              label={`Remove ${name}`}
              onClick={() => change(key, start === undefined ? false : null)}
            />
          </div>
        );
      })}
      <Add
        label="Add condition"
        options={missing.map(({ key, name }) => ({ value: key, label: name }))}
        onAdd={(key) => {
          const added = all.find((one) => one.key === key);
          if (added) change(added.key, added.start ?? true);
        }}
      />
    </div>
  );
}
