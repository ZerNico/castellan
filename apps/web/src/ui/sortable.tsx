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
}: {
  label: string;
  value: string[];
  name: (key: string) => string;
  render: (key: string) => ReactNode;
  onChange: (value: string[]) => void;
}) {
  return (
    <Parts.Root aria-label={label} value={value} onValueChange={onChange}>
      {({ order }) =>
        order.map((key) => (
          <Parts.Item
            key={key}
            value={key}
            label={name(key)}
            className="flex min-h-11 items-center gap-2 border-t border-line bg-card first:border-0 data-grabbed:relative data-grabbed:z-10 data-grabbed:translate-y-(--drag-y,0) data-grabbed:rounded-lg data-grabbed:border-transparent data-grabbed:shadow-lg"
          >
            <Parts.Handle
              value={key}
              aria-label={`Move ${name(key)}`}
              className="-ml-1.5 grid h-11 w-8 shrink-0 cursor-grab touch-none place-items-center rounded text-muted hover:text-fg"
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
