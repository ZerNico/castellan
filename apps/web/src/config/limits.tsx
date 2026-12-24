// What the bot does once something is reached.

import { useState } from "react";
import type { Action, Limit } from "../generated";
import { Button } from "../ui/button";
import { NumberField, Row, Segments } from "../ui/controls";
import { type Condition, Conditions, summary } from "./conditions";
import { ListCard } from "./list-card";
import type { SectionProps } from "./sections";

const REACHED: Condition<
  "full" | "gold" | "elixir" | "dark_elixir" | "builders_busy" | "attacks" | "gained"
>[] = [
  { key: "full", name: "All storages are full" },
  { key: "gold", name: "Gold in storages", start: 1_000_000, max: 99_999_999 },
  { key: "elixir", name: "Elixir in storages", start: 1_000_000, max: 99_999_999 },
  { key: "dark_elixir", name: "Dark elixir in storages", start: 10_000, max: 999_999 },
  { key: "builders_busy", name: "All builders are busy" },
  { key: "attacks", name: "Attacks today", start: 100, max: 9999 },
  { key: "gained", name: "Gold and elixir won today", start: 5_000_000, max: 999_999_999 },
];

const ACTIONS: { value: Action["kind"]; label: string; action: Action }[] = [
  { value: "dont_attack", label: "Don't attack", action: { kind: "dont_attack" } },
  { value: "break", label: "Break", action: { kind: "break", minutes: 60 } },
  { value: "stop", label: "Stop", action: { kind: "stop" } },
];

const NEW: Limit = {
  on: true,
  full: false,
  gold: null,
  elixir: null,
  dark_elixir: null,
  builders_busy: false,
  attacks: 100,
  gained: null,
  action: { kind: "break", minutes: 60 },
};

function name(action: Action): string {
  if (action.kind === "break") return `Break for ${action.minutes} min`;
  return ACTIONS.find(({ value }) => value === action.kind)?.label ?? "";
}

export function Limits({ config: { limits }, save }: SectionProps) {
  const [open, setOpen] = useState<number | null>(null);
  const set = (next: Limit[]) => save({ limits: next });
  return (
    <>
      {limits.map((limit, i) => (
        // They have no name of their own, only their place.
        <LimitCard
          key={i}
          limit={limit}
          open={open === i}
          onOpen={() => setOpen(open === i ? null : i)}
          onChange={(next) => set(limits.with(i, next))}
          onRemove={() => {
            set(limits.toSpliced(i, 1));
            setOpen(null);
          }}
        />
      ))}
      {!limits.length && <p className="text-muted">It plays for as long as it may</p>}
      <div>
        <Button
          onClick={() => {
            set([...limits, NEW]);
            setOpen(limits.length);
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
  return (
    <ListCard
      name={name(action)}
      about={summary(REACHED, limit) || "No condition yet"}
      on={limit.on}
      onSwitch={(on) => onChange({ ...limit, on })}
      open={open}
      onOpen={onOpen}
    >
      <Conditions
        title="Once all of this is reached"
        all={REACHED}
        values={limit}
        onChange={onChange}
      />
      <div>
        <div className="flex min-h-12 items-center justify-between gap-3">
          Then
          <Segments
            label="Then"
            value={action.kind}
            options={ACTIONS}
            onChange={(kind) => {
              const next = ACTIONS.find(({ value }) => value === kind);
              if (next) onChange({ ...limit, action: next.action });
            }}
          />
        </div>
        {action.kind === "break" && (
          <Row label="Minutes, while other accounts play">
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
        <Button onClick={onRemove}>Delete limit</Button>
      </div>
    </ListCard>
  );
}
