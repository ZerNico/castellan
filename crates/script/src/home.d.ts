
// Only in the home village. The battle goes on without the script when it's done.

interface Building {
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

interface Unit {
  /**
   * As in the game's tables, like "Archer" or "Rage". "Clan Castle" are the clan's troops if no siege
   * machine brings them. "Unknown" if the bot can't tell.
   */
  name: string;
  kind: "troop" | "siege" | "hero" | "spell";
  /** How many are left to place. */
  count: number;
}

/** A hero that's fighting. */
interface Hero {
  name: string;
  /** In percent. */
  health: number;
  /** Whether it still has its ability. It uses it by itself right before it falls. */
  ready: boolean;
}

interface Battle {
  /** What's left to place, as on the bar. */
  readonly army: Unit[];
  /** The heroes that are fighting. */
  readonly heroes: Hero[];
  readonly stars: number;
  /** What's left to take. */
  readonly loot: { gold: number; elixir: number; darkElixir: number };

  /**
   * Places units, one at each place. With a count they take turns, so with one place they all go
   * there. Tells how many landed. That's 0 if there are none left, or none can land there.
   */
  deploy(unit: UnitName, at: Place | Place[], count?: number): number;
  /**
   * If a place is behind the game's buttons, the closest one next to it counts. `false` if there's
   * none, or no such spell left.
   */
  cast(spell: SpellName, at: Place): boolean;
  /**
   * The place where a spell surely hits something and as many others as possible, all defenses if
   * you don't say, like `battle.cast("Freeze", battle.cover("Freeze", inferno))`.
   */
  cover(spell: SpellName, target: Building | Place, others?: Building[]): Place;
  /** Uses a hero's ability. `false` if it isn't fighting, or has none left. */
  ability(hero: UnitName): boolean;
  /** Ends the battle. */
  end(): never;

  /** Your units on the map, or only those with this name. Heroes too, but not Skeletons. */
  units(unit?: UnitName): Fighter[];
  /** How many of a unit are left to place. */
  left(unit: UnitName): number;
  /** How many Air Sweepers blow at a place. One counts if it can't be seen where it blows. */
  swept(at: Place): number;
}
