// The app's button, on ui-sdk's.

import { Button as Base } from "@ui-sdk/react/button";
import type { ComponentProps } from "react";

const variants = {
  primary: "bg-accent text-white hover:bg-accent/85",
  /** On the header. */
  stop: "border border-line bg-card text-danger hover:bg-field",
  plain: "border border-line bg-card hover:bg-page",
  danger: "bg-danger text-field hover:bg-danger/85",
};

/** For parts that are buttons themselves. */
export const buttonClass = (variant: keyof typeof variants) =>
  `inline-flex h-9 shrink-0 items-center justify-center gap-2 rounded-lg px-4 font-semibold transition-colors disabled:pointer-events-none disabled:opacity-50 data-pending:opacity-60 [&_svg]:size-4 ${variants[variant]}`;

type Props = Omit<ComponentProps<typeof Base>, "className"> & {
  variant?: keyof typeof variants;
};

/** Returning a Promise from `onClick` keeps the button pending until it settles. */
export function Button({ variant = "plain", ...props }: Props) {
  return <Base className={buttonClass(variant)} {...props} />;
}
