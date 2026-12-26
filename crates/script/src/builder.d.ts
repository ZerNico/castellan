
// Only in the Builder Base. The script runs once for each of the opponent's two villages, when it's
// in view, and starts anew: variables are gone in the second one, but the cards say who's hurt.
// When it's done, the bot places what's left and uses the abilities.

/** A card: all troops of one kind that are placed together, or the hero. */
interface Camp {
  /** From the left, the hero is 0. */
  readonly card: number;
  /** As in the game's tables, like "Night Witch". The hero is always "Hero". */
  readonly unit: string;
  readonly hero: boolean;
  /**
   * A card with several troops, like Raged Barbarians, is "gone" as soon as all of them are placed.
   * `battle.units(camp)` still knows where they are.
   */
  readonly state: "ready" | "fighting" | "gone";
  /** In percent. Who fought in the first village is still hurt in the second one. */
  readonly health: number;
  /** Whether it only came for the second village. */
  readonly fresh: boolean;
  /** Whether it's fighting and has an ability that can be used now. */
  readonly usable: boolean;
  /** Whether an ability that works only once was used, also if that was in the first village. */
  readonly spent: boolean;
  /** How many times a hero's ability is charged, up to 3. More make it stronger. */
  readonly charges: number;
  /**
   * What a troop's ability does. "once": it works once, and also when the troop dies.
   * "again": it works again after a while. "switch": it changes how the troop fights
   * until the next time. `null`: it has none that needs a tap.
   */
  readonly ability: "once" | "again" | "switch" | null;
}

interface Fighter {
  /**
   * The card it came from. `null` for what others summon, like a "Bat". Only about half of those
   * are found, so don't count them.
   */
  card: number | null;
}

interface Battle {
  /** 1 for the first village, 2 for the second. */
  readonly village: 1 | 2;
  readonly army: Camp[];

  /** Places a camp there, or a bit further out. `false` if it can't land. */
  deploy(camp: Camp, at: Place): boolean;
  /** Uses the ability of a troop or hero. `false` if it isn't usable now. */
  ability(camp: Camp): boolean;

  /** The camps that can be placed, of one unit or all. */
  ready(unit?: UnitName): Camp[];
  /** The camps that are fighting, of one unit or all. */
  fighting(unit?: UnitName): Camp[];
  /** Your units on the map, those of one camp or with one name, or all. */
  units(of?: Camp | UnitName): Fighter[];
}
