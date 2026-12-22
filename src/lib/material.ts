/**
 * The window background: Windows 11's Mica, or AMOLED black (app.css).
 *
 * The choice lives in localStorage ("sonarune.material"); Mica is the default.
 * Whether it can be shown is the backend's answer: where Mica does not exist
 * (before Windows 11, or off Windows) the window stays black. That answer is
 * remembered so app.html can paint the right background before first render.
 *
 * Mica also comes light or dark ("sonarune.appearance"): following Windows by
 * default, or fixed by the user. Black is always dark.
 */
import { api } from "#lib/api.js";

export type Material = "mica" | "black";
export type Appearance = "system" | "light" | "dark";

const CHOICE_KEY = "sonarune.material";
/** What was last shown; read by the pre-paint script in app.html. */
const SHOWN_KEY = "sonarune.material.shown";
const APPEARANCE_KEY = "sonarune.appearance";
const APPEARANCE_SHOWN_KEY = "sonarune.appearance.shown";

/** Dispatched on `window` once the background changed (the accent is adjusted
 *  for contrast against it, theme.ts). */
export const MATERIAL_CHANGED = "sonarune:material";

export function loadMaterial(): Material {
  try {
    return localStorage.getItem(CHOICE_KEY) === "black" ? "black" : "mica";
  } catch {
    return "mica";
  }
}

export function loadAppearance(): Appearance {
  try {
    const stored = localStorage.getItem(APPEARANCE_KEY);
    return stored === "light" || stored === "dark" ? stored : "system";
  } catch {
    return "system";
  }
}

/** Matches while the window is light; in "system" that is what Windows says. */
const lightQuery = () => window.matchMedia?.("(prefers-color-scheme: light)");

function show(material: Material) {
  const wanted = loadAppearance();
  const light =
    material === "mica" &&
    (wanted === "light" || (wanted === "system" && lightQuery()?.matches === true));
  const appearance = light ? "light" : "dark";
  document.documentElement.dataset.material = material;
  document.documentElement.dataset.appearance = appearance;
  try {
    localStorage.setItem(SHOWN_KEY, material);
    localStorage.setItem(APPEARANCE_SHOWN_KEY, appearance);
  } catch {
    /* no storage: the next start paints black for a moment */
  }
  window.dispatchEvent(new Event(MATERIAL_CHANGED));
}

let watching = false;

/** Repaint when Windows switches between light and dark. */
function watchSystem() {
  const query = lightQuery();
  if (watching || !query) return;
  watching = true;
  query.addEventListener("change", () => {
    const material = document.documentElement.dataset.material;
    if (material === "mica") show(material);
  });
}

// Only the newest request counts: two quick picks must not end on the first.
let latest = 0;

/** Ask for the stored background. Resolves to whether Mica exists here. */
export async function applyMaterial(): Promise<boolean> {
  const request = ++latest;
  const wanted = loadMaterial();
  watchSystem();
  let supported = false;
  try {
    supported = await api.setWindowMaterial(wanted === "mica", loadAppearance());
  } catch {
    /* an old backend or no window: black */
  }
  if (request === latest) show(wanted === "mica" && supported ? "mica" : "black");
  return supported;
}

export function setMaterial(material: Material): Promise<boolean> {
  try {
    localStorage.setItem(CHOICE_KEY, material);
  } catch {
    /* kept for this run only */
  }
  return applyMaterial();
}

export function setAppearance(appearance: Appearance): Promise<boolean> {
  try {
    localStorage.setItem(APPEARANCE_KEY, appearance);
  } catch {
    /* kept for this run only */
  }
  return applyMaterial();
}
