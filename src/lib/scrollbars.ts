/**
 * WinUI's scrollbar opens up -- track, arrows, a wider thumb -- while the
 * pointer is anywhere over it. CSS can only tell which *part* of a
 * `::-webkit-scrollbar` is hovered, so the scroller under the pointer is
 * marked here: `data-scrollbar="x"` or `"y"` (app.css).
 */

/** Which of `element`'s own bars the point is over, if any. */
export function barAt(element: Element, x: number, y: number): "x" | "y" | null {
  if (!(element instanceof HTMLElement)) return null;
  const rect = element.getBoundingClientRect();
  if (x < rect.left || x > rect.right || y < rect.top || y > rect.bottom) return null;
  // Past the content box (borders included) is where a bar sits; an element
  // without one has no difference between the two sizes.
  const barWidth = element.offsetWidth - element.clientWidth - 2 * element.clientLeft;
  const barHeight = element.offsetHeight - element.clientHeight - 2 * element.clientTop;
  if (barWidth > 0 && x >= rect.left + element.clientLeft + element.clientWidth) return "y";
  if (barHeight > 0 && y >= rect.top + element.clientTop + element.clientHeight) return "x";
  return null;
}

export function watchScrollbars(doc: Document = document): () => void {
  let marked: Element | null = null;

  function mark(element: Element | null, axis: "x" | "y" | null) {
    if (marked && (marked !== element || !axis)) marked.removeAttribute("data-scrollbar");
    marked = axis ? element : null;
    if (axis) element?.setAttribute("data-scrollbar", axis);
  }

  function update(event: PointerEvent) {
    // A button held down is a drag: the bar stays open though the pointer
    // leaves it, and a drag that merely crosses a bar opens none.
    if (event.buttons !== 0 && event.type === "pointermove") return;
    const element = event.target instanceof Element ? event.target : null;
    mark(element, element ? barAt(element, event.clientX, event.clientY) : null);
  }
  const leave = () => mark(null, null);

  doc.addEventListener("pointermove", update, { passive: true });
  doc.addEventListener("pointerup", update, { passive: true });
  doc.documentElement.addEventListener("pointerleave", leave);
  return () => {
    doc.removeEventListener("pointermove", update);
    doc.removeEventListener("pointerup", update);
    doc.documentElement.removeEventListener("pointerleave", leave);
    leave();
  };
}
