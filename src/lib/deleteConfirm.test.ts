import { beforeEach, describe, expect, it } from "vitest";
import { deleteAcknowledgement, loadDeleteAcknowledge, setDeleteAcknowledge } from "./deleteConfirm.js";

describe("the extra delete confirmation", () => {
  beforeEach(() => localStorage.clear());

  it("is on until the user turns it off", () => {
    expect(loadDeleteAcknowledge()).toBe(true);
    expect(deleteAcknowledgement(1)).toBeTruthy();
    setDeleteAcknowledge(false);
    expect(loadDeleteAcknowledge()).toBe(false);
    expect(deleteAcknowledgement(1)).toBeUndefined();
  });
});
