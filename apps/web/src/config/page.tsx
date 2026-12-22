// The configs: which one, and everything it says.

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate, useParams } from "@tanstack/react-router";
import {
  AlertDialog,
  AlertDialogClose,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@ui-sdk/react/alert-dialog";
import type { Choices, Config, Named, Upgrades } from "../generated";
import {
  addConfigMutation,
  choicesOptions,
  settingsOptions,
} from "../generated/@tanstack/react-query.gen";
import { useSettings } from "../settings";
import { Button, buttonClass } from "../ui/button";
import { Card } from "../ui/card";
import { Choice, NumberField, Row, Switch, TextField } from "../ui/controls";
import { DeployOrder } from "./deploy-order";
import { Names } from "./names";

export function ConfigPage() {
  const { id } = useParams({ strict: false });
  const { settings, problem, saveConfig, removeConfig } = useSettings();
  const { data: choices } = useQuery(choicesOptions());
  const named = settings?.configs.find((c) => c.id === id) ?? settings?.configs[0];
  if (!settings || !named || !choices) return null;

  const save = (change: Partial<Config>) =>
    saveConfig(named.id, { name: named.name, config: { ...named.config, ...change } });
  return (
    <div className="grid gap-3">
      <Header
        named={named}
        configs={settings.configs}
        onRename={(name) => saveConfig(named.id, { name, config: named.config })}
        onRemove={() => removeConfig(named.id)}
      />
      {problem && (
        <p role="alert" className="text-danger">
          {problem}
        </p>
      )}
      <Sections key={named.id} config={named.config} choices={choices} save={save} />
    </div>
  );
}

function Header({
  named,
  configs,
  onRename,
  onRemove,
}: {
  named: Named;
  configs: Named[];
  onRename: (name: string) => void;
  onRemove: () => Promise<unknown>;
}) {
  const navigate = useNavigate();
  const queries = useQueryClient();
  const add = useMutation(addConfigMutation());
  const open = (id: string) => navigate({ to: "/config/$id", params: { id } });
  const copy = async () => {
    const body = { name: `${named.name} copy`, copy: named.id };
    const { id } = await add.mutateAsync({ body });
    await queries.invalidateQueries({ queryKey: settingsOptions().queryKey });
    await open(id);
  };
  return (
    <div className="flex flex-wrap items-center gap-2">
      {configs.length > 1 && (
        <Choice
          label="Config"
          value={named.id}
          options={configs.map(({ id, name }) => ({ value: id, label: name }))}
          onChange={(id) => void open(id)}
        />
      )}
      <div className="min-w-40 flex-1 sm:max-w-64">
        <TextField label="Name" value={named.name} onChange={onRename} />
      </div>
      <Button onClick={copy}>Copy</Button>
      {configs.length > 1 && (
        <AlertDialog>
          <AlertDialogTrigger className={buttonClass("plain")}>Delete</AlertDialogTrigger>
          <AlertDialogContent className="m-auto w-80 max-w-[calc(100%-2rem)] rounded-xl bg-card p-4 text-fg shadow-xl backdrop:bg-black/40">
            <AlertDialogTitle className="font-semibold">Delete {named.name}?</AlertDialogTitle>
            <AlertDialogDescription className="mt-1 text-muted">
              This can&apos;t be undone.
            </AlertDialogDescription>
            <div className="mt-4 flex justify-end gap-2">
              <AlertDialogClose className={buttonClass("plain")}>Cancel</AlertDialogClose>
              <AlertDialogClose
                className={buttonClass("danger")}
                onClick={() => void onRemove().catch(() => {})}
              >
                Delete
              </AlertDialogClose>
            </div>
          </AlertDialogContent>
        </AlertDialog>
      )}
    </div>
  );
}

function Sections({
  config: { farming, collect, upgrades },
  choices,
  save,
}: {
  config: Config;
  choices: Choices;
  save: (change: Partial<Config>) => void;
}) {
  const upgrade = (change: Partial<Upgrades>) => save({ upgrades: { ...upgrades, ...change } });
  const { buildings, research } = upgrades;
  return (
    <div className="grid items-start gap-3 lg:grid-cols-2">
      <div className="grid gap-3">
        <Card title="Farming">
          <Row label="Attack from this much gold and elixir">
            <NumberField
              value={farming.least_loot}
              min={0}
              max={99_999_999}
              onChange={(least_loot) => save({ farming: { ...farming, least_loot } })}
            />
          </Row>
        </Card>
        <Card title="Deploy order">
          <DeployOrder
            order={farming.order}
            units={choices.units}
            onChange={(order) => save({ farming: { ...farming, order } })}
          />
        </Card>
        <Card title="Collect">
          <Row label="Mines, collectors and drills">
            <Switch checked={collect.on} onChange={(on) => save({ collect: { on } })} />
          </Row>
        </Card>
      </div>
      <div className="grid gap-3">
        <Card title="Upgrades">
          <Row label="Upgrade buildings, traps and heroes">
            <Switch
              checked={buildings.on}
              onChange={(on) => upgrade({ buildings: { ...buildings, on } })}
            />
          </Row>
          {buildings.on && (
            <>
              <Row label="Place new buildings, not walls">
                <Switch
                  checked={upgrades.new_buildings}
                  onChange={(new_buildings) => upgrade({ new_buildings })}
                />
              </Row>
              <Row label="Town Hall">
                <Switch
                  checked={upgrades.town_hall}
                  onChange={(town_hall) => upgrade({ town_hall })}
                />
              </Row>
              <Names
                choice={buildings}
                names={choices.buildings}
                onChange={(next) => upgrade({ buildings: next })}
              />
            </>
          )}
        </Card>
        <Card title="Research">
          <Row label="Upgrade troops, spells and sieges">
            <Switch
              checked={research.on}
              onChange={(on) => upgrade({ research: { ...research, on } })}
            />
          </Row>
          {research.on && (
            <Names
              choice={research}
              names={choices.army}
              onChange={(next) => upgrade({ research: next })}
            />
          )}
        </Card>
      </div>
    </div>
  );
}
