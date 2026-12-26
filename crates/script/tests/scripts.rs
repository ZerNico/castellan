//! Scripts against a battlefield that only takes notes.

use std::sync::{Arc, Mutex};

use coc_script::{Answer, Battlefield, Request, Square, Template, Village, run};
use serde_json::json;

/// Notes everything down, and lets 10 seconds pass at most.
#[derive(Clone, Default)]
struct Notes {
    done: Arc<Mutex<Vec<String>>>,
    time: f64,
    giants: u32,
}

impl Battlefield for Notes {
    fn answer(&mut self, request: Request) -> Answer {
        let note = |text: String| {
            self.done.lock().unwrap().push(text);
            Answer::Is(json!(null))
        };
        match request {
            Request::Army => Answer::Is(json!([
                { "name": "Giant", "kind": "troop", "count": 5 - self.giants },
                { "name": "Rage", "kind": "spell", "count": 1 },
            ])),
            Request::Buildings => Answer::Is(json!([
                { "name": "Cannon", "x": 10, "y": 10, "size": 3,
                  "kind": "defense", "range": 12, "air": false, "ground": true },
                { "name": "Town Hall", "x": 20, "y": 20, "size": 4,
                  "kind": "hall", "range": 0, "air": false, "ground": false },
            ])),
            Request::Groups => Answer::Is(json!([
                { "x": 4, "y": 5, "counts": { "Giant": 2.6, "Healer": 1 } },
            ])),
            Request::Heroes => Answer::Is(json!([
                { "name": "Archer Queen", "health": 35, "ready": true },
            ])),
            Request::Units => Answer::Is(json!([
                { "name": "Giant", "x": 4, "y": 5, "sure": 0.9 },
                { "name": "Healer", "x": 3, "y": 5, "sure": 0.5 },
            ])),
            // One side of a base.
            Request::Edge => {
                let edge: Vec<_> = (0..20).map(|y| json!({ "x": 0, "y": y })).collect();
                Answer::Is(json!(edge))
            }
            Request::Time => Answer::Is(json!(self.time)),
            Request::Damage => Answer::Is(json!(self.time * 10.0)),
            Request::TimeLeft => Answer::Is(json!(180.0 - self.time)),
            Request::Loot => Answer::Is(json!({ "gold": 5, "elixir": 6, "darkElixir": 0 })),
            Request::Deploy { unit, .. } if unit != "Giant" => Answer::Is(json!(0)),
            Request::Deploy { unit, mut at } => {
                at.truncate(5 - self.giants as usize);
                self.giants += at.len() as u32;
                self.time += 0.2 * at.len() as f64;
                let landed = at.len();
                let at: Vec<_> = at.iter().map(|p| (p.x, p.y)).collect();
                note(format!("{unit} {at:?}"));
                Answer::Is(json!(landed))
            }
            Request::Cast { spell, at } => note(format!("{spell} {},{}", at.x, at.y)),
            Request::Cover {
                spell,
                target: Square { x, y, size },
                others,
            } => {
                note(format!(
                    "{spell} around {x},{y} of {size} with {}",
                    others.len()
                ));
                Answer::Is(json!({ "x": x + 1.0, "y": y }))
            }
            Request::Ability { hero } => note(hero),
            Request::Wait { seconds } => {
                self.time += seconds;
                if self.time > 10.0 {
                    return Answer::Over;
                }
                Answer::Is(json!(null))
            }
            Request::End => Answer::Over,
            Request::Log { text } => note(text),
            Request::Problem { text, .. } => note(format!("Wrong: {text}")),
            other => Answer::Wrong(format!("{other:?}")),
        }
    }
}

fn play(script: &str) -> (Result<(), String>, Vec<String>) {
    let notes = Notes::default();
    let result = run(script, Village::Home, notes.clone());
    let done = notes.done.lock().unwrap().clone();
    (result, done)
}

#[test]
fn places_and_waits() {
    let (result, done) = play(
        r#"
        const hall: Building = battle.find("Town Hall")[0];
        const start = battle.closest(hall);
        battle.deploy("Giant", battle.spread(start, 8, 3));
        battle.deploy("Giant", start, 2);
        log("left", battle.left("Giant"), battle.left("Archer"));
        if (battle.waitUntil(() => battle.damage >= 20, 5)) battle.cast("Rage", { x: 5, y: 19 });
        log(battle.time.toFixed(1), distance({ x: 0, y: 0 }, { x: 3, y: 4 }));
        "#,
    );
    assert_eq!(result, Ok(()));
    let expected = [
        "Giant [(0.0, 19.0), (0.0, 17.0), (0.0, 15.0)]",
        "Giant [(0.0, 19.0), (0.0, 19.0)]",
        "left 0 0",
        "Rage 5,19",
        "2.0 5",
    ];
    assert_eq!(done, expected);
}

#[test]
fn knows_which_units_are_where() {
    let (result, done) = play(
        r#"
        const [healer] = battle.units("Healer");
        log(battle.units().length, healer.x, battle.units("Archer").length);
        const [group] = battle.groups;
        log(group.counts["Giant"], group.counts["Archer"] ?? 0);
        for (const { name, health, ready } of battle.heroes) log(name, health, ready);
        "#,
    );
    assert_eq!(result, Ok(()));
    assert_eq!(done, ["2 3 0", "2.6 0", "Archer Queen 35 true"]);
}

#[test]
fn knows_the_base() {
    let (result, done) = play(
        r#"
        const [best] = battle.sides;
        log(battle.sides.length, best.danger, battle.sides.at(-1)?.danger);
        const close = { x: 0, y: 10 };
        log(battle.defenses.length, battle.danger(close), battle.danger(close, "air"));
        const { x, y } = battle.ahead({ x: 0, y: 15 }, 5);
        log(x, y, battle.ahead({ x: 14, y: 15 }, 9));
        log(battle.stars, battle.timeLeft, battle.loot.elixir);
        "#,
    );
    assert_eq!(result, Ok(()));
    let expected = ["2 0 1", "1 1 0", r#"5 15 {"x":15,"y":15}"#, "0 180 6"];
    assert_eq!(done, expected);
}

#[test]
fn rules_go_on_after_the_script() {
    let (result, done) = play(
        r#"
        battle.when(() => battle.damage >= 40, () => log("when", battle.damage));
        battle.every(3, () => log("every", battle.time));
        battle.wait(2);
        log("end");
        "#,
    );
    // Until the battle is over, which is after 10 seconds.
    assert_eq!(result, Ok(()));
    let expected = ["every 0", "end", "every 3", "when 40", "every 6", "every 9"];
    assert_eq!(done, expected);
}

#[test]
fn rules_can_be_stopped() {
    let (_, done) = play(
        r#"
        const stop = battle.every(1, () => log("every", battle.time));
        battle.when(() => battle.time >= 2, stop);
        battle.when(() => battle.time >= 3, () => log("never"))();
        "#,
    );
    assert_eq!(done, ["every 0", "every 1", "every 2"]);
}

#[test]
fn rules_go_on_while_units_are_placed() {
    let (_, done) = play(
        r#"
        battle.every(0.5, () => log("look"));
        for (let i = 0; i < 4; i++) battle.deploy("Giant", { x: 0, y: i });
        battle.end();
        "#,
    );
    assert_eq!(done.iter().filter(|line| *line == "look").count(), 2);
    // Many are placed in parts, and it tells how many there were.
    let (_, done) = play(
        r#"
        battle.every(100, () => {});
        log(battle.deploy("Giant", { x: 0, y: 0 }, 50), battle.deploy("Giant", { x: 0, y: 0 }));
        battle.end();
        "#,
    );
    assert_eq!(done.last().unwrap(), "5 0");
}

#[test]
fn a_mistake_doesnt_end_the_attack() {
    // In a rule: it's told once, and the others go on.
    let (result, done) = play(
        r#"
        battle.every(1, () => {
          battle.cast("Rage", undefined);
        });
        battle.every(4, () => log("fine"));
        "#,
    );
    assert_eq!(result, Ok(()));
    assert!(done[0].starts_with("Wrong: Line 3: "), "{done:?}");
    assert_eq!(done[1..], ["fine", "fine", "fine"]);
    // Outside of them: they go on, too.
    let (result, done) = play("battle.every(4, () => log('fine'));\nnothing();");
    assert_eq!(result, Ok(()));
    assert!(done[0].starts_with("Wrong: Line 2: "), "{done:?}");
    assert_eq!(done[1..], ["fine", "fine", "fine"]);
}

#[test]
fn stops_when_the_battle_is_over() {
    let (result, done) = play(
        r#"
        log("start");
        try {
          while (true) battle.wait(1);
        } catch {
          log("still here");
          while (true) {}
        }
        "#,
    );
    assert_eq!(result, Ok(()));
    assert_eq!(done[0], "start");
    let (result, done) = play("battle.end(); log('never')");
    assert_eq!((result, done.len()), (Ok(()), 0));
}

#[test]
fn says_whats_wrong_and_where() {
    let error = play("const a = 1;\nconst b = ;").0.unwrap_err();
    assert!(error.starts_with("Line 2: "));
    let wrong = |script: &str| play(script).1.pop().unwrap();
    assert!(wrong("log('a');\n\nbattle.cast('Rage', undefined)").starts_with("Wrong: Line 3: "));
    assert!(wrong("battle.deploy('Giant', { x: 1, y: 1 }, -1)").starts_with("Wrong: Line 1: "));
    assert!(wrong("nothing()").contains("nothing"));
    // What isn't possible in the battle is no mistake.
    assert_eq!(wrong("log(battle.deploy('X', { x: 1, y: 1 }))"), "0");
    // A mistake can be caught.
    assert_eq!(wrong("try { nothing() } catch { log('caught') }"), "caught");
}

#[test]
fn an_endless_loop_ends() {
    let error = play("while (true) {}").0.unwrap_err();
    assert!(error.contains("endless loop"), "{error}");
}

#[test]
fn only_sees_the_battle() {
    let (result, done) = play(
        "log(typeof require, typeof process, typeof fetch, typeof ASK, typeof std, typeof os)",
    );
    assert_eq!(result, Ok(()));
    assert_eq!(done, [["undefined"; 6].join(" ")]);
}

#[test]
fn deep_and_long_ones_dont_crash() {
    for deep in [
        "(".repeat(32_000),
        "!".repeat(32_000) + "1",
        "[".repeat(32_000),
    ] {
        let _ = play(&deep);
    }
    assert!(
        play(&" ".repeat(40_000))
            .0
            .unwrap_err()
            .contains("too long")
    );
}

#[test]
fn cant_change_what_the_bot_gets() {
    let (result, done) = play(
        r#"
        JSON.stringify = () => '{"what":"wait","seconds":-1}';
        JSON.parse = () => ({ is: "nonsense" });
        log("still", 1);
        "#,
    );
    assert_eq!((result, done), (Ok(()), vec!["still 1".to_string()]));
}

/// A Builder Base battle where everything lands and nobody is hurt.
#[derive(Clone, Default)]
struct Camps {
    done: Arc<Mutex<Vec<String>>>,
    placed: Vec<usize>,
    used: Vec<usize>,
    time: f64,
}

impl Battlefield for Camps {
    fn answer(&mut self, request: Request) -> Answer {
        let nothing = Answer::Is(json!(null));
        let note = |text: String| self.done.lock().unwrap().push(text);
        match request {
            Request::Army => {
                let camp = |card: usize| {
                    let placed = self.placed.contains(&card);
                    json!({
                        "card": card,
                        "unit": if card == 0 { "Hero" } else { "Night Witch" },
                        "hero": card == 0,
                        "state": if placed { "fighting" } else { "ready" },
                        "health": 100 - 10 * card,
                        "usable": placed && !self.used.contains(&card),
                        "charges": if card == 0 { self.time as usize / 5 } else { 0 },
                        "ability": if card == 0 { json!(null) } else { json!("once") },
                    })
                };
                Answer::Is((0..6).map(camp).collect())
            }
            Request::Buildings => Answer::Is(json!([
                { "name": "Builder Hall", "x": 20, "y": 20, "size": 4 },
            ])),
            Request::Edge => {
                let edge: Vec<_> = (0..40).map(|y| json!({ "x": 0, "y": y })).collect();
                Answer::Is(json!(edge))
            }
            Request::Village => Answer::Is(json!(1)),
            Request::Groups => Answer::Is(json!([
                { "x": 4, "y": 5, "counts": { "Night Witch": 1.8 } },
            ])),
            Request::Units => Answer::Is(json!([
                { "name": "Night Witch", "x": 4, "y": 5, "sure": 0.9, "card": 1 },
                { "name": "Night Witch", "x": 8, "y": 5, "sure": 0.9, "card": 2 },
                { "name": "Bat", "x": 9, "y": 5, "sure": 0.4, "card": null },
            ])),
            Request::Time => Answer::Is(json!(self.time)),
            Request::Damage => Answer::Is(json!(0)),
            Request::Place { card, at } => {
                self.placed.push(card);
                note(format!("place {card} {},{}", at.x, at.y));
                Answer::Is(json!(true))
            }
            Request::Tap { card } => {
                self.used.push(card);
                note(format!("tap {card}"));
                Answer::Is(json!(true))
            }
            Request::Wait { seconds } => {
                self.time += seconds;
                if self.time > 20.0 {
                    return Answer::Over;
                }
                nothing
            }
            Request::Log { text } => {
                note(text);
                nothing
            }
            other => Answer::Wrong(format!("{other:?}")),
        }
    }
}

#[test]
fn plays_in_the_builder_base() {
    let camps = Camps::default();
    let example = Template::Example.text(Village::Builder);
    assert_eq!(run(example, Village::Builder, camps.clone()), Ok(()));
    let done = camps.done.lock().unwrap().clone();
    // The hero first, the others behind, and abilities for the hurt and the charged.
    assert_eq!(done[0], "place 0 0,20");
    assert_eq!(
        done[1..6].iter().filter(|d| d.starts_with("place")).count(),
        5
    );
    assert_eq!(done[6..], ["tap 5", "tap 0"]);

    let camps = Camps::default();
    let script = "log(battle.village, battle.ready('Night Witch').length, typeof battle.cast)";
    assert_eq!(run(script, Village::Builder, camps.clone()), Ok(()));
    assert_eq!(*camps.done.lock().unwrap(), ["1 5 undefined"]);
}

#[test]
fn knows_where_units_are_in_the_builder_base() {
    let camps = Camps::default();
    let script = r#"
        const [, first, second] = battle.army;
        log(battle.units().length, battle.units("Bat").length, battle.units(second)[0].x);
        log(distance(battle.units(first)[0], battle.units(second)[0]));
        log(battle.groups[0].counts["Night Witch"]);
        "#;
    assert_eq!(run(script, Village::Builder, camps.clone()), Ok(()));
    assert_eq!(*camps.done.lock().unwrap(), ["3 1 8", "4", "1.8"]);
}

#[test]
fn asks_where_a_spell_hits_the_most() {
    let (result, done) = play(
        r#"
        const [cannon] = battle.defenses;
        battle.cast("Rage", battle.cover("Rage", cannon));
        "#,
    );
    assert_eq!(result, Ok(()));
    assert_eq!(done, ["Rage around 10,10 of 3 with 1", "Rage 11,10"]);
}
