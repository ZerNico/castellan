// Puts an army together: heroes, and how many of each unit and spell.

import { MinusIcon, PlusIcon } from "lucide-react";
import { useState } from "react";
import type { Part, PartKind } from "../generated";
import { AddName, NumberField, TextField } from "../ui/controls";
import { Icon } from "../ui/icon";
import { addressOf, readArmy, readLink, withCount } from "./army-link";

/** The game has room for four. */
const HEROES = 4;
const MOST = 400;

const GROUPS: { kind: Exclude<PartKind, "hero">; name: string; add: string }[] = [
  { kind: "troop", name: "Troops", add: "Add a troop" },
  { kind: "spell", name: "Spells", add: "Add a spell" },
  { kind: "siege", name: "Siege machines", add: "Add a siege machine" },
];

export function ArmyEditor({
  code,
  parts,
  onChange,
}: {
  code: string;
  parts: Part[];
  onChange: (code: string) => void;
}) {
  const [wrong, setWrong] = useState(false);
  const army = readArmy(code, parts);
  const heroes = army.filter(({ kind }) => kind === "hero").map(({ id }) => id);
  // An army can't be empty, so the last one stays.
  const set = (kind: PartKind, id: number, count: number) => {
    const next = withCount(code, { kind, id, count });
    if (next) onChange(next);
  };
  return (
    <div className="grid gap-4 pt-3">
      <div>
        <TextField
          label="Army link"
          value={addressOf(code)}
          onChange={(text) => {
            const next = readLink(text);
            setWrong(next === null);
            if (next) onChange(next);
          }}
        />
        <p className={`mt-1 ${wrong ? "text-danger" : "text-muted"}`}>
          {wrong
            ? "That isn't an army link"
            : "Paste a link here, or choose below. The last ones that don't fit are left out."}
        </p>
      </div>
      <div className="flex flex-wrap gap-2" role="group" aria-label="Heroes">
        {parts
          .filter(({ kind }) => kind === "hero")
          .map(({ id, name, label }) => {
            const on = heroes.includes(id);
            return (
              <button
                key={id}
                type="button"
                aria-pressed={on}
                aria-label={label}
                title={label}
                disabled={!on && heroes.length >= HEROES}
                onClick={() => set("hero", id, on ? 0 : 1)}
                className="rounded-xl border border-line p-1.5 opacity-45 grayscale hover:opacity-80 aria-pressed:border-accent aria-pressed:bg-tint aria-pressed:opacity-100 aria-pressed:grayscale-0"
              >
                <Icon name={name} large />
              </button>
            );
          })}
      </div>
      {GROUPS.map(({ kind, name, add }) => {
        const all = parts.filter((part) => part.kind === kind);
        const own = army.filter((one) => one.kind === kind);
        const room = own.reduce(
          (sum, { id, count }) => sum + count * (all.find((part) => part.id === id)?.space ?? 0),
          0,
        );
        return (
          <section key={kind}>
            <h3 className="flex justify-between text-muted">
              {name}
              <span>{room > 0 && `${room} ${kind === "siege" ? "in all" : "space"}`}</span>
            </h3>
            <ul>
              {own.map(({ id, count }) => {
                const part = all.find((one) => one.id === id);
                const label = part?.label ?? "Unknown";
                return (
                  <li
                    key={id}
                    className="flex min-h-12 items-center gap-2 border-t border-line first:border-0"
                  >
                    <Icon name={part?.name ?? ""} />
                    <span className="min-w-0 flex-1 truncate">{label}</span>
                    <Step
                      label={`One ${label} less`}
                      onClick={() => set(kind, id, count - 1)}
                      Icon={MinusIcon}
                    />
                    <NumberField
                      label={label}
                      value={count}
                      min={0}
                      max={MOST}
                      onChange={(next) => set(kind, id, next)}
                    />
                    <Step
                      label={`One ${label} more`}
                      onClick={() => set(kind, id, Math.min(MOST, count + 1))}
                      Icon={PlusIcon}
                    />
                  </li>
                );
              })}
            </ul>
            <AddName
              label={add}
              options={all
                .filter((part) => !own.some(({ id }) => id === part.id))
                .map((part) => ({ value: String(part.id), label: part.label, icon: part.name }))}
              onAdd={(id) => set(kind, Number(id), 1)}
            />
          </section>
        );
      })}
    </div>
  );
}

function Step({
  label,
  Icon: Sign,
  onClick,
}: {
  label: string;
  Icon: typeof PlusIcon;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      onClick={onClick}
      className="grid size-9 shrink-0 place-items-center rounded-lg text-muted hover:bg-page hover:text-fg"
    >
      <Sign aria-hidden="true" className="size-4" />
    </button>
  );
}
