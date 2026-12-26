// What attack scripts can use, first what's the same in both villages. More for only one of them
// comes after that.
//
// A script runs from top to bottom. Everything it gets, like `battle.buildings`, is how it was at
// that moment and doesn't change later. If something can't be done in the battle, it says so with
// `false` or 0 and in the log, and the script goes on.

/** A place on the map, in tiles. */
interface Place {
  x: number;
  y: number;
}

/** As in the game's tables. The editor suggests them. */
type UnitName = string;
type SpellName = string;
type BuildingName = string;

interface Building extends Place {
  /** As in the game's tables, like "Air Defense". `x` and `y` are its middle. */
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

/** One of your units on the map. */
interface Fighter extends Place {
  name: string;
  /** How likely it's there and alive, up to 1. Under smoke or in a crowd it can't be seen. */
  sure: number;
}

/** Some of your units close together. */
interface Group extends Place {
  /** About how many of each unit, like `group.counts["Healer"]`, without what others summon. */
  counts: Partial<Record<string, number>>;
}

interface Battle {
  /** The buildings that still stand. */
  readonly buildings: Building[];
  /** The standing buildings that shoot. */
  readonly defenses: Building[];
  /** The sides of the base, the one with the least danger first. */
  readonly sides: Side[];
  /** Where your units are, the one with the most housing space first. It's about a second old. */
  readonly groups: Group[];
  /** Places close to the base, all around it, where units can land. */
  readonly edge: Place[];
  /** Seconds since the script started. */
  readonly time: number;
  /** Seconds until the battle ends. */
  readonly timeLeft: number;
  /** In percent. In the Builder Base it's for both villages together. */
  readonly damage: number;

  wait(seconds: number): void;
  /** Waits until something is true, but not longer than some seconds. Tells whether it is. */
  waitUntil(what: () => boolean, seconds: number): boolean;

  /**
   * Does something once, as soon as something is true. The bot looks while the script waits and
   * places units, and after its end for as long as someone fights. Nothing else happens while
   * `then` runs, so it shouldn't wait. Call what it gives back to stop it.
   */
  when(what: () => boolean, then: () => void): () => void;
  /**
   * Does something right away and then again and again, with at least some seconds in between.
   * Otherwise like `when`:
   *
   *     const stop = battle.every(1, healHogs);
   *     battle.waitUntil(() => battle.damage > 70, 60);
   *     stop();
   */
  every(seconds: number, then: () => void): () => void;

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
