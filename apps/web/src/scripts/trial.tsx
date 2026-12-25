// Tries a script in the simulator: on which base, with which army, and how it went.

import { useMutation, useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import type { Amount } from "../generated";
import { tryScriptMutation, trialsOptions } from "../generated/@tanstack/react-query.gen";
import { message } from "../settings";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { AddName, Choice, NumberField, RemoveButton, Row } from "../ui/controls";
import { Player } from "./replay";

/** `names` are all units and spells there are. */
export function Trial({ text, names }: { text: string; names: string[] }) {
  const { data: targets } = useQuery(trialsOptions());
  const attempt = useMutation(tryScriptMutation());
  const [hall, setHall] = useState(8);
  // Only once it was changed. Every Town Hall has its own.
  const [changed, setChanged] = useState<Record<number, Amount[]>>({});
  const target = targets?.find((one) => one.town_hall === hall);
  // What came out belongs to what was tried.
  const { reset } = attempt;
  useEffect(reset, [text, hall, reset]);
  if (!targets || !target) return null;
  const army = changed[hall] ?? target.army;
  const change = (next: Amount[]) => {
    reset();
    setChanged({ ...changed, [hall]: next });
  };
  const result = attempt.data;
  const free = names.filter((name) => !army.some((one) => one.name === name));
  return (
    <Card title="Test">
      <div className="grid gap-4 lg:grid-cols-[15rem_minmax(0,1fr)]">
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
                <span className="min-w-0 flex-1 truncate">{name}</span>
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
            options={free.map((name) => ({ value: name, label: name }))}
            onAdd={(name) => change([...army, { name, count: 1 }])}
          />
          <div className="mt-3">
            <Button
              variant="primary"
              disabled={!army.length}
              onClick={() =>
                attempt.mutateAsync({ body: { text, town_hall: hall, army } }).catch(() => {})
              }
            >
              Run
            </Button>
          </div>
        </div>
        <div className="grid min-w-0 content-start gap-2">
          {attempt.error && (
            <p role="alert" className="text-danger">
              {message(attempt.error)}
            </p>
          )}
          {result?.problem && (
            <p role="alert" className="text-danger">
              {result.problem}
            </p>
          )}
          {result && (
            <>
              <p className="text-lg font-semibold">
                {result.replay.outcome?.percent}%, {result.replay.outcome?.stars}{" "}
                {result.replay.outcome?.stars === 1 ? "star" : "stars"} in{" "}
                {Math.round((result.replay.outcome?.time ?? 0) / 1000)} s
              </p>
              <Player key={attempt.submittedAt} replay={result.replay} log={result.log} />
            </>
          )}
        </div>
      </div>
    </Card>
  );
}
