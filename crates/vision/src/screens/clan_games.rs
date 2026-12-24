//! The Clan Games: the way to them, their challenges, and what one of them is about.

use coc_game::Frame;

use crate::scene::{Area, Color, Number, Scene, Text, color, middle};
use crate::text::lettering::Lettering;

/// Their title in the list of events, and their button from there.
const ENTRY: (&str, f64) = ("Clan Games", 14.75);
const ENTRIES: Area = Area {
    from: middle(-318.0, 100.0),
    to: middle(-312.0, 480.0),
};
const OPEN: (&str, f64) = ("Open", 12.75);
const OPENS: (f64, f64) = (587.7, 135.1);

/// One of the window's tabs.
const TAB: Text<'static> = Text::at("Rewards", middle(174.9, 45.3), 12.75)
    .fit(FIT)
    .in_front();
/// How well a text has to fit, from -1 to 1.
const FIT: f32 = 0.78;

/// The middles of the four columns of challenges, from the screen's middle, and how far down
/// they go.
const COLUMNS: [f64; 4] = [-81.8, 55.6, 192.9, 330.2];
const ROWS: std::ops::Range<u32> = 100..480;
/// The bar at the bottom of a challenge has its points. From a column's middle to where it's
/// only the bar's color, and how high it is.
const BAR: f64 = -44.4;
const BAR_HIGH: std::ops::Range<f64> = 18.0..32.0;
/// From the middle of the bar to the middle of the challenge, and to its rim.
const TILE: (f64, f64) = (0.0, -55.0);
const RIM: (f64, f64) = (-54.2, -64.0);
/// The points, from the middle of the bar.
const POINTS: (f64, f64, f64) = (29.0, 5.3, 15.25);

/// A bar's color if the challenge can be started, and the rim's if it's for the home village.
const CAN_START: Color = Color::new([83, 224, 82], 12);
const FOR_HOME: Color = Color::new([92, 145, 209], 12);
/// The rim of the one that's running.
const IS_RUNNING: Color = Color::new([238, 204, 68], 12);

/// The button that shows after a tap on a challenge: its size, and how far above it the title
/// is.
struct Button {
    text: &'static str,
    size: f64,
    title: f64,
}

const START: Button = Button {
    text: "Start",
    size: 15.75,
    title: 173.8,
};
const TRASH: Button = Button {
    text: "Trash",
    size: 16.0,
    title: 193.3,
};
const BUTTONS: Area = Area {
    from: middle(-520.0, 100.0),
    to: middle(520.0, 480.0),
};
/// The title: from the button's middle to its own, and its size. The best one counts, so it
/// doesn't have to fit as well.
const TITLE: (f64, f64) = (-72.6, 14.0);
const TITLE_FIT: f32 = 0.6;

/// A challenge that can be started.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    /// Its middle, in pixels.
    pub at: (f64, f64),
    pub points: u32,
    /// Whether it's for the home village, not for the Builder Base.
    pub home: bool,
}

/// Where to tap in the list of events to open them, if they run and are in view.
pub fn entry(frame: &Frame, lettering: &Lettering) -> Option<(f64, f64)> {
    let scene = Scene::new(frame, lettering);
    let title = scene.search(ENTRY.0, ENTRY.1, ENTRIES, FIT)?;
    let button = Text::at(OPEN.0, scene.place(title.at).plus(OPENS.0, OPENS.1), OPEN.1);
    scene.find(&button.fit(FIT)).map(|found| found.at)
}

/// Whether their window is open.
pub fn is_open(frame: &Frame, lettering: &Lettering) -> bool {
    Scene::new(frame, lettering).shows(&TAB)
}

/// Where the challenge is that's running. It's always the first one, and golden.
pub fn running(frame: &Frame) -> Option<(f64, f64)> {
    let rim = |y: &f64| IS_RUNNING.is(color(frame, middle(COLUMNS[0] + RIM.0, *y)));
    let golden: Vec<f64> = ROWS.map(f64::from).filter(rim).collect();
    let y = golden.get(golden.len() / 2)?;
    (golden.len() > 40).then(|| middle(COLUMNS[0], *y).on(frame))
}

/// The challenges in view that can be started. While one is running there are none.
pub fn tiles(frame: &Frame, lettering: &Lettering) -> Vec<Tile> {
    let scene = Scene::new(frame, lettering);
    let tile = |(column, line): (f64, f64)| {
        let bar = middle(column, line);
        let (right, below, size) = POINTS;
        let points = scene.number(&Number::ending(bar.plus(right, below), size))?;
        Some(Tile {
            at: bar.plus(TILE.0, TILE.1).on(frame),
            points,
            home: FOR_HOME.is(color(frame, bar.plus(RIM.0, RIM.1))),
        })
    };
    let bars = |column: f64| bars(frame, column).into_iter().map(move |y| (column, y));
    COLUMNS
        .into_iter()
        .flat_map(bars)
        .filter_map(tile)
        .collect()
}

/// The middle lines of the bars in a column whose challenges can be started.
fn bars(frame: &Frame, column: f64) -> Vec<f64> {
    let (mut out, mut top) = (Vec::new(), None);
    for y in ROWS.map(f64::from) {
        let green = CAN_START.is(color(frame, middle(column + BAR, y)));
        match top {
            None if green => top = Some(y),
            Some(start) if !green => {
                if BAR_HIGH.contains(&(y - start)) {
                    out.push((start + y) / 2.0);
                }
                top = None;
            }
            _ => {}
        }
    }
    out
}

/// What the challenge that was tapped is called, one of `titles`, and its Start.
pub fn chosen<'a>(
    frame: &Frame,
    lettering: &Lettering,
    titles: impl Iterator<Item = &'a str>,
) -> Option<(&'a str, (f64, f64))> {
    about(frame, lettering, START, titles)
}

/// What the running challenge is called after it was tapped, one of `titles`.
pub fn run<'a>(
    frame: &Frame,
    lettering: &Lettering,
    titles: impl Iterator<Item = &'a str>,
) -> Option<&'a str> {
    about(frame, lettering, TRASH, titles).map(|(title, _)| title)
}

/// The title over a button, and where that is.
fn about<'a>(
    frame: &Frame,
    lettering: &Lettering,
    button: Button,
    titles: impl Iterator<Item = &'a str>,
) -> Option<(&'a str, (f64, f64))> {
    let scene = Scene::new(frame, lettering);
    let found = scene.search(button.text, button.size, BUTTONS, FIT)?;
    let (aside, size) = TITLE;
    let place = scene.place(found.at).plus(aside, -button.title);
    let title = Text::at("", place, size).off(4.5, 3.6).fit(TITLE_FIT);
    let titles = titles.map(|title| (title, title.to_string()));
    Some((scene.which(title, titles)?, found.at))
}
