// The emulators on the server's computer, which it can start and stop.

import { useQuery } from "@tanstack/react-query";
import type { EmulatorInfo } from "../generated";
import { listEmulatorsOptions } from "../generated/@tanstack/react-query.gen";

/** Asking them runs a program of each, so it isn't done all the time. */
const AGAIN = 30_000;

export const useEmulators = () =>
  useQuery({ ...listEmulatorsOptions(), refetchInterval: AGAIN }).data ?? [];

/** What the user called it, with the brand if that doesn't say it already. */
export const titleOf = ({ brand, title }: EmulatorInfo) =>
  title.toLowerCase().includes(brand.split(" ")[0]!.toLowerCase()) ? title : `${brand} ${title}`;
