// How a script did in the simulator, the same for both villages.

import type { ReactNode } from "react";
import { message } from "../settings";
import { Button } from "../ui/button";

export function RunButton({ onClick, disabled }: { onClick: () => void; disabled: boolean }) {
  return (
    <div className="mt-3">
      <Button variant="primary" disabled={disabled} onClick={onClick}>
        Run
      </Button>
    </div>
  );
}

export function Result({
  error,
  problem,
  outcome,
  children,
}: {
  error: unknown;
  problem: string | null | undefined;
  /** `time` in ms. */
  outcome: { percent: number; stars: number; time: number } | null | undefined;
  children: ReactNode;
}) {
  return (
    <div className="grid min-w-0 content-start gap-2">
      {error !== null && (
        <p role="alert" className="text-danger">
          {message(error)}
        </p>
      )}
      {problem && (
        <p role="alert" className="text-danger">
          {problem}
        </p>
      )}
      {outcome && (
        <>
          <p className="text-lg font-semibold">
            {outcome.percent}%, {outcome.stars} {outcome.stars === 1 ? "star" : "stars"} in{" "}
            {Math.round(outcome.time / 1000)} s
          </p>
          {children}
        </>
      )}
    </div>
  );
}
