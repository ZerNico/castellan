// The device's screen as video, which can be touched. The device only records while it's shown.

import { AppWindowIcon, EyeOffIcon, PlayIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useDevice } from "../device";
import { useEmulators } from "../devices/emulators";
import { useSettings } from "../settings";
import { Button } from "../ui/button";
import { fingers } from "./fingers";
import { watch } from "./stream";
import { Units } from "./units";

/** How long to wait before connecting again, in ms. */
const RETRY = 1500;
/** How often the preview is loaded again, in ms. */
const AGAIN = 5000;

export function Video({ serial, disabled }: { serial: string; disabled: boolean }) {
  const [shown, setShown] = useState(false);
  const canHide = useEmulators().some((one) => one.device === serial && one.can_hide);
  return (
    <div className="grid gap-2">
      {shown ? (
        <Player serial={serial} />
      ) : (
        <Preview serial={serial} disabled={disabled} onPlay={() => setShown(true)} />
      )}
      {(shown || canHide) && (
        <div className="flex flex-wrap gap-2">
          {canHide && <HideWindow serial={serial} />}
          {shown && (
            <Button onClick={() => setShown(false)}>
              <EyeOffIcon aria-hidden="true" />
              Hide video
            </Button>
          )}
        </div>
      )}
    </div>
  );
}

/** Hides or shows the emulator's own window, which also counts for the next time it starts. */
function HideWindow({ serial }: { serial: string }) {
  const { setupOf, saveDevice } = useSettings();
  const hidden = setupOf(serial).hide_emulator;
  return (
    <Button onClick={() => saveDevice(serial, { hide_emulator: !hidden })}>
      <AppWindowIcon aria-hidden="true" />
      {hidden ? "Show emulator" : "Hide emulator"}
    </Button>
  );
}

/** What the screen showed some seconds ago. A tap starts the video. */
function Preview({
  serial,
  disabled,
  onPlay,
}: {
  serial: string;
  disabled: boolean;
  onPlay: () => void;
}) {
  const { device } = useDevice();
  const playing = device?.bot.state === "playing";
  const visible = useVisible();
  const [at, setAt] = useState(() => Date.now());
  // Without a bot every picture is one more screenshot, so there's only one.
  useEffect(() => {
    if (!visible || !playing) return;
    const timer = window.setInterval(() => setAt(Date.now()), AGAIN);
    return () => window.clearInterval(timer);
  }, [visible, playing]);
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={onPlay}
      aria-label="Show video"
      className="group relative aspect-video w-full overflow-hidden rounded-xl bg-head"
    >
      {!disabled && (
        <img
          src={picture(serial, at)}
          alt=""
          className="size-full object-contain opacity-80 transition-opacity group-hover:opacity-100"
          onLoad={(event) => (event.currentTarget.hidden = false)}
          onError={(event) => (event.currentTarget.hidden = true)}
        />
      )}
      <span className="absolute inset-0 grid place-items-center">
        <span className="grid size-14 place-items-center rounded-full bg-black/60 text-white transition-transform group-hover:scale-105 group-disabled:opacity-40">
          <PlayIcon aria-hidden="true" className="ml-1 size-7 fill-current" />
        </span>
      </span>
    </button>
  );
}

const picture = (serial: string, at: number) =>
  `/api/devices/${encodeURIComponent(serial)}/picture?at=${at}`;

export function Player({ serial }: { serial: string }) {
  const video = useRef<HTMLVideoElement>(null);
  const [status, setStatus] = useState<string | null>("Connecting");
  const [ratio, setRatio] = useState(16 / 9);
  const [poster] = useState(() => picture(serial, Date.now()));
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
        poster={poster}
        muted
        playsInline
        disableRemotePlayback
        aria-label="Screen, can be touched"
        className="block size-full touch-none select-none"
      />
      <Units serial={serial} />
      {status && (
        <p className="pointer-events-none absolute inset-0 grid place-items-center">
          <span className="rounded-lg bg-black/60 px-3 py-1.5 text-white">{status}</span>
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
