import { ChevronRightIcon } from "lucide-react";
import type { ComponentType } from "react";

/** One of a few large choices that lead on. */
export function Option({
  Icon,
  title,
  about,
  disabled = false,
  onClick,
}: {
  Icon?: ComponentType<{ className?: string }>;
  title: string;
  about?: string | undefined;
  disabled?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={onClick}
      className="flex min-h-14 w-full items-center gap-3 rounded-xl border border-line bg-card px-3.5 py-2.5 text-left enabled:hover:border-accent enabled:hover:bg-tint disabled:opacity-60"
    >
      {Icon && <Icon className="size-5 shrink-0 text-muted" />}
      <span className="min-w-0 flex-1">
        <span className="block truncate font-semibold">{title}</span>
        {about && <span className="block truncate text-muted">{about}</span>}
      </span>
      {!disabled && <ChevronRightIcon aria-hidden="true" className="size-5 shrink-0 text-muted" />}
    </button>
  );
}
