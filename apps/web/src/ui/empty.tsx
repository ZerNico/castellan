// What a page shows as long as there's nothing on it: what it's for, and what to do next.

import type { ReactNode } from "react";

export function Empty({
  picture,
  title,
  about,
  children,
}: {
  picture: ReactNode;
  title: string;
  about?: string;
  /** What to do next. */
  children?: ReactNode;
}) {
  return (
    <div className="mx-auto grid min-h-[calc(100dvh-9rem)] w-full max-w-md content-center justify-items-center py-6 text-center">
      <span
        aria-hidden="true"
        className="mb-4 grid size-16 place-items-center rounded-2xl text-accent-deep has-[svg]:border has-[svg]:border-line has-[svg]:bg-card [&_svg]:size-7"
      >
        {picture}
      </span>
      <h2 className="text-xl font-semibold">{title}</h2>
      {about && <p className="mt-1.5 text-muted">{about}</p>}
      {children && (
        <div className="mt-6 flex w-full flex-wrap justify-center gap-2">{children}</div>
      )}
    </div>
  );
}
