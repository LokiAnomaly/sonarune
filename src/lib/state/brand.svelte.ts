/**
 * Where the app's icon and name sit: in the title bar (the default), or at the
 * top of the sidebar.
 */
const KEY = "sonarune.brandInTitleBar";

function load(): boolean {
  try {
    return localStorage.getItem(KEY) !== "0";
  } catch {
    return true;
  }
}

class BrandStore {
  inTitleBar = $state(load());

  set(inTitleBar: boolean) {
    this.inTitleBar = inTitleBar;
    try {
      localStorage.setItem(KEY, inTitleBar ? "1" : "0");
    } catch {
      /* kept for this run only */
    }
  }
}

export const brand = new BrandStore();
