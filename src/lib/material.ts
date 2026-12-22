/**
 * The window background: Windows 11's Mica, or AMOLED black (app.css).
 *
 * The choice lives in localStorage ("sonarune.material"); Mica is the default.
 * Whether it can be shown is the backend's answer: where Mica does not exist
 * (before Windows 11, or off Windows) the window stays black. That answer is
 * remembered so app.html can paint the right background before first render.
 */
import { api } from "#lib/api.js";

export type Material = "mica" | "black";

const CHOICE_KEY = "sonarune.material";
/** What was last shown; read by the pre-paint script in app.html. */
const SHOWN_KEY = "sonarune.material.shown";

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

function show(material: Material) {
  document.documentElement.dataset.material = material;
  try {
    localStorage.setItem(SHOWN_KEY, material);
  } catch {
    /* no storage: the next start paints black for a moment */
  }
  window.dispatchEvent(new Event(MATERIAL_CHANGED));
}

// Only the newest request counts: two quick picks must not end on the first.
let latest = 0;

/** Ask for the stored background. Resolves to whether Mica exists here. */
export async function applyMaterial(): Promise<boolean> {
  const request = ++latest;
  const wanted = loadMaterial();
  let supported = false;
  try {
    supported = await api.setWindowMaterial(wanted === "mica");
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
