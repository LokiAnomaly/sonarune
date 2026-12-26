/**
 * Tells every window's lyrics store that the lyrics settings changed, so it
 * drops what it fetched under the old ones. This window hears an event; the
 * others (the projector) see the `storage` write.
 */
export const LYRICS_REVISION_KEY = "sonarune.lyricsRevision";
export const LYRICS_SETTINGS_EVENT = "sonarune:lyrics-settings";

export function announceLyricsSettings(): void {
  try {
    localStorage.setItem(LYRICS_REVISION_KEY, String(Date.now()));
  } catch {
    // Storage unavailable: this window still hears the event.
  }
  window.dispatchEvent(new Event(LYRICS_SETTINGS_EVENT));
}
