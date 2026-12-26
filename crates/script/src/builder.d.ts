// What scripts for the Builder Base can use. A script runs from top to bottom twice:
// for each of the opponent's two villages, once it's in view. When it's done, the bot
// places what's left and uses the abilities.

/** A place on the map, in tiles. */
interface Place {
  x: number;
  y: number;
}

/** As in the game's tables, like "Night Witch". The editor suggests them. */
type UnitName = string;
type BuildingName = string;

interface Building extends Place {
  /** As in the game's tables, like "Builder Hall" or "Giant Cannon". `x` and `y` are its middle. */
  name: string;
  /** Tiles along each side. */
  size: number;
  kind: "defense" | "resource" | "hall" | "army" | "other";
  /** How many tiles it shoots, 0 if it doesn't. */
  range: number;
  /** Whether it can hit units in the air, and on the ground. */
  air: boolean;
  ground: boolean;
}

/** One of eight sides of the base: a place on the edge where units can land. */
interface Side extends Place {
  /** How many defenses reach it. */
  danger: number;
  /** How many mines, collectors and storages are within 8 tiles. */
  loot: number;
}

/** A card: all troops of one kind that are placed together, or the hero. */
interface Camp {
  /** From the left, the hero is 0. */
  readonly card: number;
  /** As in the game's tables, like "Night Witch". */
  readonly unit: string;
  readonly hero: boolean;
  /**
   * A card with several troops, like Raged Barbarians, is "gone" as soon as all of them are placed.
   * `battle.units(camp)` still knows where they are.
   */
  readonly state: "ready" | "fighting" | "gone";
  /** In percent, while it's fighting. */
  readonly health: number;
  /** Whether it has an ability that can be used now. */
  readonly usable: boolean;
  /** How many times a hero's ability is charged, up to 3. More make it stronger. */
  readonly charges: number;
  /**
   * What a troop's ability does. "once": it works once, and also when the troop dies.
   * "again": it works again after a while. "switch": it changes how the troop fights
   * until the next time. `null`: it has none that needs a tap.
   */
  readonly ability: "once" | "again" | "switch" | null;
}

/** One of your units on the map. */
interface Fighter extends Place {
  /**
   * As in the game's tables, also of what others summon, like "Bat". Only about half of those are
   * found, so don't count them.
   */
  name: string;
  /** How likely it's there and alive, up to 1. Under smoke or in a crowd it can't be seen. */
  sure: number;
  /** The card it came from. `null` for what others summon. */
  card: number | null;
}

/** Some of your units close together. */
interface Group extends Place {
  /** About how many of each unit, like `group.counts["Night Witch"]`, without what others summon. */
  counts: Partial<Record<string, number>>;
}

interface Battle {
  /** 1 for the first village, 2 for the second. */
  readonly village: 1 | 2;
  readonly army: Camp[];
  /** The buildings that still stand. This is some seconds old. */
  readonly buildings: Building[];
  /** The standing buildings that shoot. */
  readonly defenses: Building[];
  /** Where your units are, the one with the most housing space first. It's about a second old. */
  readonly groups: Group[];
  /** The sides of the base, the one with the least danger first. */
  readonly sides: Side[];
  /** Places close to the base, all around it, where units can land. */
  readonly edge: Place[];
  /** Seconds since the script started. */
  readonly time: number;
  /** In percent, for both villages together. */
  readonly damage: number;

  /** Places a camp there, or a bit further out. It's an error if it can't land. */
  deploy(camp: Camp, at: Place): void;
  /** Uses the ability of a troop or hero. Nothing happens if it isn't usable, or fell a moment ago. */
  ability(camp: Camp): void;
  wait(seconds: number): void;
  /** Waits until something is true, but not longer than some seconds. Tells whether it is. */
  waitUntil(what: () => boolean, seconds: number): boolean;

  /** The camps that can be placed, of one unit or all. */
  ready(unit?: UnitName): Camp[];
  /** The camps that are fighting, of one unit or all. */
  fighting(unit?: UnitName): Camp[];
  /** Your units on the map, those of one camp or with one name, or all. They're about a second old. */
  units(of?: Camp | UnitName): Fighter[];
  /**
   * Does something once, as soon as something is true. It's looked at while the script
   * waits, and after its end for as long as someone fights.
   */
  when(what: () => boolean, then: () => void): void;
  /** Does something again and again, with some seconds in between. Otherwise like `when`. */
  every(seconds: number, then: () => void): void;

  /** The standing buildings with one of these names. */
  find(...names: BuildingName[]): Building[];
  /** The place of the edge that's closest to something. */
  closest(to: Place): Place;
  /** How many defenses reach a place, all of them or those that hit air or ground. */
  danger(at: Place, to?: "air" | "ground"): number;
  /** A place some tiles from another one towards the next buildings, 3 if you don't say. */
  ahead(from: Place, tiles?: number): Place;
  /** Places along the edge around one of them, `width` tiles from the first to the last. */
  spread(around: Place, width: number, count: number): Place[];
}

declare const battle: Battle;

/** Tiles between two places. */
declare function distance(a: Place, b: Place): number;

/** Writes a line to the bot's log. */
declare function log(...what: unknown[]): void;
