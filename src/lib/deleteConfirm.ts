/**
 * Whether deleting from the server asks for the extra step: a box to tick
 * before the confirmation's Delete button works. On unless the user turns it
 * off. The confirmation dialog itself is always shown.
 */
import { m } from "#lib/paraglide/messages.js";

const KEY = "sonarune.deleteAcknowledge";

export function loadDeleteAcknowledge(): boolean {
  try {
    return localStorage.getItem(KEY) !== "0";
  } catch {
    return true;
  }
}

export function setDeleteAcknowledge(enabled: boolean): void {
  try {
    localStorage.setItem(KEY, enabled ? "1" : "0");
  } catch {
    /* no storage: the extra step stays on */
  }
}

/** The statement to tick for a deletion of `count` tracks; none when off. */
export function deleteAcknowledgement(count: number): string | undefined {
  return loadDeleteAcknowledge() ? m.delete_acknowledge({ count }) : undefined;
}
