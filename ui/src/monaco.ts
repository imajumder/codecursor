import { loader } from "@monaco-editor/react";
import type { Monaco } from "@monaco-editor/react";

let pending: Promise<void> | null = null;

/**
 * Loads the bundled Monaco build on demand. The editor is only used by the
 * Explorer, so keeping it out of the boot path means a problem inside Monaco
 * can never leave the main window blank.
 */
export function ensureMonaco(): Promise<void> {
  if (!pending) {
    pending = (async () => {
      const [api, , workerModule] = await Promise.all([
        import("monaco-editor/esm/vs/editor/editor.api"),
        import("monaco-editor/esm/vs/basic-languages/monaco.contribution"),
        import("monaco-editor/esm/vs/editor/editor.worker?worker"),
      ]);
      const EditorWorker = workerModule.default;
      (globalThis as unknown as { MonacoEnvironment?: unknown }).MonacoEnvironment = {
        getWorker() {
          return new EditorWorker();
        },
      };
      loader.config({ monaco: api as unknown as Monaco });
    })().catch((error: unknown) => {
      pending = null;
      console.error("Monaco failed to load", error);
    });
  }
  return pending;
}
