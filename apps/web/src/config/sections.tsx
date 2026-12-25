// The pages of an account's settings, as the menu shows them. A new feature goes on the page it belongs to.

import type { ComponentType } from "react";
import type { Choices, Config } from "../generated";
import { clock } from "../ui/format";
import { Army } from "./army";
import { Attacks } from "./attacks";
import { Builder } from "./builder";
import { Clan } from "./clan";
import {
  ArmyIcon,
  AttackIcon,
  BuilderIcon,
  ClanIcon,
  LimitIcon,
  ScheduleIcon,
  UpgradeIcon,
  VillageIcon,
} from "./icons";
import { isReal, Limits } from "./limits";
import { Schedule } from "./schedule";
import { Upgrades } from "./upgrades";
import { Village } from "./village";

export type SectionProps = {
  config: Config;
  choices: Choices;
  save: (change: Partial<Config>) => void;
};

type Section = {
  id: string;
  name: string;
  Icon: ComponentType<{ className?: string }>;
  Page: ComponentType<SectionProps>;
  /** What's set there, in a word or two. `null` if it's off. */
  state: (config: Config) => string | null;
};

/** Names what's on, or counts it if that gets long. */
const list = (...parts: (string | false)[]) => {
  const on = parts.filter(Boolean);
  if (!on.length) return null;
  return on.length > 2 ? `${on.length} on` : on.join(", ");
};

export const SECTIONS: Section[] = [
  {
    id: "attacks",
    name: "Attacks",
    Icon: AttackIcon,
    Page: Attacks,
    state: ({ farming }) => {
      const rules = farming.rules.filter((rule) => rule.on).length;
      if (!farming.on || !rules) return farming.ranked ? "Ranked" : null;
      return rules === 1 ? "1 rule" : `${rules} rules`;
    },
  },
  {
    id: "army",
    name: "Army",
    Icon: ArmyIcon,
    Page: Army,
    state: ({ farming: { army } }) =>
      army.kind === "recipe"
        ? `Saved army ${army.place}`
        : army.kind === "link"
          ? "Custom"
          : "Current",
  },
  {
    id: "clan",
    name: "Clan",
    Icon: ClanIcon,
    Page: Clan,
    state: ({ farming: { request, donate, clan_games }, capital }) =>
      list(
        request && "Request",
        donate.give !== "nothing" &&
          (donate.give !== "only" || donate.units.length > 0) &&
          "Donate",
        clan_games && "Games",
        (capital.raid || capital.collect || capital.contribute || capital.craft !== null) &&
          "Capital",
      ),
  },
  {
    id: "village",
    name: "Village",
    Icon: VillageIcon,
    Page: Village,
    state: ({ collect, obstacles }) =>
      list(
        collect.on && "Collect",
        collect.gifts && "Gifts",
        collect.rewards && "Rewards",
        collect.treasury !== null && "Treasury",
        obstacles.on && "Obstacles",
      ),
  },
  {
    id: "upgrades",
    name: "Upgrades",
    Icon: UpgradeIcon,
    Page: Upgrades,
    state: ({ upgrades, equipment, pets, helpers, builder }) =>
      list(
        upgrades.buildings.on && "Builders",
        upgrades.walls.on && "Walls",
        upgrades.research.on && "Lab",
        equipment.on && "Equipment",
        pets.on && "Pets",
        helpers && "Helpers",
        builder.on &&
          (builder.upgrades.buildings.on ||
            builder.upgrades.walls.on ||
            builder.upgrades.research.on) &&
          "Builder Base",
      ),
  },
  {
    id: "builder",
    name: "Builder Base",
    Icon: BuilderIcon,
    Page: Builder,
    state: ({ builder }) => (builder.on ? `Every ${builder.every} h` : null),
  },
  {
    id: "schedule",
    name: "Schedule",
    Icon: ScheduleIcon,
    Page: Schedule,
    state: ({ playing }) => {
      const [first, ...more] = playing;
      if (!first) return "All day";
      return more.length ? `${playing.length} times` : `${clock(first.from)} to ${clock(first.to)}`;
    },
  },
  {
    id: "limits",
    name: "Limits",
    Icon: LimitIcon,
    Page: Limits,
    state: ({ limits }) => {
      const on = limits.filter(isReal).length;
      if (!on) return null;
      return on === 1 ? "1 limit" : `${on} limits`;
    },
  },
];
