// A list whose items are moved by a handle, with the pointer or the keyboard.

import { createChange, createReorder, definePrimitive, type ReorderDraft } from "@ui-sdk/core";
import { createParts } from "@ui-sdk/react/primitive";
import { GripVerticalIcon } from "lucide-react";
import type { ReactNode } from "react";

type Options = { value: string[]; onValueChange: (value: string[]) => void };

const sortable = definePrimitive({
  name: "sortable",
  options: { value: "list", onValueChange: "callback" },
  controlled: ["value"],
  state: (options: Options) => ({ value: options.value, moving: null as ReorderDraft | null }),
  sync: (options) => ({ value: options.value }),
  api: (context) => {
    const change = createChange(context);
    return {
      reorder: createReorder(context, {
        slot: "item",
        key: "value",
        draft: "moving",
        set: (value, details) => change("value", value, details),
      }),
    };
  },
  slots: (slot) => ({
    root: slot({
      attrs: () => ({ role: "list" }),
      state: (state, { api }) => ({ order: api.reorder.order(state) }),
      // What was picked up with a key would stay up after a click elsewhere, and nothing else
      // could be moved.
      bind: (el, { api, store }) => {
        const release = () => {
          const { moving } = store.get();
          if (moving && !moving.pointer) api.reorder.cancel();
        };
        el.ownerDocument.addEventListener("pointerdown", release, true);
        return () => el.ownerDocument.removeEventListener("pointerdown", release, true);
      },
    }),
    item: slot<{ value: string; label: string }>({
      props: { value: "string", label: "string" },
      attrs: (state, { key }) => ({
        role: "listitem",
        "data-grabbed": state.moving?.key === key ? "" : undefined,
      }),
      bind: (el, part) => part.api.reorder.bind(el, part),
    }),
    handle: slot<{ value: string }>({
      props: { value: "string" },
      attrs: () => ({ type: "button" }),
      on: {
        keydown: (event, { api, key }) => {
          api.reorder.keydown(event, key);
        },
        pointerdown: (event, { api, key }) => {
          api.reorder.pointerdown(event, key);
        },
      },
    }),
  }),
});

const Parts = createParts(sortable, { root: "div", item: "div", handle: "button" });

/** `render` gives an item's content by its key. */
export function Sortable({
  label,
  value,
  name,
  render,
  onChange,
  cards = false,
}: {
  label: string;
  value: string[];
  name: (key: string) => string;
  render: (key: string) => ReactNode;
  onChange: (value: string[]) => void;
  /** Whether each item is a card of its own, instead of a row. */
  cards?: boolean;
}) {
  return (
    <Parts.Root
      aria-label={label}
      value={value}
      onValueChange={onChange}
      className={cards ? "grid grid-cols-[minmax(0,1fr)] gap-3" : ""}
    >
      {({ order }) =>
        order.map((key) => (
          <Parts.Item
            key={key}
            value={key}
            label={name(key)}
            className={`flex min-w-0 gap-2 border-line bg-card data-grabbed:relative data-grabbed:z-10 data-grabbed:translate-y-(--drag-y,0) data-grabbed:shadow-lg ${cards ? "items-start rounded-xl border pl-3" : "min-h-11 items-center border-t first:border-0 data-grabbed:rounded-lg data-grabbed:border-transparent"}`}
          >
            <Parts.Handle
              value={key}
              aria-label={`Move ${name(key)}`}
              className={`-ml-1.5 grid w-8 shrink-0 cursor-grab touch-none place-items-center rounded text-muted hover:text-fg ${cards ? "h-16" : "h-11"}`}
            >
              <GripVerticalIcon aria-hidden="true" className="size-4" />
            </Parts.Handle>
            {render(key)}
          </Parts.Item>
        ))
      }
    </Parts.Root>
  );
}
