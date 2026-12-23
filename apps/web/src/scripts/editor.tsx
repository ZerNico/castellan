// A small code editor for TypeScript.

import { javascript } from "@codemirror/lang-javascript";
import { EditorView } from "@codemirror/view";
import { basicSetup } from "codemirror";
import { useEffect, useRef } from "react";

const look = EditorView.theme({
  "&": { fontSize: "13px" },
  "&.cm-focused": { outline: "none" },
  ".cm-gutters": { backgroundColor: "transparent", border: "none", color: "var(--color-muted)" },
  ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "var(--color-tint)" },
  ".cm-content": { fontFamily: "ui-monospace, Menlo, Consolas, monospace" },
});

/** `text` is what it starts with, afterwards it belongs to the editor. */
export function Editor({
  label,
  text,
  onChange,
}: {
  label: string;
  text: string;
  onChange?: (text: string) => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const start = useRef(text);
  const changed = useRef(onChange);
  useEffect(() => {
    changed.current = onChange;
  }, [onChange]);
  useEffect(() => {
    if (!box.current) return;
    const view = new EditorView({
      doc: start.current,
      parent: box.current,
      extensions: [
        basicSetup,
        javascript({ typescript: true }),
        look,
        EditorView.lineWrapping,
        EditorView.contentAttributes.of({ "aria-label": label }),
        EditorView.editable.of(Boolean(changed.current)),
        EditorView.updateListener.of((update) => {
          if (update.docChanged) changed.current?.(update.state.doc.toString());
        }),
      ],
    });
    return () => view.destroy();
  }, [label]);
  return <div ref={box} className="overflow-hidden rounded-lg border border-line bg-white" />;
}
