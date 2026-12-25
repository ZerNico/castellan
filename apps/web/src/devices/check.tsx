// Whether a device can be played: what works and what's missing.

import { useMutation } from "@tanstack/react-query";
import { CheckIcon, XIcon } from "lucide-react";
import type { ReactNode } from "react";
import type { Step } from "../generated";
import { checkMutation } from "../generated/@tanstack/react-query.gen";
import { Button } from "../ui/button";
import { Problem } from "../ui/problem";

const STEPS: Record<Step, string> = {
  game: "Game",
  screen: "Screen",
  touch: "Touch",
  village: "Village",
};

export function Check({
  serial,
  disabled,
  running,
  children,
}: {
  serial: string;
  disabled: boolean;
  running: boolean;
  /** Beside its button. */
  children?: ReactNode;
}) {
  const check = useMutation(checkMutation());
  return (
    <div className="mt-3 border-t border-line pt-3">
      {check.data && (
        <ul className="mb-3 grid gap-1.5">
          {check.data.map(({ step, fine, text }) => (
            <li key={step} className="flex items-start gap-2">
              {fine ? (
                <CheckIcon aria-label="Fine" className="mt-0.5 size-4 shrink-0 text-accent" />
              ) : (
                <XIcon aria-label="Missing" className="mt-0.5 size-4 shrink-0 text-danger" />
              )}
              <span className="w-16 shrink-0 text-muted">{STEPS[step]}</span>
              <span className={`min-w-0 break-words ${fine ? "" : "text-danger"}`}>{text}</span>
            </li>
          ))}
        </ul>
      )}
      <div className="flex flex-wrap gap-2">
        {children}
        <Button
          disabled={disabled && !check.isPending}
          onClick={() => check.mutateAsync({ path: { serial } }).catch(() => {})}
        >
          {check.isPending ? "Checking" : "Check device"}
        </Button>
      </div>
      {disabled && !check.isPending && (
        <p className="mt-2 text-muted">{running ? "Bot is running" : "Not connected"}</p>
      )}
      <div className="mt-2">
        <Problem error={check.error} />
      </div>
    </div>
  );
}
