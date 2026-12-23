/**
 * Escape in an open dropdown closes the dropdown only. The list is part of the
 * page (app.css), so the key would also reach the dialog or popover around it
 * and close that too. Import before anything else listens on `window`.
 */
if (typeof window !== "undefined") {
  window.addEventListener(
    "keydown",
    (event) => {
      if (event.key === "Escape" && event.target instanceof HTMLOptionElement) {
        // Stops the app's listeners, not the WebView closing the list.
        event.stopImmediatePropagation();
      }
    },
    true,
  );
}
