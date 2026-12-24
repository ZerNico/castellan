// What a page shows until it has what it needs, or why it won't.

import { Problem } from "./problem";

/** Quick answers don't flash it: it only shows up after a moment. */
export function Waiting({ problem, error }: { problem?: string | undefined; error?: unknown }) {
  if (error) {
    return (
      <div className="py-16 text-center">
        <Problem error={error} />
      </div>
    );
  }
  return (
    <div className="grid animate-late place-items-center gap-3 px-4 py-20 text-center">
      <span
        aria-hidden="true"
        className="size-6 animate-spin rounded-full border-2 border-line border-t-accent motion-reduce:animate-none"
      />
      <p role="status" className="text-muted">
        {problem ?? "Loading"}
      </p>
    </div>
  );
}
