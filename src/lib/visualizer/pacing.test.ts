import { describe, expect, it } from "vitest";
import { FramePacer } from "./pacing.js";

/** Frames drawn in ten seconds on a display refreshing at `hz`. */
function drawnPerSecond(fps: number, hz: number): number {
  const pacer = new FramePacer(fps);
  let drawn = 0;
  for (let i = 0; i < hz * 10; i++) if (pacer.due(1000 + (i * 1000) / hz)) drawn++;
  return drawn / 10;
}

describe("FramePacer", () => {
  it.each([60, 75, 120, 144, 240])("holds 60 fps on a %i Hz display", (hz) => {
    expect(drawnPerSecond(60, hz)).toBeGreaterThanOrEqual(59);
    expect(drawnPerSecond(60, hz)).toBeLessThanOrEqual(61);
  });

  it("holds 30 fps", () => {
    expect(drawnPerSecond(30, 144)).toBeCloseTo(30, 0);
  });

  it("does not catch up in a burst after a stall", () => {
    const pacer = new FramePacer(60);
    expect(pacer.due(1000)).toBe(true);
    expect(pacer.due(5000)).toBe(true);
    expect(pacer.due(5004)).toBe(false);
  });
});
