import { loader } from "@monaco-editor/react";
import type { Monaco } from "@monaco-editor/react";

let pending: Promise<void> | null = null;
let loaded: Monaco | null = null;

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
      loaded = api as unknown as Monaco;
      loader.config({ monaco: loaded });
    })().catch((error: unknown) => {
      pending = null;
      console.error("Monaco failed to load", error);
    });
  }
  return pending;
}

export interface HighlightedLine {
  text: string;
  tokens: { text: string; type: string }[];
}

/**
 * Tokenizes a snippet with the bundled Monaco grammar. The tokens are coloured
 * with the app's own theme tokens instead of `editor.colorize`, because Monaco
 * only injects its token CSS once a full editor has been mounted.
 */
export async function highlightSnippet(
  code: string,
  language: string,
): Promise<HighlightedLine[] | null> {
  await ensureMonaco();
  if (!loaded) return null;
  try {
    const tokenized = loaded.editor.tokenize(code, language);
    const lines = code.split(/\r\n|\r|\n/);
    const count = Math.max(tokenized.length, lines.length);
    return Array.from({ length: count }, (_, index) => {
      const text = lines[index] ?? "";
      const tokens = tokenized[index] ?? [];
      return {
        text,
        tokens: tokens.map((token, tokenIndex) => {
          const end = tokenIndex + 1 < tokens.length ? tokens[tokenIndex + 1].offset : text.length;
          return { text: text.slice(token.offset, end), type: token.type };
        }),
      };
    });
  } catch {
    return null;
  }
}
