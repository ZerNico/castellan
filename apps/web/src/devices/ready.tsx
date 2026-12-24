// Whether a new device can be played: it's reached, has the game, and the bot can see and touch
// it. What's missing can be done right here.

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CheckIcon, XIcon } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import type { Step } from "../generated";
import { check } from "../generated";
import { gameOptions, openStoreMutation } from "../generated/@tanstack/react-query.gen";
import { Player } from "../live/video";
import { Button } from "../ui/button";
import { Problem } from "../ui/problem";
import { upload } from "./upload";

/** How often to look whether the game is there, in ms. */
const AGAIN = 3000;
/** Its page at a site that keeps the makers' own files. */
const MIRROR = "https://www.apkmirror.com/apk/supercell/clash-of-clans/";

/** The device can be looked at without the game, but only once it is there. */
const CHECKS: { step: Step; name: string }[] = [
  { step: "screen", name: "Screen" },
  { step: "touch", name: "Touches" },
  { step: "village", name: "Village" },
];

export function Ready({
  serial,
  error,
  retry,
  onRetry,
  onReady,
}: {
  /** Once it's reached. */
  serial: string | undefined;
  error: unknown;
  /** What the button after an error says. */
  retry: string;
  onRetry: () => void;
  onReady: (ready: boolean) => void;
}) {
  const path = { serial: serial ?? "" };
  // Right after its start it doesn't answer yet, so it's asked until it does.
  const game = useQuery({
    ...gameOptions({ path }),
    enabled: !!serial,
    retry: false,
    refetchInterval: ({ state }) => (state.data?.version ? false : AGAIN),
  });
  const version = game.data?.version;
  const checked = useQuery({
    queryKey: ["ready", serial],
    queryFn: async () => (await check({ path, throwOnError: true })).data,
    enabled: !!version,
    retry: false,
    gcTime: 0,
  });
  const steps = checked.isFetching ? [] : (checked.data ?? []);
  const ready = CHECKS.every(({ step }) => steps.some((one) => one.step === step && one.fine));
  useEffect(() => onReady(ready), [ready, onReady]);
  const wrong = !checked.isFetching && !!version && !ready;
  return (
    <div>
      <ul>
        <Line
          state={error ? "wrong" : serial ? "fine" : "now"}
          name={serial ? "Connected" : "Starting and connecting"}
          about={!serial && !error && "This can take some minutes"}
        >
          {!!error && (
            <>
              <Problem error={error} />
              <Button variant="primary" onClick={onRetry}>
                {retry}
              </Button>
            </>
          )}
        </Line>
        <Line
          state={version ? "fine" : game.data ? "wrong" : serial ? "now" : "later"}
          name={
            version
              ? `Clash of Clans ${version}`
              : game.data
                ? "Clash of Clans is missing"
                : "Clash of Clans"
          }
        >
          {serial && game.data && !version && (
            <GetGame serial={serial} store={game.data.store} onDone={() => void game.refetch()} />
          )}
        </Line>
        {CHECKS.map(({ step, name }) => {
          const found = steps.find((one) => one.step === step);
          const state = found
            ? found.fine
              ? "fine"
              : "wrong"
            : checked.isFetching
              ? "now"
              : "later";
          return <Line key={step} state={state} name={name} about={found?.text} />;
        })}
      </ul>
      {wrong && (
        <div className="mt-2 grid justify-items-start gap-2">
          <Problem error={checked.error} />
          <Button onClick={() => void checked.refetch()}>Check again</Button>
        </div>
      )}
      {/* For signing in and whatever else has to be tapped there. */}
      {serial && game.data && (!version || wrong) && (
        <div className="mt-4">
          <Player serial={serial} />
        </div>
      )}
    </div>
  );
}

type State = "fine" | "wrong" | "now" | "later";

const MARKS: Record<State, ReactNode> = {
  fine: <CheckIcon aria-label="Fine" className="size-4.5 text-accent-deep" />,
  wrong: <XIcon aria-label="Missing" className="size-4.5 text-danger" />,
  now: (
    <span
      role="img"
      aria-label="Looking"
      className="size-4 animate-spin rounded-full border-2 border-line border-t-accent motion-reduce:animate-none"
    />
  ),
  later: <span className="size-4 rounded-full border-2 border-line" />,
};

function Line({
  state,
  name,
  about,
  children,
}: {
  state: State;
  name: string;
  about?: string | false | undefined;
  children?: ReactNode;
}) {
  return (
    <li className="flex gap-3 border-t border-line py-2.5 first:border-0">
      <span className="grid h-5 w-5 shrink-0 place-items-center">{MARKS[state]}</span>
      <div
        className={`grid min-w-0 flex-1 justify-items-start gap-2 ${state === "later" ? "text-muted" : ""}`}
      >
        <span className="flex w-full flex-wrap justify-between gap-x-3">
          {name}
          {about && (
            <span className={state === "wrong" ? "text-danger" : "text-muted"}>{about}</span>
          )}
        </span>
        {children}
      </div>
    </li>
  );
}

/** From the Play Store, or a file the user has. */
function GetGame({
  serial,
  store,
  onDone,
}: {
  serial: string;
  store: boolean;
  onDone: () => void;
}) {
  const queries = useQueryClient();
  const path = { serial };
  const open = useMutation(openStoreMutation());
  const input = useRef<HTMLInputElement>(null);
  const [sent, setSent] = useState(0);
  const install = useMutation({
    mutationFn: (file: File) => upload(serial, file, setSent),
    onSuccess: async () => {
      await queries.invalidateQueries({ queryKey: gameOptions({ path }).queryKey });
      onDone();
    },
  });
  if (install.isPending) {
    return (
      <p role="status" className="text-muted">
        {sent < 1 ? `Copying, ${Math.floor(sent * 100)} %` : "Installing, this takes a minute"}
      </p>
    );
  }
  return (
    <>
      <div className="flex flex-wrap items-center gap-2">
        {store && (
          <Button variant="primary" onClick={() => open.mutateAsync({ path }).catch(() => {})}>
            Open in Play Store
          </Button>
        )}
        <Button onClick={() => input.current?.click()}>Use a file</Button>
        <input
          ref={input}
          type="file"
          accept=".apk,.xapk,.apkm,.apks"
          aria-label="The game's file"
          hidden
          onChange={(event) => {
            const file = event.target.files?.[0];
            if (file) install.mutate(file);
            // The same one can be chosen again.
            event.target.value = "";
          }}
        />
      </div>
      <p className="text-muted">
        An APK, XAPK or APKM, like from{" "}
        <a href={MIRROR} target="_blank" rel="noreferrer" className="text-accent-deep underline">
          APKMirror
        </a>
        . It&apos;s only installed if Supercell signed it.
      </p>
      <Problem error={open.error ?? install.error} />
    </>
  );
}
