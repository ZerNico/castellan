// The settings, and changes to them, which show at once and are saved one after the other.

import { useIsMutating, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useRef, useState } from "react";
import type { Account, Config, Options, Settings, Script, Setup, Use } from "./generated";
import {
  addDeviceMutation,
  forgetDeviceMutation,
  removeAccountMutation,
  removeConfigMutation,
  removeScriptMutation,
  replaceConfigMutation,
  saveAccountMutation,
  saveConfigMutation,
  saveDeviceMutation,
  saveScriptMutation,
  takeOverMutation,
  settingsOptions,
  useConfigMutation as chooseConfigMutation,
} from "./generated/@tanstack/react-query.gen";

const { queryKey } = settingsOptions();
/** All changes to the settings have this key. */
export const SAVING = ["settings"];
const mutationKey = SAVING;

/** Why the last change wasn't saved, for every page. */
export const PROBLEM = { queryKey: ["not saved"], queryFn: (): unknown => null };

/** What a device without an entry is like. */
const NEW_SETUP: Setup = {
  name: null,
  accounts: [],
  minutes: 60,
  breaks: null,
  restart: null,
  start_emulator: true,
  hide_emulator: false,
  update_game: false,
};

type Fields = Record<string, unknown>;

/** Objects whose fields can be saved one by one. What has a `kind` only makes sense as a whole. */
const hasFields = (value: unknown): value is Fields =>
  typeof value === "object" && value !== null && !Array.isArray(value) && !("kind" in value);

/** What was changed from `before` to `after`, on top of what it is `now`. Something else can have
 * changed since the page was drawn, like a number that's saved when it's left. */
export function rebase<T>(before: T, after: T, now: T): T {
  if (Array.isArray(before) && Array.isArray(after) && Array.isArray(now)) {
    // Someone added or removed one in between, so it isn't clear which is which.
    if (now.length !== before.length) return after;
    const items = after.map((item: unknown, i) => {
      // One that's only somewhere else now is still the same.
      const same = before.indexOf(item);
      if (same >= 0) return now[same] as unknown;
      return after.length === before.length ? rebase<unknown>(before[i], item, now[i]) : item;
    });
    return items as T;
  }
  if (!hasFields(before) || !hasFields(after) || !hasFields(now)) return after;
  const changed = Object.keys(after).filter((key) => after[key] !== before[key]);
  const parts = changed.map((key) => [key, rebase(before[key], after[key], now[key])]);
  return { ...(now as Fields), ...Object.fromEntries(parts) } as T;
}

export function useSettings() {
  const queries = useQueryClient();
  const { data, error } = useQuery(settingsOptions());
  const { data: problem = null } = useQuery({ ...PROBLEM, enabled: false });
  const setProblem = (next: unknown) => queries.setQueryData(PROBLEM.queryKey, next);
  const saving = useIsMutating({ mutationKey });

  const show = (change: (settings: Settings) => Settings) => {
    // An answer that's still on its way doesn't have this change yet.
    void queries.cancelQueries({ queryKey }, { revert: false });
    queries.setQueryData(queryKey, (settings) => settings && change(settings));
  };
  const outcome = {
    scope: { id: "settings" },
    mutationKey,
    // What's told when it begins. A later change that works doesn't mean this one did.
    onMutate: () => ({ told: queries.getQueryData(PROBLEM.queryKey) }),
    onSuccess: (settings: Settings, _: unknown, { told }: { told: unknown }) => {
      if (queries.getQueryData(PROBLEM.queryKey) === told) setProblem(null);
      // Later changes are already shown, but not in this answer.
      if (queries.isMutating({ mutationKey }) > 1) return;
      // One that was asked for before knows less.
      void queries.cancelQueries({ queryKey }, { revert: false });
      queries.setQueryData(queryKey, settings);
    },
    onError: (failure: unknown) => {
      setProblem(failure);
      // With others on their way, the last one's answer has everything.
      if (queries.isMutating({ mutationKey }) === 1) void queries.invalidateQueries({ queryKey });
    },
  };
  const config = useMutation({ ...saveConfigMutation(), ...outcome });
  const replacement = useMutation({ ...replaceConfigMutation(), ...outcome });
  const configRemoval = useMutation({ ...removeConfigMutation(), ...outcome });
  const choice = useMutation({ ...chooseConfigMutation(), ...outcome });
  const account = useMutation({ ...saveAccountMutation(), ...outcome });
  const accountRemoval = useMutation({ ...removeAccountMutation(), ...outcome });
  const move = useMutation({ ...takeOverMutation(), ...outcome });
  const adding = useMutation({ ...addDeviceMutation(), ...outcome });
  const device = useMutation({ ...saveDeviceMutation(), ...outcome });
  const forgetting = useMutation({ ...forgetDeviceMutation(), ...outcome });
  const script = useMutation({ ...saveScriptMutation(), ...outcome });
  const scriptRemoval = useMutation({ ...removeScriptMutation(), ...outcome });

  return {
    settings: data,
    /** Why they can't be loaded. */
    error,
    /** Why the last change wasn't saved. The layout shows it. */
    problem,
    saving: saving > 0,
    setupOf: (serial: string) => data?.devices[serial] ?? NEW_SETUP,
    /** Only the parts that changed, so what's changed elsewhere stays. */
    saveConfig: (id: string, wanted: Partial<Config>) => {
      const find = (settings: Settings | undefined) =>
        settings?.configs.find((named) => named.id === id)?.config;
      const [before, now] = [find(data), find(queries.getQueryData(queryKey))];
      if (!before || !now) return;
      const all = rebase(before, { ...before, ...wanted }, now);
      const keys = Object.keys(wanted) as (keyof Config)[];
      const change: Partial<Config> = Object.fromEntries(keys.map((key) => [key, all[key]]));
      show((settings) => ({
        ...settings,
        configs: settings.configs.map((named) =>
          named.id === id ? { ...named, config: { ...named.config, ...change } } : named,
        ),
      }));
      config.mutate({ path: { id }, body: { name: null, config: change } });
    },
    renameConfig: (id: string, name: string) =>
      config.mutate({ path: { id }, body: { name, config: {} } }),
    /** All of it. `null` is the defaults. */
    replaceConfig: (id: string, next: Config | null) =>
      replacement.mutate({ path: { id }, body: { config: next } }),
    removeConfig: (id: string) => configRemoval.mutate({ path: { id } }),
    chooseConfig: (id: string, body: Use) => choice.mutate({ path: { id }, body }),
    saveAccount: (drawn: Account, change: Partial<Pick<Account, "name" | "on" | "minutes">>) => {
      const { id } = drawn;
      const all = Object.values(queries.getQueryData(queryKey)?.devices ?? {});
      const accounts = all.flatMap((one) => one.accounts);
      const { name, on, minutes } = accounts.find((one) => one.id === id) ?? drawn;
      show((settings) => ({
        ...settings,
        devices: Object.fromEntries(
          Object.entries(settings.devices).map(([serial, setup]) => [
            serial,
            {
              ...setup,
              accounts: setup.accounts.map((one) => (one.id === id ? { ...one, ...change } : one)),
            },
          ]),
        ),
      }));
      account.mutate({ path: { id }, body: { name, on, minutes, ...change } });
    },
    removeAccount: (id: string) => accountRemoval.mutate({ path: { id } }),
    /** Makes an account go on where another one was found, with all it has. */
    moveAccount: (found: string, from: string) =>
      move.mutateAsync({ path: { id: found }, body: { from } }),
    /** With the village that's open there. */
    addDevice: (serial: string) => adding.mutate({ path: { serial } }),
    saveDevice: (serial: string, change: Partial<Options & { name: string | null }>) => {
      const before = queries.getQueryData(queryKey)?.devices[serial] ?? NEW_SETUP;
      const { accounts, name, ...options } = { ...before, ...change };
      show((settings) => ({
        ...settings,
        devices: { ...settings.devices, [serial]: { accounts, name, ...options } },
      }));
      device.mutate({ path: { serial }, body: { name, options } });
    },
    forgetDevice: (serial: string) => forgetting.mutate({ path: { serial } }),
    saveScript: script.mutateAsync,
    removeScript: (id: string) => scriptRemoval.mutateAsync({ path: { id } }),
  };
}

/** How long after typing a script is saved, in ms. */
const REST = 600;

type Draft = Pick<Script, "name" | "text">;

/** What isn't saved yet, by the scripts' ids. It outlives the page they're on. */
const drafts = new Map<string, Draft>();
window.addEventListener("beforeunload", (event) => {
  if (drafts.size) event.preventDefault();
});

/** A script while it's written: saved after a moment, and kept if that doesn't work. */
export function useScriptDraft({ id, name, text }: Script) {
  const { saveScript } = useSettings();
  // Only what was changed here and isn't saved yet. Otherwise it's the server's.
  const [draft, setDraft] = useState<Draft | null>(() => drafts.get(id) ?? null);
  const [problem, setProblem] = useState<unknown>(null);
  const save = useCallback(
    async (body: Draft) => {
      try {
        await saveScript({ path: { id }, body });
        setProblem(null);
        if (drafts.get(id) === body) drafts.delete(id);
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
  const last = useRef(save);
  useEffect(() => {
    last.current = save;
  }, [save]);
  useEffect(
    () => () => {
      const rest = drafts.get(id);
      if (rest) void last.current(rest);
    },
    [id],
  );
  const shown = draft ?? { name, text };
  return {
    ...shown,
    saved: draft === null,
    problem,
    change: (change: Partial<Draft>) => {
      const next = { ...shown, ...change };
      drafts.set(id, next);
      setDraft(next);
    },
    /** After it didn't work. */
    retry: () => draft && void save(draft),
    /** Before it's deleted, so it isn't saved again. Gives back what does that after all. */
    drop: () => {
      drafts.delete(id);
      setDraft(null);
      return () => {
        if (!draft) return;
        drafts.set(id, draft);
        setDraft(draft);
      };
    },
  };
}

/** The server's own words, if it said something. */
export function message(error: unknown): string {
  const said = (error as { message?: unknown } | null)?.message;
  return typeof said === "string" ? said : "That didn't work";
}
