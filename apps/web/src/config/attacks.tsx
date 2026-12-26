// Which bases are attacked: rules, tried from top to bottom.

import { useState } from "react";
import type { End, Farming, Goal, Rule } from "../generated";
import { Button } from "../ui/button";
import { SwitchCard } from "../ui/card";
import { DeleteButton } from "../ui/confirm";
import {
  GroupRow,
  OptionalNumberField,
  RangeField,
  Row,
  Segments,
  Switch,
  TextField,
} from "../ui/controls";
import { newKey, useKeys } from "../ui/remember";
import { Sortable } from "../ui/sortable";
import { type Condition, Conditions, summary } from "./conditions";
import { ListCard } from "./list-card";
import { PlayedBy } from "./played-by";
import type { SectionProps } from "./sections";

const LOOT: Condition<
  "gold_and_elixir" | "gold" | "elixir" | "dark_elixir" | "full_collectors" | "half_full_collectors"
>[] = [
  {
    key: "gold_and_elixir",
    name: "Gold + elixir ≥",
    icons: ["Gold", "Elixir"],
    start: 200_000,
    max: 99_999_999,
  },
  { key: "gold", name: "Gold ≥", icons: ["Gold"], start: 100_000, max: 99_999_999 },
  { key: "elixir", name: "Elixir ≥", icons: ["Elixir"], start: 100_000, max: 99_999_999 },
  {
    key: "dark_elixir",
    name: "Dark elixir ≥",
    icons: ["DarkElixir"],
    start: 1000,
    max: 999_999,
  },
  {
    key: "full_collectors",
    name: "Full collectors ≥",
    icons: ["Elixir Collector"],
    start: 2,
    max: 9,
  },
  {
    key: "half_full_collectors",
    name: "Half full collectors ≥",
    icons: ["Elixir Collector"],
    start: 3,
    max: 9,
  },
];
const ENDS: Condition<"no_loot" | "no_damage" | "loot_left" | "damage" | "star" | "seconds">[] = [
  { key: "no_loot", name: "No new loot for", unit: "s", start: 30, max: 180 },
  {
    key: "loot_left",
    name: "Gold + elixir left ≤",
    icons: ["Gold", "Elixir"],
    start: 50_000,
    max: 99_999_999,
  },
  { key: "no_damage", name: "No new damage for", unit: "s", start: 20, max: 180 },
  { key: "damage", name: "Damage reached", unit: "%", start: 50, max: 100 },
  { key: "star", name: "First star" },
  { key: "seconds", name: "Battle time", unit: "s", start: 120, max: 180 },
];

/** Nothing ends it but the game. */
const NEVER: End = {
  no_loot: null,
  no_damage: null,
  loot_left: null,
  damage: null,
  star: false,
  seconds: null,
  not_before: null,
};

/** With what usually ends such an attack, because stars take longer than loot. */
const GOALS: { value: Goal; label: string; end: End }[] = [
  { value: "loot", label: "Loot", end: { ...NEVER, no_loot: 30 } },
  { value: "dark_elixir", label: "Dark elixir", end: { ...NEVER, no_loot: 30 } },
  { value: "stars", label: "Stars", end: { ...NEVER, no_damage: 30 } },
];

const NEW: Rule = {
  script: null,
  name: "New rule",
  on: true,
  any: false,
  gold: null,
  elixir: null,
  gold_and_elixir: 200_000,
  dark_elixir: null,
  full_collectors: null,
  half_full_collectors: null,
  town_hall: null,
  town_hall_from: null,
  goal: "loot",
  sides: 2,
  end: { ...NEVER, no_loot: 30 },
};

export function Attacks({ config: { farming }, save }: SectionProps) {
  const { rules, rest } = farming;
  const [keys, setKeys] = useKeys(rules.length);
  const [open, setOpen] = useState<string | null>(rules.length === 1 ? (keys[0] ?? null) : null);
  const set = (change: Partial<Farming>) => save({ farming: { ...farming, ...change } });
  const setRules = (next: Rule[]) => set({ rules: next });
  return (
    <>
      <SwitchCard title="Attack bases" on={farming.on} onChange={(on) => set({ on })}>
        <Row label="Seconds between attacks">
          <RangeField
            label="Seconds between attacks"
            value={rest}
            min={0}
            max={3600}
            onChange={(next) => set({ rest: next })}
          />
        </Row>
        <Row label="Ignore loot of full storages">
          <Switch
            checked={farming.only_what_fits}
            onChange={(only_what_fits) => set({ only_what_fits })}
          />
        </Row>
        <Row label="Ignore loot after (skipped)">
          <OptionalNumberField
            value={farming.any_after}
            min={1}
            max={500}
            empty="Off"
            onChange={(any_after) => set({ any_after })}
          />
        </Row>
      </SwitchCard>
      <SwitchCard title="Ranked battles" on={farming.ranked} onChange={(ranked) => set({ ranked })}>
        <Row label="Army">
          <span className="text-muted">Set in the game</span>
        </Row>
        <PlayedBy
          village="home"
          none="Same as rules"
          script={farming.ranked_script}
          onChange={(ranked_script) => set({ ranked_script })}
        />
      </SwitchCard>
      <h3 className="mt-2 font-semibold">Rules, checked from top to bottom</h3>
      <Sortable
        label="Rules"
        cards
        value={keys}
        name={(key) => rules[keys.indexOf(key)]?.name ?? ""}
        onChange={(next) => {
          setKeys(next);
          setRules(next.flatMap((key) => rules[keys.indexOf(key)] ?? []));
        }}
        render={(key) => {
          const i = keys.indexOf(key);
          const rule = rules[i];
          if (!rule) return null;
          return (
            <RuleCard
              rule={rule}
              open={open === key}
              onOpen={() => setOpen(open === key ? null : key)}
              onChange={(next) => setRules(rules.with(i, next))}
              onRemove={() => {
                setKeys(keys.toSpliced(i, 1));
                setRules(rules.toSpliced(i, 1));
              }}
            />
          );
        }}
      />
      {farming.on && !rules.some(({ on }) => on) && (
        <p className="text-muted">
          {farming.ranked
            ? "No active rule, only ranked battles"
            : "No active rule, nothing is attacked"}
        </p>
      )}
      <div>
        <Button
          onClick={() => {
            const key = newKey();
            setKeys([...keys, key]);
            setRules([...rules, NEW]);
            setOpen(key);
          }}
        >
          Add rule
        </Button>
      </div>
    </>
  );
}

/** Which bases a rule attacks, in a line. */
function about(rule: Rule): string {
  const { town_hall_from: from, town_hall: to } = rule;
  const loot = summary(LOOT, rule, rule.any ? " or " : ", ");
  const hall =
    from !== null && to !== null
      ? `Town Hall ${from} – ${to}`
      : from !== null
        ? `Town Hall ≥ ${from}`
        : to !== null && `Town Hall ≤ ${to}`;
  return [hall, loot].filter(Boolean).join(", ") || "Any base";
}

function RuleCard({
  rule,
  open,
  onOpen,
  onChange,
  onRemove,
}: {
  rule: Rule;
  open: boolean;
  onOpen: () => void;
  onChange: (rule: Rule) => void;
  onRemove: () => void;
}) {
  const set = (change: Partial<Rule>) => onChange({ ...rule, ...change });
  const setEnd = (change: Partial<End>) => set({ end: { ...rule.end, ...change } });
  return (
    <ListCard
      name={rule.name}
      about={about(rule)}
      on={rule.on}
      onSwitch={(on) => set({ on })}
      open={open}
      onOpen={onOpen}
      beside
    >
      <Row label="Name">
        <span className="w-48">
          <TextField value={rule.name} onChange={(name) => set({ name })} />
        </span>
      </Row>
      <Row label="Town Hall">
        <span className="flex items-center gap-1.5">
          <OptionalNumberField
            label="Town Hall, at least"
            value={rule.town_hall_from}
            min={1}
            max={rule.town_hall ?? 30}
            empty="Any"
            onChange={(town_hall_from) => set({ town_hall_from })}
          />
          –
          <OptionalNumberField
            label="Town Hall, at most"
            value={rule.town_hall}
            min={rule.town_hall_from ?? 1}
            max={30}
            empty="Any"
            onChange={(town_hall) => set({ town_hall })}
          />
        </span>
      </Row>
      <Conditions
        title="Attack if"
        any={rule.any}
        onAny={(any) => set({ any })}
        all={LOOT}
        values={rule}
        onChange={set}
      />
      <PlayedBy village="home" script={rule.script} onChange={(script) => set({ script })} />
      {rule.script === null && (
        <>
          <GroupRow label="Target">
            <Segments
              label="Target"
              value={rule.goal}
              options={GOALS}
              onChange={(value) => {
                const next = GOALS.find((goal) => goal.value === value);
                if (!next) return;
                // Its usual end comes along, unless the user has one of their own.
                const usual = GOALS.find((goal) => goal.value === rule.goal)?.end;
                const own =
                  rule.end.not_before !== null ||
                  ENDS.some(({ key }) => rule.end[key] !== usual?.[key]);
                set({ goal: next.value, end: own ? rule.end : next.end });
              }}
            />
          </GroupRow>
          <GroupRow label="Attack sides">
            <Segments
              label="Attack sides"
              value={String(rule.sides)}
              options={["1", "2", "3", "4"].map((n) => ({ value: n, label: n }))}
              onChange={(sides) => set({ sides: Number(sides) })}
            />
          </GroupRow>
        </>
      )}
      <Conditions
        title="End battle when any matches"
        all={ENDS}
        values={rule.end}
        onChange={setEnd}
      />
      {ENDS.some(({ key }) => rule.end[key]) && (
        <Row label="Never end below damage (%)">
          <OptionalNumberField
            value={rule.end.not_before}
            min={1}
            max={100}
            empty="Off"
            onChange={(not_before) => setEnd({ not_before })}
          />
        </Row>
      )}
      <div>
        <DeleteButton name={rule.name} label="Delete rule" onDelete={onRemove} />
      </div>
    </ListCard>
  );
}
