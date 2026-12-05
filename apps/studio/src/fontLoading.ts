/** Loads the catalog fonts into the page and re-renders text once they arrive,
 * so canvas measurement (model/textFit.ts) never sticks with a fallback font. */
import { useSyncExternalStore } from "react";
import { fontFaceCss } from "./model/fonts";

let loaded = 0;
const listeners = new Set<() => void>();

export function installFonts() {
  const style = document.createElement("style");
  style.dataset.studioFonts = "";
  style.textContent = fontFaceCss();
  document.head.append(style);
  document.fonts?.addEventListener("loadingdone", () => {
    loaded++;
    listeners.forEach((listener) => listener());
  });
}

/** Changes whenever the browser finishes loading fonts. */
export function useFontsLoaded(): number {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => loaded,
    () => loaded,
  );
}
