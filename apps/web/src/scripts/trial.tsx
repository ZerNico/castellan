// Tries a script in the simulator: on which base, with which army, and how it went.

import { useMutation, useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import type { Amount } from "../generated";
import {
  choicesOptions,
  tryScriptMutation,
  trialsOptions,
} from "../generated/@tanstack/react-query.gen";
import { Card } from "../ui/card";
import { AddName, Choice, NumberField, RemoveButton, Row } from "../ui/controls";
import { Icon } from "../ui/icon";
import { Player } from "./replay";
import { Result, RunButton } from "./result";

export function Trial({ text }: { text: string }) {
  const { data: choices } = useQuery(choicesOptions());
  const { data: targets } = useQuery(trialsOptions());
  const attempt = useMutation(tryScriptMutation());
  const [hall, setHall] = useState(8);
  // Only once it was changed. Every Town Hall has its own.
  const [changed, setChanged] = useState<Record<number, Amount[]>>({});
  const target = targets?.find((one) => one.town_hall === hall);
  // What came out belongs to what was tried.
  const { reset } = attempt;
  useEffect(reset, [text, hall, reset]);
  if (!targets || !target || !choices) return null;
  const army = changed[hall] ?? target.army;
  const change = (next: Amount[]) => {
    reset();
    setChanged({ ...changed, [hall]: next });
  };
  const result = attempt.data;
  const free = choices.parts.filter(({ name }) => !army.some((one) => one.name === name));
  const labelOf = (name: string) => choices.parts.find((part) => part.name === name)?.label ?? name;
  return (
    <Card title="Test">
      <div className="grid gap-4 lg:grid-cols-[17rem_minmax(0,1fr)]">
        <div>
          <Row label="Base">
            <Choice
              value={String(hall)}
              options={targets.map(({ town_hall }) => ({
                value: String(town_hall),
                label: `Town Hall ${town_hall}`,
              }))}
              onChange={(next) => setHall(Number(next))}
            />
          </Row>
          <ul aria-label="Army" className="border-t border-line">
            {army.map(({ name, count }) => (
              <li key={name} className="flex min-h-11 items-center gap-1.5">
                <Icon name={name} small />
                <span className="min-w-0 flex-1 truncate">{labelOf(name)}</span>
                <div className="shrink-0">
                  <NumberField
                    label={`How many ${name}`}
                    value={count}
                    min={1}
                    max={300}
                    onChange={(next) =>
                      change(army.map((one) => (one.name === name ? { name, count: next } : one)))
                    }
                  />
                </div>
                <RemoveButton
                  label={`Remove ${name}`}
                  onClick={() => change(army.filter((one) => one.name !== name))}
                />
              </li>
            ))}
          </ul>
          <AddName
            label="Add to the army"
            options={free.map(({ name, label }) => ({ value: name, label, icon: name }))}
            onAdd={(name) => change([...army, { name, count: 1 }])}
          />
          <RunButton
            disabled={!army.length}
            onClick={() => {
              attempt.mutateAsync({ body: { text, town_hall: hall, army } }).catch(() => {});
            }}
          />
        </div>
        <Result error={attempt.error} problem={result?.problem} outcome={result?.replay.outcome}>
          {result && <Player key={attempt.submittedAt} replay={result.replay} log={result.log} />}
        </Result>
      </div>
    </Card>
  );
}
