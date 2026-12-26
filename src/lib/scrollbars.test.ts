import { afterEach, describe, expect, it } from "vitest";
import { barAt, watchScrollbars } from "./scrollbars.js";

/** A 200×100 box at the origin whose bars take `bar` pixels (jsdom lays
 *  nothing out). */
function scroller(bar: { x?: number; y?: number }) {
  const element = document.body.appendChild(document.createElement("div"));
  element.getBoundingClientRect = () => new DOMRect(0, 0, 200, 100);
  const size = {
    offsetWidth: 200,
    offsetHeight: 100,
    clientWidth: 200 - (bar.y ?? 0),
    clientHeight: 100 - (bar.x ?? 0),
    clientLeft: 0,
    clientTop: 0,
  };
  for (const [key, value] of Object.entries(size)) {
    Object.defineProperty(element, key, { value });
  }
  return element;
}

function pointer(element: Element, type: string, x: number, y: number, buttons = 0) {
  const event = new MouseEvent(type, { bubbles: true, clientX: x, clientY: y, buttons });
  element.dispatchEvent(event);
}

let stop: (() => void) | undefined;
afterEach(() => {
  stop?.();
  document.body.replaceChildren();
});

describe("barAt", () => {
  it("finds the bar under the point", () => {
    expect(barAt(scroller({ y: 12 }), 195, 50)).toBe("y");
    expect(barAt(scroller({ x: 12 }), 50, 95)).toBe("x");
  });

  it("is null over content, and where there is no bar", () => {
    expect(barAt(scroller({ y: 12 }), 100, 50)).toBeNull();
    expect(barAt(scroller({}), 199, 99)).toBeNull();
  });
});

describe("watchScrollbars", () => {
  it("marks the scroller while the pointer is over its bar", () => {
    const element = scroller({ y: 12 });
    stop = watchScrollbars();
    pointer(element, "pointermove", 195, 50);
    expect(element.getAttribute("data-scrollbar")).toBe("y");
    pointer(element, "pointermove", 100, 50);
    expect(element.hasAttribute("data-scrollbar")).toBe(false);
  });

  it("keeps the mark while the thumb is dragged off the bar", () => {
    const element = scroller({ y: 12 });
    stop = watchScrollbars();
    pointer(element, "pointermove", 195, 50);
    pointer(element, "pointermove", 100, 50, 1);
    expect(element.getAttribute("data-scrollbar")).toBe("y");
    pointer(element, "pointerup", 100, 50);
    expect(element.hasAttribute("data-scrollbar")).toBe(false);
  });
});
