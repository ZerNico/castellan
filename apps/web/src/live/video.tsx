// The device's screen as video, which can be touched. The device only records while it's shown.

import { EyeOffIcon, PlayIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Button } from "../ui/button";
import { fingers } from "./fingers";
import { watch } from "./stream";

/** How long to wait before connecting again, in ms. */
const RETRY = 1500;

export function Video({ serial, disabled }: { serial: string; disabled: boolean }) {
  const [shown, setShown] = useState(false);
  return (
    <div className="grid justify-items-start gap-2">
      {shown && <Player serial={serial} />}
      <Button disabled={disabled && !shown} onClick={() => setShown(!shown)}>
        {shown ? <EyeOffIcon aria-hidden="true" /> : <PlayIcon aria-hidden="true" />}
        {shown ? "Hide video" : "Show video"}
      </Button>
    </div>
  );
}

function Player({ serial }: { serial: string }) {
  const video = useRef<HTMLVideoElement>(null);
  const [status, setStatus] = useState<string | null>("Connecting");
  const [ratio, setRatio] = useState(16 / 9);
  const visible = useVisible();
  // Counts up to connect again.
  const [round, setRound] = useState(0);

  useEffect(() => {
    const element = video.current;
    if (!element || !visible) return;
    let again = 0;
    const stream = watch(serial, element, {
      onPicture: ({ width, height }) => {
        setRatio(width / height);
        setStatus(null);
      },
      onEnd: () => {
        setStatus("Connecting");
        again = window.setTimeout(() => setRound((last) => last + 1), RETRY);
      },
    });
    const stop = fingers(element, stream.touch);
    return () => {
      window.clearTimeout(again);
      stop();
      stream.close();
    };
  }, [serial, visible, round]);

  return (
    <div
      className="relative w-full overflow-hidden rounded-xl bg-head"
      style={{ aspectRatio: ratio }}
    >
      <video
        ref={video}
        muted
        playsInline
        disableRemotePlayback
        aria-label="Screen, can be touched"
        className="block size-full touch-none select-none"
      />
      {status && (
        <p className="pointer-events-none absolute inset-0 grid place-items-center text-head-muted">
          {status}
        </p>
      )}
    </div>
  );
}

/** Whether the page is in view. A hidden tab or a locked phone needs no video. */
function useVisible() {
  const [visible, setVisible] = useState(() => !document.hidden);
  useEffect(() => {
    const change = () => setVisible(!document.hidden);
    document.addEventListener("visibilitychange", change);
    return () => document.removeEventListener("visibilitychange", change);
  }, []);
  return visible;
}
