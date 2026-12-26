// Plays a simulated battle, seen from above.

import { PauseIcon, PlayIcon } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { Replay, Said, SaidKind } from "../generated";
import { Button } from "../ui/button";
import { Segments } from "../ui/controls";

/** How high a tile is for its width. */
const RATIO = 0.75;
/** On grass, also at night. */
const GRASS = ["#2c4f26", "#3f7a36", "#4c8c40"] as const;
const COLORS: Record<string, string> = {
  hall: "#e0a030",
  defense: "#c4664f",
  resource: "#c9a7e0",
  wall: "#d8d4c4",
};
const OTHER = "#9d9d8a";
const SPEEDS = ["1", "2", "4", "8"].map((value) => ({ value, label: `${value}×` }));

/** The game's tables mark everything from the Builder Base. */
const BUILDER = "BB ";
/** How much is shown around a base of the Builder Base, in tiles on both sides together. */
const AROUND = 6;

/** How a line of the script's log looks. */
const LINES: Record<SaidKind, string> = {
  log: "",
  did: "text-muted",
  refused: "text-danger",
  problem: "text-danger",
};

const seconds = (ms: number) => `${Math.floor(ms / 1000)} s`;

export function Player({ replay, log }: { replay: Replay; log: Said[] }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const end = replay.frames.at(-1)?.t ?? 0;
  const [now, setNow] = useState(0);
  const [playing, setPlaying] = useState(true);
  const [speed, setSpeed] = useState("2");

  useEffect(() => {
    if (!playing) return;
    let frame = 0;
    let last = performance.now();
    const tick = (at: number) => {
      const passed = (at - last) * Number(speed);
      last = at;
      setNow((time) => Math.min(end, time + passed));
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [playing, speed, end]);
  const running = playing && now < end;

  useEffect(() => {
    if (canvas.current) draw(canvas.current, replay, now);
  }, [replay, now]);

  const at = replay.frames[indexAt(replay, now)];
  const jump = (time: number) => {
    setNow(time);
    setPlaying(false);
  };
  return (
    <div className="grid gap-2">
      <canvas
        ref={canvas}
        width={1200}
        height={900}
        aria-label="The battle, from above"
        className="block w-full rounded-lg"
      />
      <div className="flex flex-wrap items-center gap-3">
        <Button
          aria-label={running ? "Pause" : "Play"}
          onClick={() => {
            if (now >= end) setNow(0);
            setPlaying(!running);
          }}
        >
          {running ? <PauseIcon aria-hidden="true" /> : <PlayIcon aria-hidden="true" />}
        </Button>
        <input
          type="range"
          aria-label="Time"
          min={0}
          max={end}
          value={now}
          onChange={(event) => jump(Number(event.target.value))}
          className="min-w-32 flex-1 accent-accent"
        />
        <Segments label="Speed" value={speed} options={SPEEDS} onChange={setSpeed} />
      </div>
      <p className="text-muted">
        {seconds(now)}, {at?.percent ?? 0}%, {at?.stars ?? 0} {at?.stars === 1 ? "star" : "stars"}
      </p>
      {log.length > 0 && (
        <ol aria-label="What the script did" className="max-h-48 overflow-y-auto">
          {log.map(({ at: when, kind, text }, i) => (
            // Lines have no name of their own and don't change.
            // oxlint-disable-next-line react/no-array-index-key
            <li key={i}>
              <button
                type="button"
                onClick={() => jump(when)}
                className={`flex w-full gap-3 rounded px-1 py-0.5 text-left hover:bg-tint ${when > now ? "opacity-50" : ""}`}
              >
                <span className="w-10 shrink-0 text-right text-muted">{seconds(when)}</span>
                <span className={`min-w-0 break-words ${LINES[kind]}`}>{text}</span>
              </button>
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}

/** The last frame that's not after a time. */
function indexAt({ frames }: Replay, time: number) {
  let [low, high] = [0, frames.length - 1];
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if ((frames[middle]?.t ?? 0) <= time) low = middle;
    else high = middle - 1;
  }
  return low;
}

function draw(canvas: HTMLCanvasElement, replay: Replay, now: number) {
  const context = canvas.getContext("2d");
  if (!context) return;
  const { width, height } = canvas;
  const whole = replay.map + 2 * replay.border;
  const view = viewOf(replay);
  // A tile's width in pixels.
  const k = width / Math.min(whole, view.span);
  const place = (x: number, y: number) =>
    [
      width / 2 + ((x - y) / 2 - view.across) * k,
      height / 2 + ((x + y) / 2 - view.down) * RATIO * k,
    ] as const;
  const box = (x: number, y: number, size: number) => {
    context.beginPath();
    context.moveTo(...place(x, y));
    context.lineTo(...place(x + size, y));
    context.lineTo(...place(x + size, y + size));
    context.lineTo(...place(x, y + size));
    context.closePath();
  };
  const bar = (x: number, y: number, wide: number, share: number, color: string) => {
    context.fillStyle = "rgba(0, 0, 0, 0.6)";
    context.fillRect(x - wide / 2, y, wide, k * 0.2);
    context.fillStyle = color;
    context.fillRect(x - wide / 2, y, wide * share, k * 0.2);
  };

  context.fillStyle = GRASS[0];
  context.fillRect(0, 0, width, height);
  box(-replay.border, -replay.border, whole);
  context.fillStyle = GRASS[1];
  context.fill();
  box(0, 0, replay.map);
  context.fillStyle = GRASS[2];
  context.fill();

  const i = indexAt(replay, now);
  const frame = replay.frames[i];
  if (!frame) return;
  const next = replay.frames[i + 1] ?? frame;
  const part =
    next.t > frame.t ? Math.min(1, Math.max(0, (now - frame.t) / (next.t - frame.t))) : 0;

  context.textAlign = "center";
  for (const spell of replay.spells) {
    if (now < spell.from || now > spell.to) continue;
    const [x, y] = place(spell.x, spell.y);
    const wide = (Math.max(spell.radius, 0.5) * k) / Math.SQRT2;
    context.beginPath();
    context.ellipse(x, y, wide, wide * RATIO, 0, 0, 7);
    context.fillStyle = spell.attacker ? "rgba(190, 110, 255, 0.35)" : "rgba(255, 80, 80, 0.3)";
    context.fill();
    if (!spell.attacker) continue;
    context.fillStyle = "#ffffff";
    context.font = `600 ${k * 0.8}px system-ui`;
    context.fillText(spell.name, x, y);
  }

  const health = healthAt(replay, i);
  const order = replay.buildings.map((building, id) => ({ ...building, id }));
  order.sort((a, b) => a.x + a.y - b.x - b.y);
  for (const { id, x, y, size, name, level, class: kind } of order) {
    const left = health.get(id) ?? 100;
    // Hidden ones show up when they attack.
    if (left < 0) continue;
    const wall = kind === "wall";
    const inset = wall ? 0.08 : 0.25;
    box(x + inset, y + inset, size - 2 * inset);
    context.fillStyle = left > 0 ? (COLORS[kind] ?? OTHER) : "rgba(40, 40, 30, 0.45)";
    context.fill();
    if (wall || left <= 0) continue;
    const [middle, line] = place(x + size / 2, y + size / 2);
    context.fillStyle = "#1d1d1b";
    context.font = `${k * 0.55}px system-ui`;
    context.fillText(plain(name), middle, line);
    context.fillText(String(level), middle, line + k * 0.6);
    if (left < 100) bar(middle, line - k * 1.1, k * 1.6, left / 100, "#7be05a");
  }

  const later = new Map(next.units.map((unit) => [unit[0], unit]));
  for (const [id, fromX, fromY, left] of frame.units) {
    const unit = replay.units[id];
    if (!unit) continue;
    const to = later.get(id);
    const [x, ground] = place(
      to ? fromX + (to[1] - fromX) * part : fromX,
      to ? fromY + (to[2] - fromY) * part : fromY,
    );
    const y = unit.flies ? ground - k * 1.1 : ground;
    const radius = k * (0.2 + 0.07 * Math.sqrt(unit.housing));
    if (unit.flies) {
      context.beginPath();
      context.ellipse(x, ground, radius, radius * 0.6, 0, 0, 7);
      context.fillStyle = "rgba(0, 0, 0, 0.25)";
      context.fill();
    }
    context.beginPath();
    context.arc(x, y, radius, 0, 7);
    context.fillStyle = unit.defends ? "#ff5a5a" : unit.flies ? "#7fd0ff" : "#ffd34d";
    context.fill();
    context.strokeStyle = "rgba(0, 0, 0, 0.6)";
    context.lineWidth = 1.5;
    context.stroke();
    if (unit.housing >= 4) {
      context.fillStyle = "#111111";
      context.font = `600 ${radius * 1.1}px system-ui`;
      context.fillText(plain(unit.name).charAt(0), x, y + radius * 0.4);
    }
    if (left < 100) bar(x, y - radius - k * 0.35, radius * 2.4, left / 100, "#7be05a");
  }

  context.lineWidth = Math.max(1.5, k * 0.09);
  for (const [from, to, x0, y0, x1, y1, attacker, heals] of replay.shots) {
    if (now < from || now > to) continue;
    const share = (now - from) / (to - from);
    const tail = Math.max(0, share - 0.25);
    context.beginPath();
    context.moveTo(...place(mix(x0, x1, tail), mix(y0, y1, tail)));
    context.lineTo(...place(mix(x0, x1, share), mix(y0, y1, share)));
    context.strokeStyle = heals ? "#8dffb0" : attacker ? "#fff3b0" : "#ff7a4d";
    context.stroke();
  }
}

const plain = (name: string) => name.replace(BUILDER, "");

/** What's in view: the middle, across the screen and down, and how many tiles are side by side. At
 * home that's the whole map. */
function viewOf({ map, buildings }: Replay) {
  if (!buildings.some(({ name }) => name.startsWith(BUILDER))) {
    return { across: 0, down: map / 2, span: Infinity };
  }
  const across = buildings.flatMap(({ x, y, size }) => [(x - y - size) / 2, (x - y + size) / 2]);
  const down = buildings.flatMap(({ x, y, size }) => [(x + y) / 2, (x + y) / 2 + size]);
  const [left, right] = [Math.min(...across), Math.max(...across)];
  const [top, bottom] = [Math.min(...down), Math.max(...down)];
  // The picture is 4 to 3, just like a tile.
  const span = Math.max(right - left, bottom - top) + AROUND;
  return { across: (left + right) / 2, down: (top + bottom) / 2, span };
}

const mix = (a: number, b: number, share: number) => a + (b - a) * share;

/** Every building's health in percent that has changed until a frame. */
function healthAt({ frames }: Replay, index: number) {
  const health = new Map<number, number>();
  for (const frame of frames.slice(0, index + 1)) {
    for (const [id, left] of frame.buildings) health.set(id, left);
  }
  return health;
}
