// The way to the native side, or to the demo when the page is opened in a normal browser.
export const { invoke, listen } = window.__TAURI__
  ? { invoke: window.__TAURI__.core.invoke, listen: window.__TAURI__.event.listen }
  : await import("./demo.js");

const system = matchMedia("(prefers-color-scheme: dark)");
export const mode = () => localStorage.getItem("theme");
export const isDark = () => (mode() ? mode() === "dark" : system.matches);
/** Calls f now and whenever light or dark changes, in this window or another. */
export function onTheme(f) {
  const go = () => { document.documentElement.style.colorScheme = isDark() ? "dark" : "light"; f(isDark()); };
  system.addEventListener("change", go);
  addEventListener("storage", (e) => { if (e.key === "theme") go(); });
  addEventListener("theme", go);
  go();
}
export function setMode(value) {
  if (value) localStorage.setItem("theme", value);
  else localStorage.removeItem("theme");
  dispatchEvent(new Event("theme"));
}
