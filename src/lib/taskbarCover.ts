/**
 * Whether the taskbar preview shows the album cover instead of the window
 * (Windows; taskbar.rs). Off unless the user turns it on.
 */
import { api } from "#lib/api.js";

const KEY = "sonarune.taskbarCover";

export function loadTaskbarCover(): boolean {
  try {
    return localStorage.getItem(KEY) === "1";
  } catch {
    return false;
  }
}

export function applyTaskbarCover(): void {
  void api.setTaskbarCover(loadTaskbarCover()).catch(() => {
    /* an old backend or no window: the preview shows the window */
  });
}

export function setTaskbarCover(enabled: boolean): void {
  try {
    localStorage.setItem(KEY, enabled ? "1" : "0");
  } catch {
    /* kept for this run only */
  }
  void api.setTaskbarCover(enabled).catch(() => {});
}
