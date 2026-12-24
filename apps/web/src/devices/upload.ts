// Sends the game's file. `fetch` can't tell how far it is.

import type { Problem } from "../generated";

/** `onSent` hears how much of it was sent, from 0 to 1. */
export function upload(serial: string, file: File, onSent: (part: number) => void): Promise<void> {
  onSent(0);
  return new Promise((resolve, reject) => {
    const request = new XMLHttpRequest();
    request.open("PUT", `/api/devices/${encodeURIComponent(serial)}/game`);
    request.setRequestHeader("content-type", "application/octet-stream");
    request.responseType = "json";
    request.upload.addEventListener("progress", ({ loaded, total }) => onSent(loaded / total));
    request.upload.addEventListener("load", () => onSent(1));
    request.addEventListener("load", () => {
      if (request.status < 300) return resolve();
      const problem = request.response as Problem | null;
      reject(new Error(problem?.message ?? "That didn't work"));
    });
    request.addEventListener("error", () => reject(new Error("The connection was lost")));
    request.send(file);
  });
}
