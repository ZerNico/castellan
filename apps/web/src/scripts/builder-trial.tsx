// Tries a script for the Builder Base in the simulator, in both of the opponent's villages.

import { useMutation, useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { BuilderArmy } from "../config/builder-army";
import type { BuilderArmy as Army } from "../generated";
import {
  builderTrialsOptions,
  choicesOptions,
  tryBuilderScriptMutation,
} from "../generated/@tanstack/react-query.gen";
import { Card } from "../ui/card";
import { Choice, Row, Segments } from "../ui/controls";
import { Player } from "./replay";
import { Result, RunButton } from "./result";

export function BuilderTrial({ text }: { text: string }) {
  const { data: choices } = useQuery(choicesOptions());
  const { data: targets } = useQuery(builderTrialsOptions());
  const attempt = useMutation(tryBuilderScriptMutation());
  const [hall, setHall] = useState(8);
  // Only once it was changed. Every Builder Hall has its own.
  const [changed, setChanged] = useState<Record<number, Army>>({});
  const [shown, setShown] = useState("0");
  const target = targets?.find((one) => one.builder_hall === hall);
  // What came out belongs to what was tried.
  const { reset } = attempt;
  useEffect(reset, [text, hall, reset]);
  if (!targets || !target || !choices) return null;
  const army = changed[hall] ?? target.army;
  const run = () => {
    setShown("0");
    attempt.mutateAsync({ body: { text, builder_hall: hall, army } }).catch(() => {});
  };
  const result = attempt.data;
  const village = result?.villages[Number(shown)];
  return (
    <Card title="Test">
      <div className="grid gap-4 lg:grid-cols-[17rem_minmax(0,1fr)]">
        <div>
          <Row label="Base">
            <Choice
              value={String(hall)}
              options={targets.map(({ builder_hall }) => ({
                value: String(builder_hall),
                label: `Builder Hall ${builder_hall}`,
              }))}
              onChange={(next) => setHall(Number(next))}
            />
          </Row>
          {/* Above the army, which is long. */}
          <div className="mb-4">
            <RunButton onClick={run} disabled={attempt.isPending} />
          </div>
          <BuilderArmy
            army={army}
            heroes={choices.builder_heroes}
            units={choices.builder_troops}
            places={target.places}
            onChange={(next) => {
              reset();
              setChanged({ ...changed, [hall]: next });
            }}
          />
        </div>
        <Result
          error={attempt.error}
          problem={result?.problem}
          outcome={
            result && {
              percent: result.percent,
              stars: result.stars,
              time: result.villages.reduce((sum, one) => sum + (one.replay.outcome?.time ?? 0), 0),
            }
          }
        >
          {result && result.villages.length > 1 && (
            <div className="flex">
              <Segments
                label="Village"
                value={shown}
                options={result.villages.map((_, i) => ({
                  value: String(i),
                  label: `Village ${i + 1}`,
                }))}
                onChange={setShown}
              />
            </div>
          )}
          {village && (
            <Player
              key={`${attempt.submittedAt} ${shown}`}
              replay={village.replay}
              log={village.log}
            />
          )}
        </Result>
      </div>
    </Card>
  );
}
