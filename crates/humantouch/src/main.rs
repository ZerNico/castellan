//! humantouch fit EVENTS INFO PROFILE        fit a profile from a getevent log
//! humantouch check EVENTS INFO PROFILE      compare generated and recorded touches
//! humantouch gen PROFILE HEIGHT tap X Y [W H] | drag X0 Y0 X1 Y1 | pinch CX CY ZOOM | hold X Y SECONDS
//!                                           print injector frames for one gesture

use humantouch::getevent::{self, Panel};
use humantouch::{Human, Point, Profile, Rect, math};
use std::process::exit;

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("{path}: {e}");
        exit(1)
    })
}

fn touches(events: &str, info: &str) -> Vec<humantouch::Touch> {
    let panel = Panel::from_info(&read(info)).unwrap_or_else(|| {
        eprintln!("{info}: no panel size or axis ranges");
        exit(1)
    });
    getevent::parse(&read(events), &panel)
}

fn num(s: &str) -> f64 {
    s.parse().unwrap_or_else(|_| {
        eprintln!("not a number: {s}");
        exit(2)
    })
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    match a.as_slice() {
        ["fit", events, info, out] => {
            let p = Profile::fit(&touches(events, info));
            std::fs::write(out, serde_json::to_string_pretty(&p).unwrap()).unwrap();
            println!(
                "fitted on {} taps, {} drags, {} pinches",
                p.fitted_on.0, p.fitted_on.1, p.fitted_on.2
            );
        }
        ["check", events, info, profile] => {
            let p: Profile = serde_json::from_str(&read(profile)).unwrap();
            print!("{}", p.compare(&touches(events, info), 1));
        }
        ["gen", profile, h, gesture @ ..] => {
            let p: Profile = serde_json::from_str(&read(profile)).unwrap();
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos() as u64;
            let mut human = Human::new(p, num(h), seed);
            let g = match gesture {
                ["tap", x, y] => human.tap(Point::new(num(x), num(y))),
                ["tap", x, y, w, h] => human.tap(Rect::new(num(x), num(y), num(w), num(h))),
                ["taps", spots @ ..] if !spots.is_empty() && spots.len() % 2 == 0 => {
                    let spots: Vec<Rect> = spots
                        .chunks(2)
                        .map(|p| Point::new(num(p[0]), num(p[1])).into())
                        .collect();
                    human.taps(&spots)
                }
                ["hold", x, y, s] => human.hold(Point::new(num(x), num(y)), num(s)),
                ["drag", x0, y0, x1, y1] => {
                    human.drag(Point::new(num(x0), num(y0)), Point::new(num(x1), num(y1)))
                }
                ["pinch", cx, cy, z] => human.pinch(Point::new(num(cx), num(cy)), num(z)),
                _ => usage(),
            };
            for f in g.frames() {
                println!("{f}");
            }
        }
        ["dump", events, info] => {
            println!("{}", serde_json::to_string(&touches(events, info)).unwrap())
        }
        ["sample", profile, n] => {
            // Generated gestures as JSON, in screen heights, for plots.
            let p: Profile = serde_json::from_str(&read(profile)).unwrap();
            let mut h = Human::new(p, 1.0, 7);
            let mut r = math::Rng::new(9);
            let mut out = Vec::new();
            for i in 0..num(n) as usize {
                let g = if i % 2 == 0 {
                    h.tap(Point::new(r.range(0.2, 1.6), r.range(0.15, 0.85)))
                } else {
                    let (x, y) = (r.range(0.3, 1.5), r.range(0.2, 0.8));
                    let (l, a) = (r.range(0.1, 0.6), r.range(0.0, std::f64::consts::TAU));
                    h.drag(
                        Point::new(x, y),
                        Point::new(x + l * a.cos(), y + l * a.sin()),
                    )
                };
                out.push(g);
            }
            println!("{}", serde_json::to_string(&out).unwrap());
        }
        _ => usage(),
    }
}

fn usage() -> ! {
    eprintln!(
        "usage: humantouch fit|check EVENTS INFO PROFILE, or humantouch gen PROFILE HEIGHT tap X Y|hold X Y S|drag X0 Y0 X1 Y1|pinch CX CY ZOOM"
    );
    exit(2)
}
