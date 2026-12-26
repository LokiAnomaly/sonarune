import { beforeEach, describe, expect, it, vi } from "vitest";

const setWindowMaterial = vi.fn<(mica: boolean, appearance: string) => Promise<boolean>>();
vi.mock("#lib/api.js", () => ({ api: { setWindowMaterial } }));

const { applyMaterial, loadAppearance, loadMaterial, setAppearance, setMaterial } = await import("./material.js");
const shown = () => document.documentElement.dataset.material;

describe("window background", () => {
  beforeEach(() => {
    localStorage.clear();
    setWindowMaterial.mockReset().mockResolvedValue(true);
  });

  it("is Mica unless the user chose black", async () => {
    expect(loadMaterial()).toBe("mica");
    await applyMaterial();
    expect(setWindowMaterial).toHaveBeenLastCalledWith(true, "system");
    expect(shown()).toBe("mica");
  });

  it("keeps the user's black", async () => {
    await setMaterial("black");
    expect(setWindowMaterial).toHaveBeenLastCalledWith(false, "system");
    expect(loadMaterial()).toBe("black");
    expect(shown()).toBe("black");
  });

  it("stays black where Mica does not exist, without forgetting the choice", async () => {
    setWindowMaterial.mockResolvedValue(false);
    expect(await applyMaterial()).toBe(false);
    expect(shown()).toBe("black");
    expect(loadMaterial()).toBe("mica");
  });

  it("ends on the newest of two quick picks", async () => {
    let answerFirst!: (v: boolean) => void;
    setWindowMaterial.mockReturnValueOnce(new Promise((r) => (answerFirst = r)));
    const first = setMaterial("mica");
    await setMaterial("black");
    answerFirst(true);
    await first;
    expect(shown()).toBe("black");
  });

  it("follows Windows until the user picks light or dark", async () => {
    expect(loadAppearance()).toBe("system");
    await setAppearance("light");
    expect(setWindowMaterial).toHaveBeenLastCalledWith(true, "light");
    expect(document.documentElement.dataset.appearance).toBe("light");
    await setAppearance("dark");
    expect(document.documentElement.dataset.appearance).toBe("dark");
  });

  it("keeps black dark", async () => {
    await setAppearance("light");
    await setMaterial("black");
    expect(document.documentElement.dataset.appearance).toBe("dark");
  });
});
