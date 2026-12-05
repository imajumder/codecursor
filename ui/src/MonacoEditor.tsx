import { useEffect, useState } from "react";
import Editor, { type EditorProps } from "@monaco-editor/react";
import { ensureMonaco } from "./monaco";

export function MonacoEditor(props: EditorProps) {
  const [ready, setReady] = useState(false);

  useEffect(() => {
    let active = true;
    void ensureMonaco().then(() => {
      if (active) setReady(true);
    });
    return () => {
      active = false;
    };
  }, []);

  if (!ready) {
    return <div className="p-4 text-sm text-muted">Loading editor…</div>;
  }

  return <Editor {...props} />;
}
