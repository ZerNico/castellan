// The settings, and changes to them, which show at once and are saved one after the other.

import { useIsMutating, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useRef, useState } from "react";
import type { Config, Script, Settings, Setup } from "./generated";
import {
  forgetDeviceMutation,
  removeConfigMutation,
  removeScriptMutation,
  saveConfigMutation,
  saveScriptMutation,
  saveSetupMutation,
  settingsOptions,
} from "./generated/@tanstack/react-query.gen";

const { queryKey } = settingsOptions();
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
  hide_emulator: false,
};

export function useSettings() {
  const queries = useQueryClient();
  const { data, error } = useQuery(settingsOptions());
  const [problem, setProblem] = useState<unknown>(null);
  const saving = useIsMutating({ mutationKey });

  const show = (change: (settings: Settings) => Settings) => {
    // An answer that's still on its way doesn't have this change yet.
    void queries.cancelQueries({ queryKey }, { revert: false });
    queries.setQueryData(queryKey, (settings) => settings && change(settings));
  };
  const outcome = {
    scope: { id: "settings" },
    mutationKey,
    onSuccess: (settings: Settings) => {
      setProblem(null);
      // Later changes are already shown, but not in this answer.
      if (queries.isMutating({ mutationKey }) === 1) queries.setQueryData(queryKey, settings);
    },
    onError: (failure: unknown) => {
      setProblem(failure);
      void queries.invalidateQueries({ queryKey });
    },
  };
  const config = useMutation({ ...saveConfigMutation(), ...outcome });
  const configRemoval = useMutation({ ...removeConfigMutation(), ...outcome });
  const setup = useMutation({ ...saveSetupMutation(), ...outcome });
  const forgetting = useMutation({ ...forgetDeviceMutation(), ...outcome });
  const script = useMutation({ ...saveScriptMutation(), ...outcome });
  const scriptRemoval = useMutation({ ...removeScriptMutation(), ...outcome });

  return {
    settings: data,
    /** Why they can't be loaded. */
    error,
    /** Why the last change wasn't saved. */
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
    removeConfig: (id: string) => configRemoval.mutateAsync({ path: { id } }),
    saveSetup: (serial: string, body: Setup) => {
      show((settings) => ({ ...settings, devices: { ...settings.devices, [serial]: body } }));
      setup.mutate({ path: { serial }, body });
    },
    forgetDevice: (serial: string) => forgetting.mutate({ path: { serial } }),
    saveScript: script.mutateAsync,
    removeScript: (id: string) => scriptRemoval.mutateAsync({ path: { id } }),
  };
}

/** How long after typing a script is saved, in ms. */
const REST = 600;

type Draft = Pick<Script, "name" | "text">;

/** A script while it's written: saved after a moment, and kept if that doesn't work. */
export function useScriptDraft({ id, name, text }: Script) {
  const { saveScript } = useSettings();
  // Only what was changed here and isn't saved yet. Otherwise it's the server's.
  const [draft, setDraft] = useState<Draft | null>(null);
  const [problem, setProblem] = useState<unknown>(null);
  const save = useCallback(
    async (body: Draft) => {
      try {
        await saveScript({ path: { id }, body });
        setProblem(null);
        setDraft((now) => (now === body ? null : now));
      } catch (error) {
        setProblem(error);
      }
    },
    [saveScript, id],
  );
  useEffect(() => {
    if (!draft) return;
    const timer = setTimeout(() => void save(draft), REST);
    return () => clearTimeout(timer);
  }, [draft, save]);
  // Also what was typed right before leaving.
  const last = useRef({ draft, save });
  useEffect(() => {
    last.current = { draft, save };
  }, [draft, save]);
  useEffect(
    () => () => {
      const { draft: rest, save: now } = last.current;
      if (rest) void now(rest);
    },
    [],
  );
  const shown = draft ?? { name, text };
  return {
    ...shown,
    saved: draft === null,
    problem,
    change: (change: Partial<Draft>) => setDraft({ ...shown, ...change }),
    /** After it didn't work. */
    retry: () => draft && void save(draft),
  };
}

/** The server's own words, if it said something. */
export function message(error: unknown): string {
  const said = (error as { message?: unknown } | null)?.message;
  return typeof said === "string" ? said : "That didn't work";
}
