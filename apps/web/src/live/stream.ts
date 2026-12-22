// Plays a device's live video in a <video>, and sends touches back.

import type { Picture, Touch } from "../generated";

/** How far behind the newest picture it plays, in seconds, so they come in time. */
const BEHIND = 0.06;
/** It plays faster if it falls behind this much, and jumps ahead if it's more. */
const SLOW = 0.14;
const LATE = 0.5;
/** How much of what was shown is kept. */
const KEEP = 10;

declare global {
  interface Window {
    /** Safari's on iPhones, which don't have the other one. */
    ManagedMediaSource?: typeof MediaSource;
  }
}

export function watch(
  serial: string,
  video: HTMLVideoElement,
  on: { onPicture: (picture: Picture) => void; onEnd: () => void },
) {
  const source = new (window.ManagedMediaSource ?? MediaSource)();
  const url = URL.createObjectURL(source);
  video.src = url;
  const socket = new WebSocket(`/api/devices/${encodeURIComponent(serial)}/live`);
  socket.binaryType = "arraybuffer";

  let buffer: SourceBuffer | null = null;
  // What arrived while the buffer was busy, or before there was one.
  const waiting: (ArrayBuffer | string)[] = [];
  let closed = false;

  const end = () => {
    if (closed) return;
    close();
    on.onEnd();
  };
  const close = () => {
    closed = true;
    socket.close();
    video.removeAttribute("src");
    video.load();
    URL.revokeObjectURL(url);
  };

  const next = () => {
    if (closed || source.readyState !== "open" || buffer?.updating) return;
    if (buffer && follow(video, buffer)) return;
    const part = waiting.shift();
    if (part === undefined) return;
    if (typeof part === "string") {
      const picture = JSON.parse(part) as Picture;
      if (buffer) {
        buffer.changeType(picture.codec);
      } else {
        buffer = source.addSourceBuffer(picture.codec);
        buffer.addEventListener("updateend", next);
        buffer.addEventListener("error", end);
      }
      on.onPicture(picture);
      next();
    } else {
      buffer?.appendBuffer(part);
    }
  };

  source.addEventListener("sourceopen", next);
  socket.addEventListener("message", ({ data }: MessageEvent<ArrayBuffer | string>) => {
    waiting.push(data);
    try {
      next();
    } catch {
      // It can't play this.
      end();
    }
  });
  socket.addEventListener("close", end);

  return {
    touch: (touch: Touch) => {
      if (socket.readyState === WebSocket.OPEN) socket.send(JSON.stringify(touch));
    },
    close,
  };
}

/** Keeps close to the newest picture. Returns whether the buffer is busy after it. */
function follow(video: HTMLVideoElement, buffer: SourceBuffer): boolean {
  const { buffered } = buffer;
  if (!buffered.length) return false;
  // Every picture may stay for 5 s, so the newest one starts that much before the end.
  const newest = buffered.end(buffered.length - 1) - 5;
  if (video.paused || newest - video.currentTime > LATE || video.currentTime > newest + LATE) {
    video.currentTime = Math.max(buffered.start(0), newest - BEHIND);
    if (video.paused) void video.play().catch(() => {});
  }
  video.playbackRate = newest - video.currentTime > SLOW ? 1.15 : 1;
  if (video.currentTime - buffered.start(0) > 2 * KEEP) {
    buffer.remove(0, video.currentTime - KEEP);
    return true;
  }
  return false;
}
