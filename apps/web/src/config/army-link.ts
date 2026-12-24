// The words of the game's links to share armies, like `h0-1u10x0-5x1s2x2`: heroes, what the
// castle gets, units and spells, each after a letter.

import type { Part, PartKind } from "../generated";

export type Count = { kind: PartKind; id: number; count: number };

type Section = "h" | "i" | "d" | "u" | "s";
const ORDER: Section[] = ["h", "i", "d", "u", "s"];
/** Heroes have letters of their own: `m` a mode, `p` a pet, `e` equipment. */
const CODE = /^(h[\dmpe_-]+)?(i[\dx-]+)?(d[\dx-]+)?(u[\dx-]+)?(s[\dx-]+)?$/;

const sections = (code: string): Record<Section, string[]> => {
  const [, ...found] = CODE.exec(code) ?? [];
  const list = (i: number) => found[i]?.slice(1).split("-").filter(Boolean) ?? [];
  return { h: list(0), i: list(1), d: list(2), u: list(3), s: list(4) };
};

const joined = (all: Record<Section, string[]>) =>
  ORDER.map((letter) => (all[letter].length ? letter + all[letter].join("-") : "")).join("");

/** What a link or only its words have. `null` if it's something else. */
export function readLink(text: string): string | null {
  const code = /[?&]army=([^&\s]+)/.exec(text)?.[1] ?? text.trim();
  return code && CODE.test(code) ? code : null;
}

export const addressOf = (code: string) =>
  `https://link.clashofclans.com/en?action=CopyArmy&army=${code}`;

const counted = (list: string[], kindOf: (id: number) => PartKind) =>
  list.map((one) => {
    const [count = 0, id = 0] = one.split("x").map(Number);
    return { kind: kindOf(id), id, count };
  });

/** What's in it, as far as it can be changed here. */
export function readArmy(code: string, parts: Part[]): Count[] {
  const { h, u, s } = sections(code);
  const heroes = h.map((hero) => ({ kind: "hero" as const, id: parseInt(hero), count: 1 }));
  const isSiege = (id: number) => parts.some((part) => part.kind === "siege" && part.id === id);
  return [
    ...heroes,
    ...counted(u, (id) => (isSiege(id) ? "siege" : "troop")),
    ...counted(s, () => "spell"),
  ];
}

/** Changes how many there are of one. A hero's equipment and pet stay, and so does the castle. */
export function withCount(code: string, { kind, id, count }: Count): string {
  const all = sections(code);
  if (kind === "hero") {
    const others = all.h.filter((hero) => parseInt(hero) !== id);
    const own = all.h.find((hero) => parseInt(hero) === id) ?? String(id);
    return joined({ ...all, h: count ? [...others, own] : others });
  }
  const letter = kind === "spell" ? "s" : "u";
  const list = all[letter];
  const at = list.findIndex((one) => Number(one.split("x")[1]) === id);
  const next = `${count}x${id}`;
  const changed = at < 0 ? [...list, next] : list.with(at, next);
  return joined({ ...all, [letter]: count ? changed : changed.filter((one) => one !== next) });
}
