/** Caps a requestAnimationFrame loop to a frame rate. */
export class FramePacer {
  #next = 0;
  #interval: number;

  constructor(fps: number) {
    this.#interval = 1000 / fps;
  }

  set fps(fps: number) {
    this.#interval = 1000 / fps;
    this.#next = 0;
  }

  /** Whether the refresh at `now` (ms) should be drawn. */
  due(now: number): boolean {
    // Refresh timestamps jitter; a millisecond early still counts.
    if (now < this.#next - 1) return false;
    // Stepping from the previous slot keeps the average rate on displays whose
    // refresh isn't a multiple of it; after a stall, start over from `now`.
    this.#next += this.#interval;
    if (this.#next <= now) this.#next = now + this.#interval;
    return true;
  }
}
