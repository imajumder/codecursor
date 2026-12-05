/**
 * elkjs optionally runs its layout inside a Node worker thread through the
 * "web-worker" package. A browser build never takes that path, but the static
 * require still ends up in the bundle as a bare specifier, which the webview
 * cannot resolve. Aliasing it to this module keeps the bundle self-contained.
 */
export default class WebWorkerUnavailable {
  constructor() {
    throw new Error("The web-worker package is not available in the browser build.");
  }
}
