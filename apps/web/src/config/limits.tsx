// What the bot does once something is reached.

import { useState } from "react";
import type { Action, Limit } from "../generated";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { DeleteButton } from "../ui/confirm";
import { Choice, NumberField, Row } from "../ui/controls";
import { newKey, useKeys } from "../ui/remember";
import { type Condition, Conditions, summary } from "./conditions";
import { ListCard } from "./list-card";
import type { SectionProps } from "./sections";

/** Whether something can reach it. */
export const isReal = (limit: Limit) => limit.on && summary(REACHED, limit) !== "";

const REACHED: Condition<
  "full" | "gold" | "elixir" | "dark_elixir" | "builders_busy" | "star_bonus" | "attacks" | "gained"
>[] = [
  { key: "full", name: "All storages are full" },
  { key: "gold", name: "Gold in storages ≥", icons: ["Gold"], start: 1_000_000, max: 99_999_999 },
  {
    key: "elixir",
    name: "Elixir in storages ≥",
    icons: ["Elixir"],
    start: 1_000_000,
    max: 99_999_999,
  },
  {
    key: "dark_elixir",
    name: "Dark elixir in storages ≥",
    icons: ["DarkElixir"],
    start: 10_000,
    max: 999_999,
  },
  { key: "builders_busy", name: "All builders are busy" },
  { key: "star_bonus", name: "Star bonus is done" },
  { key: "attacks", name: "Attacks today ≥", start: 100, max: 9999 },
  {
    key: "gained",
    name: "Gold + elixir won today ≥",
    icons: ["Gold", "Elixir"],
    start: 5_000_000,
    max: 999_999_999,
  },
];

const BREAK: Extract<Action, { kind: "break" }> = { kind: "break", minutes: 60 };
const ACTIONS: { value: Action["kind"]; label: string; action: Action }[] = [
  { value: "dont_attack", label: "Don't attack", action: { kind: "dont_attack" } },
  { value: "break", label: "Take a break", action: BREAK },
  { value: "tomorrow", label: "Break until tomorrow", action: { kind: "tomorrow" } },
  { value: "stop", label: "Stop this account", action: { kind: "stop" } },
];

const NEW: Limit = {
  on: true,
  full: false,
  gold: null,
  elixir: null,
  dark_elixir: null,
  builders_busy: false,
  star_bonus: false,
  attacks: 100,
  gained: null,
  action: BREAK,
};

/** What happens then. */
function name(action: Action): string {
  if (action.kind === "break") return `Break for ${action.minutes} min`;
  return ACTIONS.find(({ value }) => value === action.kind)?.label ?? "";
}

export function Limits({ config: { limits }, save }: SectionProps) {
  const [keys, setKeys] = useKeys(limits.length);
  const [open, setOpen] = useState<string | null>(null);
  const set = (next: Limit[]) => save({ limits: next });
  return (
    <>
      {limits.map((limit, i) => {
        const key = keys[i] ?? "";
        return (
          <Card key={key} flush>
            <LimitCard
              limit={limit}
              open={open === key}
              onOpen={() => setOpen(open === key ? null : key)}
              onChange={(next) => set(limits.with(i, next))}
              onRemove={() => {
                setKeys(keys.toSpliced(i, 1));
                set(limits.toSpliced(i, 1));
              }}
            />
          </Card>
        );
      })}
      {!limits.length && <p className="text-muted">No limits</p>}
      <div>
        <Button
          onClick={() => {
            const key = newKey();
            setKeys([...keys, key]);
            set([...limits, NEW]);
            setOpen(key);
          }}
        >
          Add limit
        </Button>
      </div>
    </>
  );
}

function LimitCard({
  limit,
  open,
  onOpen,
  onChange,
  onRemove,
}: {
  limit: Limit;
  open: boolean;
  onOpen: () => void;
  onChange: (limit: Limit) => void;
  onRemove: () => void;
}) {
  const { action } = limit;
  const reached = summary(REACHED, limit);
  const [lastBreak, setLastBreak] = useState(action.kind === "break" ? action : BREAK);
  return (
    <ListCard
      name={reached || "New limit"}
      about={reached ? name(action) : "Add a condition"}
      on={limit.on}
      onSwitch={(on) => onChange({ ...limit, on })}
      open={open}
      onOpen={onOpen}
    >
      <Conditions title="When all are reached" all={REACHED} values={limit} onChange={onChange} />
      <div>
        <Row label="Then">
          <Choice
            value={action.kind}
            options={ACTIONS}
            onChange={(kind) => {
              const next = ACTIONS.find(({ value }) => value === kind)?.action;
              if (action.kind === "break") setLastBreak(action);
              if (next) onChange({ ...limit, action: next.kind === "break" ? lastBreak : next });
            }}
          />
        </Row>
        {action.kind === "break" && (
          <Row label="Minutes">
            <NumberField
              value={action.minutes}
              min={5}
              max={1440}
              onChange={(minutes) => onChange({ ...limit, action: { kind: "break", minutes } })}
            />
          </Row>
        )}
      </div>
      <div>
        <DeleteButton name="this limit" label="Delete limit" onDelete={onRemove} />
      </div>
    </ListCard>
  );
}
