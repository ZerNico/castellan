// What's upgraded first, in order, and what never is.

import type { Choice } from "../generated";
import { Card } from "../ui/card";
import { AddName, RemoveButton } from "../ui/controls";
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
    .map((name) => ({ value: name, label: name }));
  return (
    <>
      <Card title="First">
        <Sortable
          label="First"
          value={first}
          name={(name) => name}
          onChange={(next) => onChange({ ...choice, first: next })}
          render={(name) => (
            <>
              <span className="min-w-0 flex-1 truncate">{name}</span>
              <RemoveButton
                label={`Remove ${name}`}
                onClick={() => onChange({ ...choice, first: without(first, name) })}
              />
            </>
          )}
        />
        <AddName
          label="Add to first"
          options={free}
          onAdd={(name) => onChange({ ...choice, first: [...first, name] })}
        />
      </Card>
      <Card title="Never">
        <ul>
          {never.map((name) => (
            <li
              key={name}
              className="flex min-h-11 items-center border-t border-line first:border-0"
            >
              <span className="min-w-0 flex-1 truncate">{name}</span>
              <RemoveButton
                label={`Remove ${name}`}
                onClick={() => onChange({ ...choice, never: without(never, name) })}
              />
            </li>
          ))}
        </ul>
        <AddName
          label="Add to never"
          options={free}
          onAdd={(name) => onChange({ ...choice, never: [...never, name] })}
        />
      </Card>
    </>
  );
}
