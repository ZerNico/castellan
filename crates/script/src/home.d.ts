// What attack scripts can use. A script runs from top to bottom once the base is
// in view, and the battle goes on without it when it's done.

/** A place on the map, in tiles. */
interface Place {
  x: number;
  y: number;
}

interface Building extends Place {
  /** As in the game's tables, like "Town Hall" or "Air Defense". `x` and `y` are its middle. */
  name: string;
  /** Tiles along each side. */
  size: number;
}

interface Unit {
  /** As in the game's tables, like "Archer" or "Rage". */
  name: string;
  kind: "troop" | "siege" | "hero" | "spell";
  /** How many are left to place. */
  count: number;
}

/** Some of your units close together. */
interface Group extends Place {}

interface Battle {
  /** What's left to place, as on the bar. */
  readonly army: Unit[];
  /** The buildings that still stand. This, `groups` and `damage` are a second old at most. */
  readonly buildings: Building[];
  /** Where your units are, the largest group first. */
  readonly groups: Group[];
  /** Places right outside of the red line, all around the base. */
  readonly edge: Place[];
  /** Seconds since the script started. */
  readonly time: number;
  /** In percent. */
  readonly damage: number;

  /**
   * Places units, one at each place. With one place and a count they all go there. It's an
   * error if none of them can land.
   */
  deploy(unit: string, at: Place | Place[], count?: number): void;
  cast(spell: string, at: Place): void;
  /** Uses a hero's ability. */
  ability(hero: string): void;
  wait(seconds: number): void;
  /** Waits until something is true, but not longer than some seconds. Tells whether it is. */
  waitUntil(what: () => boolean, seconds: number): boolean;
  /** Ends the battle. */
  end(): never;

  /** The standing buildings with one of these names. */
  find(...names: string[]): Building[];
  /** How many of a unit are left to place. */
  left(unit: string): number;
  /** The place of the edge that's closest to something. */
  closest(to: Place): Place;
  /** Places along the edge around one of them, `width` tiles from the first to the last. */
  spread(around: Place, width: number, count: number): Place[];
}

declare const battle: Battle;

/** Tiles between two places. */
declare function distance(a: Place, b: Place): number;

/** Writes a line to the bot's log. */
declare function log(...what: unknown[]): void;
