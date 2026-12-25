// What's done for the clan, and what it does for the village.

import type { Craft, Farming, Give } from "../generated";
import { Card } from "../ui/card";
import { Choice, Row, Switch, TextField } from "../ui/controls";
import { FirstUnits } from "./first-units";
import type { SectionProps } from "./sections";

const CRAFT: { value: Craft | "off"; label: string }[] = [
  { value: "off", label: "Off" },
  { value: "gold", label: "Gold" },
  { value: "elixir", label: "Elixir" },
  { value: "dark_elixir", label: "Dark elixir" },
];

const GIVE: { value: Give; label: string }[] = [
  { value: "nothing", label: "Off" },
  { value: "everything", label: "Whatever is asked for" },
  { value: "only", label: "Only selected" },
  { value: "except", label: "Asked for, except selected" },
];

export function Clan({ config: { farming, capital }, choices, save }: SectionProps) {
  const set = (change: Partial<Farming>) => save({ farming: { ...farming, ...change } });
  const { donate } = farming;
  return (
    <>
      <Card>
        <Row label="Request troops">
          <Switch checked={farming.request} onChange={(request) => set({ request })} />
        </Row>
        {farming.request && (
          <Row label="Message">
            <span className="min-w-0 flex-1">
              <TextField
                value={farming.request_text}
                ifEmpty="Optional"
                maxLength={100}
                // The bot can't type anything else.
                isWrong={(text) => /[^ -~]/.test(text)}
                onChange={(request_text) => set({ request_text })}
              />
            </span>
          </Row>
        )}
        <Row label="Do Clan Games challenges">
          <Switch checked={farming.clan_games} onChange={(clan_games) => set({ clan_games })} />
        </Row>
        <Row label="Donate">
          <Choice
            value={donate.give}
            options={GIVE}
            onChange={(give) => set({ donate: { ...donate, give: give as Give } })}
          />
        </Row>
        {(donate.give === "only" || donate.give === "except") && (
          <FirstUnits
            label={donate.give === "only" ? "Only donate" : "Never donate"}
            first={donate.units}
            units={choices.parts.filter(({ kind }) => kind !== "hero")}
            onChange={(units) => set({ donate: { ...donate, units } })}
          />
        )}
      </Card>
      <Card title="Clan Capital">
        <Row label="Raid attacks">
          <Switch
            checked={capital.raid}
            onChange={(raid) => save({ capital: { ...capital, raid } })}
          />
        </Row>
        <Row label="Collect from the Forge">
          <Switch
            checked={capital.collect}
            onChange={(collect) => save({ capital: { ...capital, collect } })}
          />
        </Row>
        <Row label="Craft Capital Gold with">
          <Choice
            value={capital.craft ?? "off"}
            options={CRAFT}
            onChange={(craft) =>
              save({ capital: { ...capital, craft: craft === "off" ? null : (craft as Craft) } })
            }
          />
        </Row>
        <Row label="Contribute Capital Gold">
          <Switch
            checked={capital.contribute}
            onChange={(contribute) => save({ capital: { ...capital, contribute } })}
          />
        </Row>
      </Card>
    </>
  );
}
