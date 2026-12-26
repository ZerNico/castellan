//! Decides when a running battle isn't worth more time.

use std::time::Duration;

use coc_vision::Loot;

use crate::config::End;

const NO_LOOT: &str = "no new loot";
const NO_DAMAGE: &str = "no new damage";

/// Whether a battle is only ended because nothing happens any more. What's left can change that.
pub fn is_stuck(why: &str) -> bool {
    [NO_LOOT, NO_DAMAGE].contains(&why)
}

/// Follows a battle's loot and damage.
#[derive(Default)]
pub struct Watch {
    /// What was read last, and since when it's been the same.
    loot: Option<(Loot, Duration)>,
    damage: Option<(u32, Duration)>,
}

/// A look at a battle. What can't be read at the moment is `None`.
#[derive(Clone, Copy, Default)]
pub struct Look {
    /// Since the battle's start.
    pub time: Duration,
    pub loot: Option<Loot>,
    pub damage: Option<u32>,
    pub star: bool,
}

impl Watch {
    /// Why to end it, if it should.
    pub fn over(&mut self, end: &End, look: Look) -> Option<&'static str> {
        follow(&mut self.loot, look.loot, look.time);
        follow(&mut self.damage, look.damage, look.time);
        let (done, _) = self.damage?;
        if end.not_before.is_some_and(|least| done < least) {
            return None;
        }
        if end.damage.is_some_and(|enough| done >= enough) {
            return Some("enough damage");
        }
        let seconds = |limit: Option<u32>| limit.map(|limit| Duration::from_secs(limit.into()));
        let since = |last: Option<Duration>, limit: Option<u32>| {
            last.zip(seconds(limit))
                .is_some_and(|(last, limit)| look.time - last >= limit)
        };
        let left = self
            .loot
            .map(|(loot, _)| loot.gold.saturating_add(loot.elixir));
        let reasons = [
            (end.star && look.star, "there's a star"),
            (
                left.zip(end.loot_left)
                    .is_some_and(|(left, least)| left <= least),
                "hardly any loot left",
            ),
            (since(self.loot.map(|(_, at)| at), end.no_loot), NO_LOOT),
            (
                since(self.damage.map(|(_, at)| at), end.no_damage),
                NO_DAMAGE,
            ),
            (
                seconds(end.seconds).is_some_and(|limit| look.time >= limit),
                "it took long enough",
            ),
        ];
        let why = reasons.into_iter().find(|(holds, _)| *holds);
        why.map(|(_, why)| why)
    }
}

fn follow<T: PartialEq + Copy>(last: &mut Option<(T, Duration)>, seen: Option<T>, now: Duration) {
    if let Some(seen) = seen
        && last.is_none_or(|(old, _)| old != seen)
    {
        *last = Some((seen, now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loot(gold: u32) -> Option<Loot> {
        Some(Loot {
            gold,
            elixir: 0,
            dark_elixir: None,
        })
    }

    fn end() -> End {
        End {
            no_loot: Some(20),
            no_damage: Some(10),
            damage: Some(90),
            not_before: None,
            star: false,
            loot_left: None,
            seconds: None,
        }
    }

    /// Plays steps of seconds, gold left and damage. When it ended and why.
    fn play(end: &End, steps: &[(u64, u32, u32)]) -> Option<(u64, &'static str)> {
        let mut watch = Watch::default();
        steps.iter().find_map(|&(at, gold, damage)| {
            let look = Look {
                time: Duration::from_secs(at),
                loot: loot(gold),
                damage: Some(damage),
                star: damage >= 50,
            };
            let why = watch.over(end, look);
            why.map(|why| (at, why))
        })
    }

    #[test]
    fn ends_at_the_first_reason() {
        let still = [(0, 9, 0), (5, 5, 10), (14, 5, 10), (15, 5, 10)];
        assert_eq!(play(&end(), &still), Some((15, "no new damage")));
        // Damage without loot.
        let poor = [(0, 9, 0), (8, 9, 5), (16, 9, 9), (20, 9, 12)];
        assert_eq!(play(&end(), &poor), Some((20, "no new loot")));
        assert_eq!(
            play(&end(), &[(0, 9, 0), (3, 1, 95)]),
            Some((3, "enough damage"))
        );
    }

    #[test]
    fn a_star_can_come_first() {
        let end = End {
            not_before: Some(50),
            ..end()
        };
        let steps = [
            (0, 9, 0),
            (30, 9, 20),
            (60, 9, 20),
            (70, 9, 50),
            (80, 9, 50),
        ];
        assert_eq!(play(&end, &steps), Some((70, "no new loot")));
    }

    #[test]
    fn ends_with_a_star_or_little_loot_or_in_time() {
        let never = End {
            no_loot: None,
            no_damage: None,
            damage: None,
            ..end()
        };
        let steps = [(0, 900, 0), (20, 500, 30), (40, 100, 50), (60, 100, 60)];
        assert_eq!(play(&never, &steps), None);
        let one = End {
            star: true,
            ..never.clone()
        };
        assert_eq!(play(&one, &steps), Some((40, "there's a star")));
        let one = End {
            loot_left: Some(500),
            ..never.clone()
        };
        assert_eq!(play(&one, &steps), Some((20, "hardly any loot left")));
        let one = End {
            seconds: Some(45),
            ..never.clone()
        };
        assert_eq!(play(&one, &steps), Some((60, "it took long enough")));
        // But not before the damage that's wanted.
        let one = End {
            seconds: Some(10),
            not_before: Some(50),
            ..never
        };
        assert_eq!(play(&one, &steps), Some((40, "it took long enough")));
    }

    #[test]
    fn what_cant_be_read_ends_nothing() {
        let mut watch = Watch::default();
        let always = End {
            loot_left: Some(0),
            ..end()
        };
        for at in 0..100 {
            let look = Look {
                time: Duration::from_secs(at),
                ..Look::default()
            };
            assert_eq!(watch.over(&always, look), None);
        }
    }
}
