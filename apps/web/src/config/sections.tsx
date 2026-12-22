// The config's pages, as the menu shows them. A new feature adds a line here.

import {
  ArmyIcon,
  BuilderIcon,
  CollectIcon,
  FarmIcon,
  HoursIcon,
  ObstacleIcon,
  RecoveryIcon,
  ResearchIcon,
  UpgradeIcon,
} from "./icons";
import type { ComponentType } from "react";
import type { Choices, Config } from "../generated";
import { Builder } from "./builder";
import { Collect } from "./collect";
import { Deploying } from "./deploying";
import { Farming } from "./farming";
import { Obstacles } from "./obstacles";
import { PlayingTimes } from "./playing-times";
import { Recovery } from "./recovery";
import { BuilderResearch, BuilderUpgrades, Research, Upgrades } from "./upgrades";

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
  /** Whether the bot does it. `null` if it can't be switched off. */
  on: (config: Config) => boolean | null;
};

export const GROUPS: { name: string; sections: Section[] }[] = [
  {
    name: "Home village",
    sections: [
      { id: "farming", name: "Farming", Icon: FarmIcon, Page: Farming, on: (c) => c.farming.on },
      {
        id: "deploying",
        name: "Army",
        Icon: ArmyIcon,
        Page: Deploying,
        on: () => null,
      },
      { id: "collect", name: "Collect", Icon: CollectIcon, Page: Collect, on: (c) => c.collect.on },
      {
        id: "obstacles",
        name: "Obstacles",
        Icon: ObstacleIcon,
        Page: Obstacles,
        on: (c) => c.obstacles.on,
      },
      {
        id: "upgrades",
        name: "Upgrades",
        Icon: UpgradeIcon,
        Page: Upgrades,
        on: (c) => c.upgrades.buildings.on,
      },
      {
        id: "research",
        name: "Research",
        Icon: ResearchIcon,
        Page: Research,
        on: (c) => c.upgrades.research.on,
      },
    ],
  },
  {
    name: "Builder Base",
    sections: [
      {
        id: "builder",
        name: "Visits",
        Icon: BuilderIcon,
        Page: Builder,
        on: (c) => c.builder.on,
      },
      {
        id: "builder-upgrades",
        name: "Upgrades",
        Icon: UpgradeIcon,
        Page: BuilderUpgrades,
        on: (c) => c.builder.upgrades.buildings.on,
      },
      {
        id: "builder-research",
        name: "Research",
        Icon: ResearchIcon,
        Page: BuilderResearch,
        on: (c) => c.builder.upgrades.research.on,
      },
    ],
  },
  {
    name: "Bot",
    sections: [
      {
        id: "times",
        name: "Playing times",
        Icon: HoursIcon,
        Page: PlayingTimes,
        // Without any it plays all day, which isn't off.
        on: (c) => c.playing.length > 0 || null,
      },
      {
        id: "recovery",
        name: "Recovery",
        Icon: RecoveryIcon,
        Page: Recovery,
        on: () => null,
      },
    ],
  },
];

export const SECTIONS = GROUPS.flatMap((group) => group.sections);
