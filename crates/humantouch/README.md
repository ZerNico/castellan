# humantouch

Human-like touchscreen gestures, drawn from a profile fitted to one person's real touches. Nothing recorded is replayed: a profile is a set of distributions, and every gesture is generated fresh from them.

## Use

```rust
use humantouch::{Human, Point, Profile, Rect};

let profile: Profile = serde_json::from_str(&std::fs::read_to_string("profile.json")?)?;
let mut human = Human::new(profile, 720.0, seed); // screen height in pixels

let g = human.tap(Rect::new(60.0, 610.0, 90.0, 60.0)); // a button
let g = human.tap(Point::new(640.0, 360.0));           // a spot
let g = human.hold(Point::new(640.0, 360.0), 1.5);
let g = human.taps(&spots);                            // quick burst
let g = human.drag(from, to);                          // ends a little off, like a flick
let g = human.drag_exact(from, to);
let g = human.pinch(center, 0.5);                      // fingers move to half the distance
let wait = human.pause(0.15, 4.0);                     // seconds

for frame in g.frames() {
    println!("{frame}"); // t_us slot down|move|up x y pressure major minor orientation
}
```

## Fit a profile

Record the panel while playing normally, then fit:

```sh
adb shell getevent -lp /dev/input/event2 > info.txt && adb shell wm size >> info.txt
adb exec-out getevent -lt /dev/input/event2 > events.txt
humantouch fit events.txt info.txt profile.json
humantouch check events.txt info.txt profile.json   # recorded vs generated, per feature
```

## What the profile models

- Taps: hold time, pressure ramp to a peak that sags before the lift, contact patch that grows with pressure, finger angle. Aim spreads with the target's size.
- Drags: duration from length, a pause before the finger moves, progress along the path as a lognormal curve (sigma-lognormal strokes, which gives the fling), a bend that peaks late, a small early hook, slow sideways wobble, and a movement threshold that keeps a resting finger perfectly still.
- Pinches: two strokes, the second finger landing a little later.
- Pauses: ordinary gaps and quick-burst gaps, both scaled by a slowly drifting tempo.

Fitting ends with a calibration that generates gestures and nudges the parameters measurement can't recover directly (the dwell, the wobble, the hook, when taps peak) until the generated medians match the recorded ones.

## Injecting

The crate only makes gestures. `crates/touchd` plays the frames on the device.
