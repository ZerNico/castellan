// Whether a device can be played: what works and what's missing.

import { useMutation } from "@tanstack/react-query";
import { CheckIcon, XIcon } from "lucide-react";
import type { Step } from "../generated";
import { checkMutation } from "../generated/@tanstack/react-query.gen";
import { message } from "../settings";
import { Button } from "../ui/button";

const STEPS: Record<Step, string> = {
  game: "Game",
  screen: "Screen",
  touch: "Touch",
  village: "Village",
};

export function Check({ serial, disabled }: { serial: string; disabled: boolean }) {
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
      <Button
        disabled={disabled && !check.isPending}
        onClick={() => check.mutateAsync({ path: { serial } }).catch(() => {})}
      >
        {check.isPending ? "Checking" : "Check device"}
      </Button>
      {check.error && (
        <p role="alert" className="mt-2 text-danger">
          {message(check.error)}
        </p>
      )}
    </div>
  );
}
