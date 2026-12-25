//! Spells while farming: which one is next, and where it helps most right now.
//! Attack scripts don't use this, they decide themselves.

use coc_game::Building;
use coc_script::Square;

use crate::attack::plan;
use crate::config::Goal;

/// How far ahead of the units a spell that helps them goes, in tiles. They walk
/// on while it works.
const AHEAD: f64 = 2.5;
/// Units go to the nearest buildings, so this many tell the direction.
const NEXT: usize = 3;
/// Defenses this close to units can hit them, in tiles.
const NEAR: f64 = 9.0;
/// How dangerous the defenses around units have to be together, for Healing, for Rage and Haste,
/// and for the Grand Warden. See `plan::danger`.
const HEALS: f64 = 4.0;
const PUSHES: f64 = 2.5;
pub const PROTECTS: f64 = 4.0;
/// So many buildings close by are worth a push, too.
const CORE: usize = 6;
/// How dangerous a defense has to be to freeze it. The Eagle Artillery is, however rarely it
/// shoots.
const FREEZES: f64 = 2.0;
/// A circle on the map that holds a group of units, in tiles.
pub const GROUP: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Aim {
    /// Helps units where they are.
    Units,
    /// Harms defenses, or keeps them busy.
    Defenses,
}

/// By the names in the game's tables. The others need a plan to be of use, so
/// farming leaves them.
fn aim(spell: &str) -> Option<Aim> {
    match spell {
        "Rage" | "Healing" | "Haste" => Some(Aim::Units),
        "Freeze" | "Lightning" | "Earthquake" | "Skeleton Spell" | "Bat Spell" => {
            Some(Aim::Defenses)
        }
        _ => None,
    }
}

/// How things are when a spell is looked for.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment<'a> {
    /// Whether it's better to cast it now than to wait for a better moment.
    pub late: bool,
    /// Where heroes are who lost much of their health.
    pub hurt: &'a [(f64, f64)],
    /// The middles of defenses that are frozen.
    pub frozen: &'a [(f64, f64)],
}

fn center(b: &Building) -> (f64, f64) {
    let half = f64::from(b.size) / 2.0;
    (f64::from(b.a) + half, f64::from(b.b) + half)
}

/// The defenses that aren't frozen.
pub fn defenses(standing: &[&Building], frozen: &[(f64, f64)]) -> Vec<Square> {
    let defenses = standing.iter().filter(|b| plan::danger(&b.name) > 0.0);
    let squares = defenses.map(|b| {
        let (x, y) = center(b);
        Square {
            x,
            y,
            size: f64::from(b.size),
        }
    });
    squares
        .filter(|one| !frozen.contains(&(one.x, one.y)))
        .collect()
}

fn apart(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// How dangerous it is for units at a place, by the defenses that can hit them there.
pub fn threat(place: (f64, f64), standing: &[&Building]) -> f64 {
    let near = standing.iter().filter(|b| apart(place, center(b)) < NEAR);
    near.map(|b| plan::danger(&b.name)).sum()
}

/// Whether units at a place have use for a spell right now.
fn needs(spell: &str, place: (f64, f64), standing: &[&Building], moment: Moment<'_>) -> bool {
    let threat = threat(place, standing);
    match spell {
        "Healing" => {
            let hurt = moment
                .hurt
                .iter()
                .any(|hero| apart(*hero, place) < 1.5 * GROUP);
            // Without defenses nobody gets hurt any more.
            threat >= HEALS || hurt && threat > 0.0
        }
        _ => {
            let near = standing
                .iter()
                .filter(|b| apart(place, center(b)) < 1.5 * GROUP);
            threat >= PUSHES || near.count() >= CORE
        }
    }
}

/// The order to cast spells in, given with how many there are: one of each in
/// turn. Those farming has no use for are left out.
pub fn order(spells: &[(&str, u32)]) -> Vec<usize> {
    let most = spells.iter().map(|(_, count)| *count).max().unwrap_or(0);
    let useful = |turn: u32| {
        let all = spells.iter().enumerate();
        all.filter(move |(_, (name, count))| *count > turn && aim(name).is_some())
            .map(|(i, _)| i)
    };
    (0..most).flat_map(useful).collect()
}

/// Whether a spell helps units where they are.
pub fn helps(spell: &str) -> bool {
    aim(spell) == Some(Aim::Units)
}

/// Where a spell helps most, on the map. `groups` are where units are, the
/// largest first, and `standing` the buildings that are left. Places of
/// spells that still work are `busy`. `None` if there's
/// no good place at the moment, or nobody needs it yet.
pub fn place(
    spell: &str,
    goal: Goal,
    groups: &[(f64, f64)],
    standing: &[&Building],
    busy: &[(f64, f64)],
    moment: Moment<'_>,
) -> Option<(f64, f64)> {
    // It destroys a drill in a few strikes, wherever it stands.
    if goal == Goal::DarkElixir && spell == "Lightning" {
        let drill = |b: &&&Building| b.name == "Dark Elixir Drill";
        if let Some(drill) = standing.iter().find(drill) {
            return Some(center(drill));
        }
    }
    match aim(spell)? {
        Aim::Units => groups.iter().find_map(|group| {
            let group = *group;
            if !moment.late && !needs(spell, group, standing, moment) {
                return None;
            }
            let mut next: Vec<(f64, f64)> = standing.iter().map(|b| center(b)).collect();
            next.sort_by(|a, b| apart(*a, group).total_cmp(&apart(*b, group)));
            next.truncate(NEXT);
            // Without buildings the battle is over.
            let n = next.len() as f64;
            let sum = next.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0, s.1 + p.1));
            let goal = (n > 0.0).then(|| (sum.0 / n, sum.1 / n))?;
            let part = (AHEAD / apart(group, goal).max(0.1)).min(1.0);
            let place = (
                group.0 + (goal.0 - group.0) * part,
                group.1 + (goal.1 - group.1) * part,
            );
            let free = busy.iter().all(|other| apart(*other, place) > GROUP);
            free.then_some(place)
        }),
        Aim::Defenses => {
            let near = |b: &&&Building| {
                let danger = plan::danger(&b.name);
                let waits = spell == "Freeze" && !moment.late;
                let worth = !waits || danger >= FREEZES || b.name == "Eagle Artillery";
                // It does nothing for a while.
                let frozen = spell == "Freeze" && moment.frozen.contains(&center(b));
                danger > 0.0
                    && worth
                    && !frozen
                    && groups.iter().any(|group| apart(*group, center(b)) < NEAR)
            };
            let danger = |b: &&&Building| plan::danger(&b.name);
            let all = standing.iter().filter(near);
            let worst = all.max_by(|a, b| danger(a).total_cmp(&danger(b)))?;
            Some(center(worst))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATE: Moment<'static> = Moment {
        late: true,
        hurt: &[],
        frozen: &[],
    };

    fn building(name: &str, a: i32, b: i32) -> Building {
        Building {
            name: name.into(),
            a,
            b,
            size: 2,
        }
    }

    #[test]
    fn casts_one_of_each_in_turn() {
        let spells = [("Rage", 2), ("Jump", 3), ("Freeze", 1)];
        assert_eq!(order(&spells), [0, 2, 0]);
        assert!(order(&[("Clone", 2)]).is_empty());
    }

    #[test]
    fn helps_the_largest_group_on_its_way() {
        let tower = building("Archer Tower", 19, 9);
        let far = building("Gold Mine", 39, 39);
        let groups = [(10.0, 10.0), (30.0, 30.0)];
        let place =
            |standing: &[&Building]| place("Rage", Goal::Loot, &groups, standing, &[], LATE);
        assert_eq!(place(&[&tower]), Some((12.5, 10.0)));
        assert_eq!(place(&[]), None);
        // Not past what's next.
        let close = building("Cannon", 10, 9);
        assert_eq!(place(&[&close]), Some((11.0, 10.0)));
        assert!(place(&[&tower, &far]).is_some());
        // The first group has a spell already.
        let busy = [(12.0, 10.0)];
        let next = super::place("Rage", Goal::Loot, &groups, &[&far], &busy, LATE).unwrap();
        assert!(next.0 > 30.0);
    }

    #[test]
    fn harms_the_strongest_defense_that_can_hit_units() {
        let cannon = building("Cannon", 12, 10);
        let inferno = building("Inferno Tower", 15, 10);
        let scatter = building("Scattershot", 40, 10);
        let storage = building("Gold Storage", 10, 10);
        let standing = [&cannon, &inferno, &scatter, &storage];
        let at = |groups: &[(f64, f64)]| place("Freeze", Goal::Loot, groups, &standing, &[], LATE);
        assert_eq!(at(&[(10.0, 10.0)]), Some((16.0, 11.0)));
        assert_eq!(at(&[]), None);
        assert_eq!(at(&[(10.0, 40.0)]), None);
    }

    #[test]
    fn lightning_hits_drills_for_dark_elixir() {
        let cannon = building("Cannon", 12, 10);
        let drill = building("Dark Elixir Drill", 40, 10);
        let at = |goal, standing: &[&Building]| {
            place("Lightning", goal, &[(10.0, 10.0)], standing, &[], LATE)
        };
        let both = [&cannon, &drill];
        assert_eq!(at(Goal::DarkElixir, &both), Some((41.0, 11.0)));
        assert_eq!(at(Goal::Loot, &both), Some((13.0, 11.0)));
        // Once they're gone it's like any other attack.
        assert_eq!(at(Goal::DarkElixir, &[&cannon]), Some((13.0, 11.0)));
    }

    #[test]
    fn waits_until_someone_needs_it() {
        let inferno = building("Inferno Tower", 14, 9);
        let wizard = building("Wizard Tower", 9, 14);
        let cannon = building("Cannon", 6, 9);
        let mine = building("Gold Mine", 12, 9);
        let units = [(10.0, 10.0)];
        let at = |spell, standing: &[&Building], hurt: &[(f64, f64)], busy: &[(f64, f64)]| {
            let moment = Moment {
                late: false,
                hurt,
                frozen: busy,
            };
            place(spell, Goal::Loot, &units, standing, busy, moment)
        };
        assert_eq!(at("Healing", &[&cannon, &mine], &[], &[]), None);
        assert!(at("Healing", &[&inferno, &wizard], &[], &[]).is_some());
        // A hero who's hurt is reason enough, but not once it's quiet.
        assert!(at("Healing", &[&cannon], &[(11.0, 10.0)], &[]).is_some());
        assert_eq!(at("Healing", &[&mine], &[(11.0, 10.0)], &[]), None);
        assert_eq!(at("Rage", &[&mine], &[], &[]), None);
        assert!(at("Rage", &[&inferno], &[], &[]).is_some());
        assert_eq!(at("Freeze", &[&cannon], &[], &[]), None);
        let frozen = at("Freeze", &[&inferno, &wizard], &[], &[]).unwrap();
        assert_eq!(frozen, (15.0, 10.0));
        assert_eq!(
            at("Freeze", &[&inferno, &wizard], &[], &[frozen]),
            Some((10.0, 15.0))
        );
        // Later any of them is fine.
        let late = |spell| place(spell, Goal::Loot, &units, &[&cannon], &[], LATE);
        assert!(late("Freeze").is_some() && late("Rage").is_some());
    }
}
