// Which bases are attacked: rules, tried from top to bottom.

import { ChevronDownIcon, ChevronUpIcon } from "lucide-react";
import { useState } from "react";
import type { End, Farming as Settings, Rule } from "../generated";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { Add, NumberField, RemoveButton, Row, Switch, TextField } from "../ui/controls";
import { number } from "../ui/format";
import type { SectionProps } from "./sections";

/** A number that only counts if it's there. */
type Condition<Key extends string> = {
  key: Key;
  name: string;
  unit?: string;
  /** What it starts with. */
  start: number;
  max: number;
};

const LOOT: Condition<
  | "gold_and_elixir"
  | "gold"
  | "elixir"
  | "dark_elixir"
  | "full_collectors"
  | "half_full_collectors"
  | "town_hall"
>[] = [
  { key: "gold_and_elixir", name: "Gold and elixir at least", start: 6000, max: 99_999_999 },
  { key: "gold", name: "Gold at least", start: 5000, max: 99_999_999 },
  { key: "elixir", name: "Elixir at least", start: 5000, max: 99_999_999 },
  { key: "dark_elixir", name: "Dark elixir at least", start: 500, max: 999_999 },
  { key: "full_collectors", name: "Full elixir collectors at least", start: 2, max: 9 },
  {
    key: "half_full_collectors",
    name: "Half full elixir collectors at least",
    start: 3,
    max: 9,
  },
  { key: "town_hall", name: "Town Hall at most", start: 10, max: 30 },
];
const ENDS: Condition<"no_loot" | "no_damage" | "damage">[] = [
  { key: "no_loot", name: "No new loot for", unit: "s", start: 30, max: 180 },
  { key: "no_damage", name: "Damage unchanged for", unit: "s", start: 20, max: 180 },
  { key: "damage", name: "Damage reached", unit: "%", start: 50, max: 100 },
];
const FIRST: Condition<"not_before">[] = [
  { key: "not_before", name: "Damage at least", unit: "%", start: 50, max: 100 },
];

const NEW: Rule = {
  name: "New rule",
  on: false,
  gold: null,
  elixir: null,
  gold_and_elixir: 10_000,
  dark_elixir: null,
  full_collectors: null,
  half_full_collectors: null,
  town_hall: null,
  sides: 2,
  end: { no_loot: 30, no_damage: null, damage: null, not_before: null },
};

export function Farming({ config: { farming }, save }: SectionProps) {
  const { rules, rest } = farming;
  const [open, setOpen] = useState<number | null>(rules.length === 1 ? 0 : null);
  const set = (change: Partial<Settings>) => save({ farming: { ...farming, ...change } });
  const setRules = (next: Rule[]) => set({ rules: next });
  const move = (from: number, to: number) => {
    const moved = rules[from];
    if (!moved || to < 0 || to >= rules.length) return;
    setRules(rules.toSpliced(from, 1).toSpliced(to, 0, moved));
    setOpen(open === from ? to : open === to ? from : open);
  };
  return (
    <>
      <Card>
        <Row label="Attack">
          <Switch checked={farming.on} onChange={(on) => set({ on })} />
        </Row>
        <Row label="Seconds between attacks">
          <span className="flex items-center gap-1.5">
            <NumberField
              label="At least"
              value={rest.from}
              min={0}
              max={3600}
              onChange={(from) => set({ rest: { from, to: Math.max(from, rest.to) } })}
            />
            –
            <NumberField
              label="At most"
              value={rest.to}
              min={0}
              max={3600}
              onChange={(to) => set({ rest: { from: Math.min(rest.from, to), to } })}
            />
          </span>
        </Row>
      </Card>
      <h2 className="mt-2 font-semibold">Attack a base that fits one of these</h2>
      {rules.map((rule, i) => (
        <RuleCard
          // Rules have no name of their own that stays, only their place.
          key={i}
          rule={rule}
          open={open === i}
          onOpen={() => setOpen(open === i ? null : i)}
          onChange={(next) => setRules(rules.with(i, next))}
          onMove={rules.length > 1 ? (by) => move(i, i + by) : undefined}
          onRemove={() => {
            setRules(rules.toSpliced(i, 1));
            setOpen(null);
          }}
        />
      ))}
      {!rules.length && <p className="text-muted">Without a rule nothing is attacked</p>}
      <div>
        <Button
          onClick={() => {
            setRules([...rules, NEW]);
            setOpen(rules.length);
          }}
        >
          Add rule
        </Button>
      </div>
    </>
  );
}

function summary(rule: Rule): string {
  const least = LOOT.flatMap(({ key, name }) => {
    const value = rule[key];
    return value === null ? [] : [`${name} ${number(value)}`];
  });
  return least.length ? least.join(", ") : "Any base";
}

function RuleCard({
  rule,
  open,
  onOpen,
  onChange,
  onMove,
  onRemove,
}: {
  rule: Rule;
  open: boolean;
  onOpen: () => void;
  onChange: (rule: Rule) => void;
  onMove?: (by: -1 | 1) => void;
  onRemove: () => void;
}) {
  const set = (change: Partial<Rule>) => onChange({ ...rule, ...change });
  const setEnd = (change: Partial<End>) => set({ end: { ...rule.end, ...change } });
  const small = "grid size-9 place-items-center rounded-lg text-muted hover:bg-page hover:text-fg";
  return (
    <section className="rounded-xl border border-line bg-card">
      <div className="flex items-center gap-3 p-3.5">
        <Switch label={`Use ${rule.name}`} checked={rule.on} onChange={(on) => set({ on })} />
        <button
          type="button"
          aria-expanded={open}
          onClick={onOpen}
          className="min-w-0 flex-1 rounded text-left"
        >
          <span className="block truncate font-semibold">{rule.name}</span>
          <span className="block truncate text-muted">{summary(rule)}</span>
        </button>
        {onMove && (
          <span className="flex">
            <button type="button" aria-label="Move up" onClick={() => onMove(-1)} className={small}>
              <ChevronUpIcon aria-hidden="true" className="size-4" />
            </button>
            <button
              type="button"
              aria-label="Move down"
              onClick={() => onMove(1)}
              className={small}
            >
              <ChevronDownIcon aria-hidden="true" className="size-4" />
            </button>
          </span>
        )}
      </div>
      {open && (
        <div className="grid gap-4 border-t border-line p-3.5">
          <Row label="Name">
            <span className="w-48">
              <TextField value={rule.name} onChange={(name) => set({ name })} />
            </span>
          </Row>
          <Conditions title="The base has all of these" all={LOOT} values={rule} onChange={set} />
          <div>
            <h3 className="text-muted">Then</h3>
            <Row label="Attack from this many sides">
              <NumberField
                value={rule.sides}
                min={1}
                max={4}
                onChange={(sides) => set({ sides })}
              />
            </Row>
          </div>
          <Conditions
            title="End the battle at the first of these"
            all={ENDS}
            values={rule.end}
            onChange={setEnd}
          />
          <Conditions title="But not before" all={FIRST} values={rule.end} onChange={setEnd} />
          <div>
            <Button onClick={onRemove}>Delete rule</Button>
          </div>
        </div>
      )}
    </section>
  );
}

function Conditions<Key extends string>({
  title,
  all,
  values,
  onChange,
}: {
  title: string;
  all: Condition<Key>[];
  values: Record<Key, number | null>;
  onChange: (change: Record<Key, number | null>) => void;
}) {
  const change = (key: Key, value: number | null) => onChange({ ...values, [key]: value });
  const missing = all.filter(({ key }) => values[key] === null);
  return (
    <div>
      <h3 className="text-muted">{title}</h3>
      {all.map(({ key, name, unit, max }) => {
        const value = values[key];
        if (value === null) return null;
        return (
          <div
            key={key}
            className="flex min-h-12 items-center gap-2 border-b border-line last:border-0"
          >
            <span className="flex-1">{name}</span>
            <NumberField
              label={name}
              value={value}
              min={1}
              max={max}
              onChange={(next) => change(key, next)}
            />
            <span className="w-4 text-muted">{unit}</span>
            <RemoveButton label={`Remove ${name}`} onClick={() => change(key, null)} />
          </div>
        );
      })}
      <Add
        label="Add condition"
        options={missing.map(({ key, name }) => ({ value: key, label: name }))}
        onAdd={(key) => {
          const added = all.find((one) => one.key === key);
          if (added) change(added.key, added.start);
        }}
      />
    </div>
  );
}
