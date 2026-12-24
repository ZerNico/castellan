// Which bases are attacked: rules, tried from top to bottom.

import { useState } from "react";
import type { End, Farming, Goal, Rule } from "../generated";
import { Button } from "../ui/button";
import { SwitchCard } from "../ui/card";
import { RangeField, Row, Segments, TextField } from "../ui/controls";
import { type Condition, Conditions, summary } from "./conditions";
import { ListCard } from "./list-card";
import { PlayedBy } from "./played-by";
import type { SectionProps } from "./sections";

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
const ENDS: Condition<"no_loot" | "no_damage" | "damage" | "not_before">[] = [
  { key: "no_loot", name: "No new loot for", unit: "s", start: 30, max: 180 },
  { key: "no_damage", name: "Damage unchanged for", unit: "s", start: 20, max: 180 },
  { key: "damage", name: "Damage reached", unit: "%", start: 50, max: 100 },
  { key: "not_before", name: "But never before damage of", unit: "%", start: 50, max: 100 },
];

/** With what usually ends such an attack, because stars take longer than loot. */
const GOALS: { value: Goal; label: string; end: End }[] = [
  {
    value: "loot",
    label: "Loot",
    end: { no_loot: 30, no_damage: null, damage: null, not_before: null },
  },
  {
    value: "dark_elixir",
    label: "Dark elixir",
    end: { no_loot: 30, no_damage: null, damage: null, not_before: null },
  },
  {
    value: "stars",
    label: "Stars",
    end: { no_loot: null, no_damage: 30, damage: null, not_before: null },
  },
];

const NEW: Rule = {
  script: null,
  name: "New rule",
  on: false,
  gold: null,
  elixir: null,
  gold_and_elixir: 10_000,
  dark_elixir: null,
  full_collectors: null,
  half_full_collectors: null,
  town_hall: null,
  goal: "loot",
  sides: 2,
  end: { no_loot: 30, no_damage: null, damage: null, not_before: null },
};

export function Attacks({ config: { farming }, save }: SectionProps) {
  const { rules, rest } = farming;
  const [open, setOpen] = useState<number | null>(rules.length === 1 ? 0 : null);
  const set = (change: Partial<Farming>) => save({ farming: { ...farming, ...change } });
  const setRules = (next: Rule[]) => set({ rules: next });
  const move = (from: number, to: number) => {
    const moved = rules[from];
    if (!moved || to < 0 || to >= rules.length) return;
    setRules(rules.toSpliced(from, 1).toSpliced(to, 0, moved));
    setOpen(open === from ? to : open === to ? from : open);
  };
  return (
    <>
      <SwitchCard title="Attack bases" on={farming.on} onChange={(on) => set({ on })}>
        <Row label="Seconds between attacks">
          <RangeField value={rest} min={0} max={3600} onChange={(next) => set({ rest: next })} />
        </Row>
      </SwitchCard>
      <h2 className="mt-2 font-semibold">Which bases, the first rule that fits counts</h2>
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
  return (
    <ListCard
      name={rule.name}
      about={summary(LOOT, rule) || "Any base"}
      on={rule.on}
      onSwitch={(on) => set({ on })}
      open={open}
      onOpen={onOpen}
      onMove={onMove}
    >
      <Row label="Name">
        <span className="w-48">
          <TextField value={rule.name} onChange={(name) => set({ name })} />
        </span>
      </Row>
      <Conditions title="The base has all of this" all={LOOT} values={rule} onChange={set} />
      <PlayedBy village="home" script={rule.script} onChange={(script) => set({ script })} />
      {rule.script === null && (
        <>
          <div className="flex min-h-12 items-center justify-between gap-3">
            Go for
            <Segments
              label="Go for"
              value={rule.goal}
              options={GOALS}
              onChange={(goal) => {
                const { end } = GOALS.find(({ value }) => value === goal) ?? {};
                if (end) set({ goal: goal as Goal, end });
              }}
            />
          </div>
          <div className="flex min-h-12 items-center justify-between gap-3">
            Sides to attack from
            <Segments
              label="Sides to attack from"
              value={String(rule.sides)}
              options={["1", "2", "3", "4"].map((n) => ({ value: n, label: n }))}
              onChange={(sides) => set({ sides: Number(sides) })}
            />
          </div>
        </>
      )}
      <Conditions
        title="End the battle at the first of these"
        all={ENDS}
        values={rule.end}
        onChange={setEnd}
      />
      <div>
        <Button onClick={onRemove}>Delete rule</Button>
      </div>
    </ListCard>
  );
}
