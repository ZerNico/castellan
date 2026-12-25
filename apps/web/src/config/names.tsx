// What's upgraded first, in order, and what never is. The rest goes as the game suggests.

import type { ReactNode } from "react";
import type { Choice } from "../generated";
import { AddName, RemoveButton } from "../ui/controls";
import { Icon } from "../ui/icon";
import { Sortable } from "../ui/sortable";

const without = (list: string[], name: string) => list.filter((other) => other !== name);

export function Names({
  choice,
  names,
  onChange,
}: {
  choice: Choice;
  names: string[];
  onChange: (choice: Choice) => void;
}) {
  const { first, never } = choice;
  const free = names
    .filter((name) => !first.includes(name) && !never.includes(name))
    .map((name) => ({ value: name, label: name, icon: name }));
  // They have a card of their own.
  const others = free.filter(({ value }) => value !== "Wall");
  return (
    <>
      <Part title="Priority">
        <Sortable
          label="First"
          value={first}
          name={(name) => name}
          onChange={(next) => onChange({ ...choice, first: next })}
          render={(name) => (
            <Name
              name={name}
              onRemove={() => onChange({ ...choice, first: without(first, name) })}
            />
          )}
        />
        <AddName
          label="Add priority"
          options={free}
          onAdd={(name) => onChange({ ...choice, first: [...first, name] })}
        />
      </Part>
      <Part title="Never upgrade">
        <ul>
          {never.map((name) => (
            <li
              key={name}
              className="flex min-h-11 items-center gap-2 border-t border-line first:border-0"
            >
              <Name
                name={name}
                onRemove={() => onChange({ ...choice, never: without(never, name) })}
              />
            </li>
          ))}
        </ul>
        <AddName
          label="Add exclusion"
          options={others}
          onAdd={(name) => onChange({ ...choice, never: [...never, name] })}
        />
      </Part>
    </>
  );
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="border-t border-line py-3 first:border-0 last:pb-0">
      <h3 className="text-muted">{title}</h3>
      {children}
    </div>
  );
}

function Name({ name, onRemove }: { name: string; onRemove: () => void }) {
  return (
    <>
      <Icon name={name} />
      <span className="min-w-0 flex-1 truncate">{name}</span>
      <RemoveButton label={`Remove ${name}`} onClick={onRemove} />
    </>
  );
}
