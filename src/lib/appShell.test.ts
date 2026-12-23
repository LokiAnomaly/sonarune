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

  it("are Windows' own in every window, which have to agree", () => {
    const [main] = JSON.parse(read("src-tauri/tauri.conf.json")).app.windows;
    expect(main.scrollBarStyle).toBe("fluentOverlay");
    for (const file of ["PlayerBar", "VisualizerProjectorPanel"]) {
      expect(read(`src/lib/components/${file}.svelte`)).toContain(
        'scrollBarStyle: "fluentOverlay"',
      );
    }
  });

  it("are not restyled on Windows", () => {
    // A rule for the pseudo-element replaces the native bar.
    const rules = css.match(/^.*::-webkit-scrollbar.*\{/gm) ?? [];
    expect(rules.length).toBeGreaterThan(0);
    for (const rule of rules) expect(rule).toContain(':not([data-os="windows"])');
  });
});
