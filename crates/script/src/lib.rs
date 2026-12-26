//! Runs attack scripts, written in TypeScript. What they can do is described in
//! `shared.d.ts`, `home.d.ts` and `builder.d.ts`. A script only sees what's in there: no files, no
//! network.

mod strip;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use rquickjs::{CatchResultExt, CaughtError, Context, Function, Module, Runtime};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub use strip::{JavaScript, to_javascript};

/// Where a script fights. They're too different for the same script.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Village {
    Home,
    Builder,
}

/// What a new script starts as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    /// Shows what scripts can do, with any army.
    #[default]
    Example,
    /// An attack with Electro Dragons, only for the home village.
    ElectroDragons,
    /// What the bot does by itself, only for the Builder Base.
    Bot,
}

impl Template {
    pub fn text(self, village: Village) -> &'static str {
        match (self, village) {
            (Self::ElectroDragons, Village::Home) => include_str!("dragons.ts"),
            (_, Village::Home) => include_str!("home.ts"),
            (Self::Bot, Village::Builder) => include_str!("builder/bot.ts"),
            (_, Village::Builder) => include_str!("builder/example.ts"),
        }
    }
}

impl Village {
    /// The types its scripts are written against.
    pub fn types(self) -> &'static str {
        match self {
            Self::Home => concat!(include_str!("shared.d.ts"), include_str!("home.d.ts")),
            Self::Builder => concat!(include_str!("shared.d.ts"), include_str!("builder.d.ts")),
        }
    }
}

const PRELUDE: &str = include_str!("prelude.js");

/// What errors call the script, to tell its lines from ours.
const NAME: &str = "attack";
const MEMORY: usize = 64 * 1024 * 1024;
/// How long a script may calculate without doing anything in the battle.
const THINK: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub x: f64,
    pub y: f64,
}

/// The ground a building stands on: its middle and its tiles along each side.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Square {
    pub x: f64,
    pub y: f64,
    /// 0 for only a place.
    #[serde(default)]
    pub size: f64,
}

/// What a script asks for.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum Request {
    Army,
    Buildings,
    Groups,
    /// Every unit of ours that's likely alive.
    Units,
    /// The fighting heroes, with their health and whether they have their ability.
    Heroes,
    Edge,
    Time,
    /// Seconds until the battle ends.
    TimeLeft,
    Damage,
    /// What's left to take.
    Loot,
    Deploy {
        unit: String,
        at: Vec<Place>,
    },
    Cast {
        spell: String,
        at: Place,
    },
    /// Where a spell hits its target and the most others.
    Cover {
        spell: String,
        target: Square,
        others: Vec<Square>,
    },
    Ability {
        hero: String,
    },
    Wait {
        seconds: f64,
    },
    End,
    Log {
        text: String,
    },
    /// The script made a mistake, and where. What it can do without that part goes on.
    Problem {
        text: String,
    },
    // Only in the Builder Base:
    /// Whether it's the first or the second one.
    Village,
    Place {
        card: usize,
        at: Place,
    },
    Tap {
        card: usize,
    },
}

pub enum Answer {
    Is(Value),
    /// The script made a mistake, like a unit that isn't there. It can catch it.
    Wrong(String),
    /// The battle is over, and so is the script.
    Over,
}

/// Where a script fights: the game, or a simulation.
pub trait Battlefield {
    fn answer(&mut self, request: Request) -> Answer;
}

/// Runs a script until it's done or the battle is over. After a mistake its rules go on, and the
/// battlefield gets told. An error is why it can't run at all, or had to be stopped.
pub fn run(
    script: &str,
    village: Village,
    field: impl Battlefield + 'static,
) -> Result<(), String> {
    let script = Rc::new(to_javascript(script)?);
    let runtime = Runtime::new().map_err(|e| e.to_string())?;
    runtime.set_memory_limit(MEMORY);
    let context = Context::full(&runtime).map_err(|e| e.to_string())?;

    let thinking = Rc::new(RefCell::new(Instant::now()));
    let over = Rc::new(RefCell::new(false));
    let (since, done) = (thinking.clone(), over.clone());
    // Asked again and again while a script calculates. `true` stops it.
    runtime.set_interrupt_handler(Some(Box::new(move || {
        *done.borrow() || since.borrow().elapsed() > THINK
    })));

    let field = Rc::new(RefCell::new(field));
    let (requests, asked, code) = (thinking.clone(), field.clone(), script.clone());
    let ended = over.clone();
    let ask = move |request: String| -> String {
        let answer = match read(&request, &code) {
            Ok(request) => asked.borrow_mut().answer(request),
            Err(e) => Answer::Wrong(e.to_string()),
        };
        *requests.borrow_mut() = Instant::now();
        let answer = match answer {
            Answer::Is(value) => json!({ "is": value }),
            Answer::Wrong(why) => json!({ "wrong": why }),
            Answer::Over => {
                *ended.borrow_mut() = true;
                json!({ "wrong": "The battle is over", "over": true })
            }
        };
        answer.to_string()
    };
    let result = context.with(|ctx| -> Result<(), String> {
        let text = |e: CaughtError| message(&e, &script);
        let ask = Function::new(ctx.clone(), ask).catch(&ctx).map_err(text)?;
        ctx.globals().set("ASK", ask).catch(&ctx).map_err(text)?;
        let builder = village == Village::Builder;
        ctx.globals()
            .set("BUILDER", builder)
            .catch(&ctx)
            .map_err(text)?;
        // It gives back what has to run after the script.
        let finish: Function = ctx.eval(PRELUDE).catch(&ctx).map_err(text)?;
        let module = Module::evaluate(ctx.clone(), NAME, script.code.as_str());
        let played = module.and_then(|module| module.finish::<()>());
        if let Err(problem) = played.catch(&ctx).map_err(text) {
            if *over.borrow() || thinking.borrow().elapsed() > THINK {
                return Err(problem);
            }
            let told = Request::Problem { text: problem };
            field.borrow_mut().answer(told);
            *thinking.borrow_mut() = Instant::now();
        }
        finish.call::<_, ()>(()).catch(&ctx).map_err(text)
    });
    match result {
        _ if *over.borrow() => Ok(()),
        Err(_) if thinking.borrow().elapsed() > THINK => {
            Err("The script calculated for too long, is there an endless loop?".into())
        }
        result => result,
    }
}

/// What a script asks for. A mistake in a rule comes as the error itself.
fn read(request: &str, script: &JavaScript) -> Result<Request, serde_json::Error> {
    #[derive(Deserialize)]
    struct Mistake {
        mistake: String,
        stack: String,
    }
    if let Ok(Mistake { mistake, stack }) = serde_json::from_str(request) {
        let text = located(&mistake, &stack, script);
        return Ok(Request::Problem { text });
    }
    serde_json::from_str(request)
}

fn message(error: &CaughtError, script: &JavaScript) -> String {
    match error {
        CaughtError::Exception(e) => {
            let (what, stack) = (e.message(), e.stack());
            located(
                &what.unwrap_or_default(),
                &stack.unwrap_or_default(),
                script,
            )
        }
        other => other.to_string(),
    }
}

/// An error with where it is in the script, not in what's around it.
fn located(what: &str, stack: &str, script: &JavaScript) -> String {
    let line = stack.lines().find_map(|line| {
        let (_, at) = line.split_once(&format!("({NAME}:"))?;
        let line = at.split([':', ')']).next()?.parse().ok()?;
        Some(script.line(line))
    });
    line.map_or(what.into(), |line| format!("Line {line}: {what}"))
}
