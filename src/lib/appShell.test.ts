import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

// Read from disk (the tests run from the project root): Vitest hands a CSS
// import, `?raw` included, over empty.
const css = readFileSync(resolve("src/app.css"), "utf8");

describe("app shell", () => {
  it("is no scroll container", () => {
    // A box with `overflow: hidden` can still be scrolled by script — a
    // scrollIntoView, a focus — and `.app-root::before` overflows it by 20 %.
    // Revealing the playing queue row once moved the whole shell, title bar
    // and window buttons, out of the window. A `clip` box cannot scroll.
    const rule = css.match(/\.app-root\s*\{[^}]*\}/)?.[0] ?? "";
    expect(rule).toMatch(/overflow:\s*clip;/);
  });
});

describe("scrollbars", () => {
  const read = (path: string) => readFileSync(resolve(path), "utf8");

  it("are not Windows' overlay ones, in any window", () => {
    // Those cover the content and cannot be grabbed once faded out. The
    // windows share one WebView2 environment, so they have to agree.
    for (const path of [
      "src-tauri/tauri.conf.json",
      "src/lib/components/PlayerBar.svelte",
      "src/lib/components/VisualizerProjectorPanel.svelte",
    ]) {
      expect(read(path)).not.toContain("fluentOverlay");
    }
  });

  it("are not switched back to the standard ones by a global rule", () => {
    // `scrollbar-width` or `scrollbar-color` make Chromium ignore the
    // ::-webkit-scrollbar rules.
    expect(css).toContain("::-webkit-scrollbar-thumb");
    expect(css).not.toMatch(/^\s*scrollbar-(width|color):/m);
  });
});
