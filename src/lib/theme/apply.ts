// One place that turns the saved theme setting into the page's data-theme, and the chosen accent
// colour into its --accent. Every window (the main one, new download, progress, video) calls
// this, so a theme follows everywhere.
import "@fontsource-variable/figtree";
import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";

export type ThemePref = "dark" | "light" | "system" | "dock" | "pine";

/// The accent colours on offer (Settings → App). An empty choice: the theme's own (Pine mint,
/// Dock amber, Obsidian and Light green). Each reads on both dark and light backgrounds.
export const ACCENTS: { id: string; name: string; color: string }[] = [
  { id: "amber", name: "Amber", color: "#f0a63c" },
  { id: "mint", name: "Mint", color: "#3ecf8e" },
  { id: "sky", name: "Sky", color: "#4ea8f5" },
  { id: "indigo", name: "Indigo", color: "#7c86f7" },
  { id: "violet", name: "Violet", color: "#a67cf0" },
  { id: "rose", name: "Rose", color: "#f06292" },
  { id: "coral", name: "Coral", color: "#f2774f" },
  { id: "lime", name: "Lime", color: "#a3d14a" },
  { id: "teal", name: "Teal", color: "#2bc4c4" },
  { id: "gold", name: "Gold", color: "#e8c547" },
];

/// A darker shade of an accent for the light theme, where the bright one is hard to read.
function forLight(hex: string): string {
  return `color-mix(in oklab, ${hex} 72%, #000)`;
}

export function applyTheme(pref: string | undefined, accent?: string) {
  // ?theme= and ?accent= in the address win (the demo pages and screenshots use them).
  const q = typeof location !== "undefined" ? new URLSearchParams(location.search) : null;
  const t = q?.get("theme") ?? pref ?? "pine";
  const name = t === "system" ? (matchMedia("(prefers-color-scheme: light)").matches ? "light" : "pine") : ["light", "dark", "dock"].includes(t) ? t : "pine";
  const root = document.documentElement;
  root.dataset.theme = name;
  const id = q?.get("accent") ?? accent ?? "";
  // One of the offered colours, or the person's own.
  const color = /^#[0-9a-f]{6}$/i.test(id) ? id : ACCENTS.find((a) => a.id === id)?.color;
  if (color) root.style.setProperty("--accent", name === "light" ? forLight(color) : color);
  else root.style.removeProperty("--accent");
  return name;
}
