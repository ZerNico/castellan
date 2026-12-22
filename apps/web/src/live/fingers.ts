// Turns the pointers on an element into touches, and the mouse wheel into two fingers that zoom.

import type { Touch } from "../generated";

/** How far from the pointer the wheel's two fingers start, in parts of the width. */
const START = 0.12;
const LEAST = 0.03;
const MOST = 0.3;
/** They're lifted when the wheel rests for this long, in ms. */
const REST = 150;

export function fingers(element: HTMLElement, send: (touch: Touch) => void): () => void {
  const down = new Map<number, number>();
  // Only the latest place counts, so moves are sent once per frame.
  const moved = new Map<number, Touch>();
  let frame = 0;

  const flush = () => {
    cancelAnimationFrame(frame);
    frame = 0;
    moved.forEach((touch) => send(touch));
    moved.clear();
  };
  const move = (touch: Touch) => {
    moved.set(touch.finger, touch);
    frame ||= requestAnimationFrame(flush);
  };
  const place = (event: MouseEvent) => {
    const box = element.getBoundingClientRect();
    return { x: (event.clientX - box.x) / box.width, y: (event.clientY - box.y) / box.height };
  };

  const start = (event: PointerEvent) => {
    if (event.button !== 0 || wheel) return;
    event.preventDefault();
    element.setPointerCapture(event.pointerId);
    let finger = 0;
    while ([...down.values()].includes(finger)) finger++;
    down.set(event.pointerId, finger);
    send({ finger, what: "down", ...place(event) });
  };
  const drag = (event: PointerEvent) => {
    const finger = down.get(event.pointerId);
    if (finger !== undefined) move({ finger, what: "move", ...place(event) });
  };
  const lift = (event: PointerEvent) => {
    const finger = down.get(event.pointerId);
    if (finger === undefined) return;
    flush();
    down.delete(event.pointerId);
    send({ finger, what: "up", ...place(event) });
  };

  let wheel: { x: number; y: number; apart: number; rest: number } | null = null;
  const pinch = (what: Touch["what"]) => {
    if (!wheel) return;
    const { x, y, apart } = wheel;
    for (const [finger, side] of [-1, 1].entries()) {
      const touch: Touch = { finger, what, x: x + side * apart, y };
      if (what === "move") move(touch);
      else send(touch);
    }
  };
  const liftPinch = () => {
    if (!wheel) return;
    window.clearTimeout(wheel.rest);
    flush();
    pinch("up");
    wheel = null;
  };
  const zoom = (event: WheelEvent) => {
    event.preventDefault();
    if (down.size) return;
    if (!wheel) {
      wheel = { ...place(event), apart: START, rest: 0 };
      pinch("down");
    }
    window.clearTimeout(wheel.rest);
    const apart = wheel.apart * Math.exp(-event.deltaY / 300);
    wheel.apart = Math.min(MOST, Math.max(LEAST, apart));
    pinch("move");
    wheel.rest = window.setTimeout(liftPinch, REST);
  };

  const stop = new AbortController();
  const { signal } = stop;
  element.addEventListener("pointerdown", start, { signal });
  element.addEventListener("pointermove", drag, { signal });
  element.addEventListener("pointerup", lift, { signal });
  element.addEventListener("pointercancel", lift, { signal });
  element.addEventListener("wheel", zoom, { signal, passive: false });
  element.addEventListener("contextmenu", (event) => event.preventDefault(), { signal });
  return () => {
    // The server lifts whatever is still down when the connection ends.
    cancelAnimationFrame(frame);
    if (wheel) window.clearTimeout(wheel.rest);
    stop.abort();
  };
}
