import { describe, expect, it, vi } from "vitest";
import "./selectKeys.js";
import { controlOwnsKey } from "./controls.js";

describe("keys in an open dropdown", () => {
  document.body.innerHTML = "<select><option>a</option></select>";
  const option = document.querySelector("option")!;
  const press = (key: string) => new KeyboardEvent("keydown", { key, bubbles: true });

  it("belong to the dropdown, not to global shortcuts", () => {
    expect(controlOwnsKey(option, press(" "))).toBe(true);
  });

  it("keeps Escape from whatever is around it", () => {
    const listener = vi.fn();
    window.addEventListener("keydown", listener);
    option.dispatchEvent(press("Escape"));
    expect(listener).not.toHaveBeenCalled();
    option.dispatchEvent(press("a"));
    expect(listener).toHaveBeenCalledOnce();
    window.removeEventListener("keydown", listener);
  });
});
