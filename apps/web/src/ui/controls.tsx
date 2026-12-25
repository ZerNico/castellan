// Settings' controls: a row with a label, a switch, a number, a choice, and adding names.

import {
  Combobox,
  ComboboxContent,
  ComboboxEmpty,
  ComboboxInput,
  ComboboxItem,
  ComboboxList,
} from "@ui-sdk/react/combobox";
import {
  SegmentedControl,
  SegmentedControlIndicator,
  SegmentedControlItem,
} from "@ui-sdk/react/segmented-control";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@ui-sdk/react/select";
import { Switch as BaseSwitch, SwitchThumb } from "@ui-sdk/react/switch";
import { ChevronDownIcon, XIcon } from "lucide-react";
import { type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { clock, number, readNumber } from "./format";
import { copyPlain, retyped } from "./grouped";
import { Icon } from "./icon";

export const field = "h-9 rounded-lg border border-line bg-field px-2.5 text-base sm:text-sm";
/** Border and shadow are written out: Tailwind's own go through variables, which Safari and the Mac
 * app lose in popups. */
export const floating =
  "rounded-xl border border-solid border-edge bg-field p-1 text-fg [box-shadow:var(--popup-shadow)]";
export const popup = `z-20 max-h-72 overflow-y-auto ${floating}`;
export const option = "rounded-lg px-2.5 py-2 data-highlighted:bg-tint";

export function Row({
  label,
  icon,
  children,
}: {
  label: string;
  /** The game's name of what it's about. */
  icon?: string;
  children: ReactNode;
}) {
  return (
    <label
      data-row=""
      className="flex min-h-12 items-center justify-between gap-3 border-t border-line first-of-type:border-0"
    >
      <span className="flex min-w-0 items-center gap-2">
        {icon && <Icon name={icon} small />}
        {label}
      </span>
      {children}
    </label>
  );
}

/** The same for a control that names itself, like `Segments`. */
export function GroupRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div
      data-row=""
      className="flex min-h-12 items-center justify-between gap-3 border-t border-line first:border-0"
    >
      <span aria-hidden="true">{label}</span>
      {children}
    </div>
  );
}

export function Switch({
  label,
  checked,
  onChange,
}: {
  /** Only if no `Row` around it has one. */
  label?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <BaseSwitch
      aria-label={label}
      checked={checked}
      onCheckedChange={(next) => onChange(next)}
      className="h-6 w-10.5 shrink-0 rounded-full bg-off p-0.75 transition-colors data-checked:bg-accent"
    >
      <SwitchThumb className="block size-4.5 rounded-full bg-white transition-transform data-checked:translate-x-4.5" />
    </BaseSwitch>
  );
}

/** A whole number, saved when it's left or Enter is pressed. */
export function NumberField({
  value,
  onChange,
  ...props
}: {
  /** Only if no `Row` around it has one. */
  label?: string;
  value: number;
  min: number;
  max: number;
  onChange: (value: number) => void;
}) {
  return <Numeric {...props} value={value} onChange={(next) => next !== null && onChange(next)} />;
}

/** The same for one that can be left out. `empty` is what counts then. */
export function OptionalNumberField(props: {
  label?: string;
  value: number | null;
  min: number;
  max: number;
  empty: string;
  onChange: (value: number | null) => void;
}) {
  return <Numeric {...props} />;
}

function Numeric({
  label,
  value,
  min,
  max,
  empty,
  onChange,
}: {
  label?: string | undefined;
  value: number | null;
  min: number;
  max: number;
  empty?: string;
  onChange: (value: number | null) => void;
}) {
  return (
    <TextField
      label={label}
      value={value === null ? "" : number(value)}
      ifEmpty={empty}
      // The longest number has to fit, too.
      digits={Math.max(number(max).length, empty?.length ?? 0)}
      isWrong={(text) => readNumber(text) === null}
      onChange={(text) => {
        const next = text ? readNumber(text) : null;
        onChange(next === null ? null : Math.min(max, Math.max(min, next)));
      }}
    />
  );
}

/** Anything between two numbers. Each one takes the other along. */
export function RangeField({
  label,
  value: { from, to },
  min,
  max,
  onChange,
}: {
  label: string;
  value: { from: number; to: number };
  min: number;
  max: number;
  onChange: (value: { from: number; to: number }) => void;
}) {
  return (
    <span className="flex items-center gap-1.5">
      <NumberField
        label={`${label}, at least`}
        value={from}
        min={min}
        max={max}
        onChange={(next) => onChange({ from: next, to: Math.max(next, to) })}
      />
      –
      <NumberField
        label={`${label}, at most`}
        value={to}
        min={min}
        max={max}
        onChange={(next) => onChange({ from: Math.min(from, next), to: next })}
      />
    </span>
  );
}

/** Saved when it's left or Enter is pressed. Empty goes back to what it was, unless `ifEmpty` says
 * what happens then. */
export function TextField({
  label,
  value,
  digits,
  ifEmpty,
  maxLength,
  isWrong,
  onChange,
}: {
  label?: string | undefined;
  value: string;
  /** Only for numbers: how many have to fit. */
  digits?: number;
  ifEmpty?: string | undefined;
  maxLength?: number;
  /** What can't be saved stays as it's typed, and is marked. */
  isWrong?: (text: string) => boolean;
  onChange: (value: string) => void;
}) {
  // What's typed until it's saved.
  const [typed, setTyped] = useState<string | null>(null);
  const [wrong, setWrong] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  // Where the cursor belongs once the gaps have changed.
  const cursor = useRef<number | null>(null);
  useLayoutEffect(() => {
    if (cursor.current !== null) input.current?.setSelectionRange(cursor.current, cursor.current);
    cursor.current = null;
  });
  const commit = () => {
    const text = typed?.trim();
    if (text && isWrong?.(text)) return setWrong(true);
    if (text !== undefined && text !== value && (text || ifEmpty)) onChange(text);
    setTyped(null);
  };
  return (
    <input
      ref={input}
      aria-label={label}
      aria-invalid={wrong || undefined}
      value={typed ?? value}
      placeholder={ifEmpty}
      maxLength={maxLength}
      inputMode={digits ? "text" : undefined}
      onFocus={(event) => {
        if (digits) event.currentTarget.select();
      }}
      onChange={(event) => {
        setWrong(false);
        const { value: text, selectionStart } = event.target;
        if (!digits) return setTyped(text);
        const next = retyped(text, selectionStart ?? text.length, typed ?? value);
        cursor.current = next.cursor;
        setTyped(next.text);
      }}
      onCopy={digits ? copyPlain : undefined}
      onCut={
        digits
          ? (event) => {
              copyPlain(event);
              const { value: text, selectionStart: from, selectionEnd: to } = event.currentTarget;
              if (from === null || to === null || from === to) return;
              const next = retyped(text.slice(0, from) + text.slice(to), from, "");
              cursor.current = next.cursor;
              setTyped(next.text);
            }
          : undefined
      }
      onBlur={commit}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
        if (event.key === "Escape" && typed !== null) {
          event.stopPropagation();
          setWrong(false);
          setTyped(null);
        }
      }}
      // Two paddings and the borders, and letters are about as wide as digits.
      style={digits ? { width: `max(5rem, calc(${digits}ch + 1.75rem))` } : undefined}
      className={`${field} min-w-0 aria-invalid:border-danger aria-invalid:outline-danger ${digits ? "shrink-0 text-right" : "w-full"}`}
    />
  );
}

/** Adds one of the options to something. Gone when there's nothing left to add. */
export function Add({
  label,
  options,
  onAdd,
}: {
  label: string;
  options: Option[];
  onAdd: (value: string) => void;
}) {
  if (!options.length) return null;
  return (
    <Select
      value={null}
      placeholder={label}
      onValueChange={(next) => {
        if (next !== null) onAdd(next);
      }}
    >
      <SelectTrigger
        aria-label={label}
        className="flex h-11 items-center gap-1.5 rounded font-semibold text-accent-deep"
      >
        <SelectValue />
        <ChevronDownIcon aria-hidden="true" className="size-4" />
      </SelectTrigger>
      <SelectContent className={popup}>
        {options.map(({ value, label: text }) => (
          <SelectItem key={value} value={value} label={text} className={option}>
            {text}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

/** A time of the day, in minutes after midnight. Saved when it's left or Enter is pressed. */
export function TimeField({
  label,
  value,
  onChange,
}: {
  label: string;
  value: number;
  onChange: (value: number) => void;
}) {
  const [typed, setTyped] = useState<string | null>(null);
  const commit = () => {
    const [hour, minute] = (typed ?? "").split(":").map(Number);
    // It's empty while it isn't complete.
    if (hour !== undefined && minute !== undefined) onChange(hour * 60 + minute);
    setTyped(null);
  };
  return (
    <input
      type="time"
      aria-label={label}
      value={typed ?? clock(value)}
      onChange={(event) => setTyped(event.target.value)}
      onBlur={commit}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
      }}
      className={field}
    />
  );
}

/** `icon` is the game's name of what it is, and `node` is shown instead of the label. */
export type Option = { value: string; label: string; icon?: string; node?: ReactNode };

export function Choice({
  label,
  value,
  options,
  onChange,
}: {
  label?: string;
  value: string;
  options: Option[];
  onChange: (value: string) => void;
}) {
  return (
    <Select
      value={value}
      items={options}
      onValueChange={(next) => {
        if (next !== null && next !== value) onChange(next);
      }}
    >
      <SelectTrigger
        aria-label={label}
        className={`${field} flex max-w-56 min-w-0 items-center justify-between gap-2`}
      >
        {options.find((one) => one.value === value)?.node ?? <SelectValue className="truncate" />}
        <ChevronDownIcon aria-hidden="true" className="size-4 shrink-0 text-muted" />
      </SelectTrigger>
      <SelectContent
        className={popup}
        // In a `Row`, whose label would click the trigger again and open it right away.
        onClick={(event) => event.preventDefault()}
      >
        {options.map(({ value: key, label: text, node }) => (
          <SelectItem key={key} value={key} label={text} className={option}>
            {node ?? text}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

/** A few choices side by side. */
export function Segments({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: Option[];
  onChange: (value: string) => void;
}) {
  return (
    <SegmentedControl
      aria-label={label}
      value={value}
      onValueChange={(next) => {
        if (next) onChange(next);
      }}
      className="relative flex shrink-0 rounded-lg bg-line/60 p-0.75"
    >
      <SegmentedControlIndicator className="absolute top-(--segmented-control-indicator-top) left-(--segmented-control-indicator-left) h-(--segmented-control-indicator-height) w-(--segmented-control-indicator-width) rounded-md bg-card shadow-sm transition-all not-data-visible:hidden data-[activation-direction=none]:transition-none" />
      {options.map(({ value: key, label: text }) => (
        <SegmentedControlItem
          key={key}
          value={key}
          className="relative grid h-7.5 min-w-9 place-items-center rounded-md px-2.5 text-muted data-checked:font-semibold data-checked:text-fg"
        >
          {text}
        </SegmentedControlItem>
      ))}
    </SegmentedControl>
  );
}

/** Searches a name and adds it. */
export function AddName({
  label,
  options,
  onAdd,
}: {
  label: string;
  options: Option[];
  onAdd: (value: string) => void;
}) {
  return (
    <Combobox
      autoHighlight
      // It empties after each choice, and nothing stays chosen: it only adds.
      multiple
      value={[]}
      onValueChange={([value]) => {
        if (typeof value === "string") onAdd(value);
      }}
    >
      <ComboboxInput aria-label={label} placeholder={label} className={`${field} mt-2 w-full`} />
      <ComboboxContent className={popup}>
        <ComboboxEmpty className="px-2.5 py-2 text-muted empty:hidden">Nothing found</ComboboxEmpty>
        <ComboboxList>
          {options.map(({ value, label: text, icon }) => (
            <ComboboxItem
              key={value}
              value={value}
              label={text}
              className={`${option} flex items-center gap-2.5 ${icon ? "py-1" : ""}`}
            >
              {icon && <Icon name={icon} />}
              {text}
            </ComboboxItem>
          ))}
        </ComboboxList>
      </ComboboxContent>
    </Combobox>
  );
}

export function RemoveButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button
      type="button"
      aria-label={label}
      onClick={onClick}
      className="grid size-9 shrink-0 place-items-center rounded-lg text-muted hover:bg-page hover:text-fg"
    >
      <XIcon aria-hidden="true" className="size-4" />
    </button>
  );
}
