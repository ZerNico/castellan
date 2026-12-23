// The settings, and changes to them, which show at once and are saved one after the other.

import { useIsMutating, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import type { Config, Settings, Setup } from "./generated";
import {
  removeConfigMutation,
  saveConfigMutation,
  saveSetupMutation,
  settingsOptions,
} from "./generated/@tanstack/react-query.gen";

const { queryKey } = settingsOptions();
const scope = { id: "settings" };
/** All changes to the settings have this key. */
export const SAVING = ["settings"];
const mutationKey = SAVING;

/** What a device without an entry is like. */
const NEW_SETUP: Setup = {
  name: null,
  config: null,
  accounts: [],
  minutes: 60,
  start_emulator: true,
};

export function useSettings() {
  const queries = useQueryClient();
  const { data } = useQuery(settingsOptions());
  const [problem, setProblem] = useState<string | null>(null);
  const saving = useIsMutating({ mutationKey });

  const show = (change: (settings: Settings) => Settings) =>
    queries.setQueryData(queryKey, (settings) => settings && change(settings));
  const outcome = {
    scope,
    mutationKey,
    onSuccess: (settings: Settings) => {
      setProblem(null);
      // Later changes are already shown, but not in this answer.
      if (queries.isMutating({ mutationKey }) === 1) queries.setQueryData(queryKey, settings);
    },
    onError: (error: unknown) => {
      setProblem(message(error));
      void queries.invalidateQueries({ queryKey });
    },
  };
  const config = useMutation({ ...saveConfigMutation(), ...outcome });
  const removal = useMutation({ ...removeConfigMutation(), ...outcome });
  const setup = useMutation({ ...saveSetupMutation(), ...outcome });

  return {
    settings: data,
    problem,
    saving: saving > 0,
    setupOf: (serial: string) => data?.devices[serial] ?? NEW_SETUP,
    saveConfig: (id: string, body: { name: string; config: Config }) => {
      show((settings) => ({
        ...settings,
        configs: settings.configs.map((named) => (named.id === id ? { id, ...body } : named)),
      }));
      config.mutate({ path: { id }, body });
    },
    removeConfig: (id: string) => removal.mutateAsync({ path: { id } }),
    saveSetup: (serial: string, body: Setup) => {
      show((settings) => ({ ...settings, devices: { ...settings.devices, [serial]: body } }));
      setup.mutate({ path: { serial }, body });
    },
  };
}

/** The server's own words, if it said something. */
export function message(error: unknown): string {
  const said = (error as { message?: unknown } | null)?.message;
  return typeof said === "string" ? said : "That didn't work";
}
