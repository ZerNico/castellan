// What attack scripts can use. A script runs from top to bottom once the base is
// in view, and the battle goes on without it when it's done.

/** A place on the map, in tiles. */
interface Place {
  x: number;
  y: number;
}

/** As in the game's tables, like "Archer". The editor suggests them. */
type UnitName = string;
type SpellName = string;
type BuildingName = string;

interface Building extends Place {
  /** As in the game's tables, like "Town Hall" or "Air Defense". `x` and `y` are its middle. */
  name: string;
  /** Tiles along each side. */
  size: number;
  kind: "defense" | "resource" | "hall" | "army" | "other";
  /** How many tiles it shoots, 0 if it doesn't. */
  range: number;
  /** Whether it can hit units in the air, and on the ground. */
  air: boolean;
  ground: boolean;
  /**
   * For how many seconds a defense has had units of yours in reach, so about how long it has been
   * shooting. 0 if there are none.
   */
  busy: number;
  /**
   * Where an Air Sweeper blows: a step of one tile in that direction. `null` for everything else,
   * and if it can't be seen.
   */
  facing: Place | null;
}

/** One of eight sides of the base: a place on the edge where units can land. */
interface Side extends Place {
  /** How many defenses reach it. */
  danger: number;
  /** How many mines, collectors and storages are within 8 tiles. */
  loot: number;
}

interface Unit {
  /** As in the game's tables, like "Archer" or "Rage". */
  name: string;
  kind: "troop" | "siege" | "hero" | "spell";
  /** How many are left to place. */
  count: number;
}

/** One of your units on the map. */
interface Fighter extends Place {
  name: string;
  /** How likely it's there and alive, up to 1. Under smoke or in a crowd it can't be seen. */
  sure: number;
}

/** A hero that's fighting. */
interface Hero {
  name: string;
  /** In percent. */
  health: number;
  /** Whether it still has its ability. It uses it by itself right before it falls. */
  ready: boolean;
}

/** Some of your units close together. */
interface Group extends Place {
  /** About how many of each unit, like `group.counts["Healer"]`. */
  counts: Partial<Record<string, number>>;
}

interface Battle {
  /** What's left to place, as on the bar. */
  readonly army: Unit[];
  /** The buildings that still stand. This, `groups`, `heroes`, `loot` and `damage` are a second old at most. */
  readonly buildings: Building[];
  /** The standing buildings that shoot. */
  readonly defenses: Building[];
  /** The sides of the base, the one with the least danger first. */
  readonly sides: Side[];
  /** Where your units are, the one with the most housing space first. Healers hardly count. */
  readonly groups: Group[];
  /** The heroes that are fighting. */
  readonly heroes: Hero[];
  /** Places right outside of the red line, all around the base. */
  readonly edge: Place[];
  /** Seconds since the script started. */
  readonly time: number;
  /** Seconds until the battle ends. */
  readonly timeLeft: number;
  /** In percent. */
  readonly damage: number;
  readonly stars: number;
  /** What's left to take. */
  readonly loot: { gold: number; elixir: number; darkElixir: number };

  /**
   * Places units, one at each place. With one place and a count they all go there. It's an
   * error if none of them can land.
   */
  deploy(unit: UnitName, at: Place | Place[], count?: number): void;
  /**
   * If a place is behind the game's buttons, the closest one next to it counts. `false` if there's
   * none, and then the spell is still there.
   */
  cast(spell: SpellName, at: Place): boolean;
  /**
   * The place where a spell surely hits something and as many others as possible, all defenses if
   * you don't say, like `battle.cast("Freeze", battle.cover("Freeze", inferno))`.
   */
  cover(spell: SpellName, target: Building | Place, others?: Building[]): Place;
  /** Uses a hero's ability. */
  ability(hero: UnitName): void;
  /** With 0 it only does what `when` and `every` asked for, if it's time, like between two units. */
  wait(seconds: number): void;
  /** Waits until something is true, but not longer than some seconds. Tells whether it is. */
  waitUntil(what: () => boolean, seconds: number): boolean;
  /** Ends the battle. */
  end(): never;

  /**
   * Does something once, as soon as something is true. It's looked at while the script
   * waits, and after its end for as long as someone fights.
   */
  when(what: () => boolean, then: () => void): void;
  /** Does something again and again, with some seconds in between. Otherwise like `when`. */
  every(seconds: number, then: () => void): void;

  /** The standing buildings with one of these names. */
  find(...names: BuildingName[]): Building[];
  /** Your units on the map, or only those with this name. Heroes too, but not Skeletons. */
  fighting(unit?: UnitName): Fighter[];
  /** How many of a unit are left to place. */
  left(unit: UnitName): number;
  /** The place of the edge that's closest to something. */
  closest(to: Place): Place;
  /** How many defenses reach a place, all of them or those that hit air or ground. */
  danger(at: Place, to?: "air" | "ground"): number;
  /** How many Air Sweepers blow at a place. One counts if it can't be seen where it blows. */
  swept(at: Place): number;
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
