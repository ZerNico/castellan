//! Decides when a running battle isn't worth more time.

use std::time::Duration;

use coc_vision::Loot;

use crate::config::End;

/// Follows a battle's loot and damage.
#[derive(Default)]
pub struct Watch {
    /// What was read last, and since when it's been the same.
    loot: Option<(Loot, Duration)>,
    damage: Option<(u32, Duration)>,
}

impl Watch {
    /// Why to end it, if it should. `now` counts from the battle's start, and
    /// what can't be read at the moment is `None`.
    pub fn over(
        &mut self,
        end: &End,
        now: Duration,
        loot: Option<Loot>,
        damage: Option<u32>,
    ) -> Option<&'static str> {
        follow(&mut self.loot, loot, now);
        follow(&mut self.damage, damage, now);
        let (done, _) = self.damage?;
        if end.damage.is_some_and(|enough| done >= enough) {
            return Some("enough damage");
        }
        if end.not_before.is_some_and(|least| done < least) {
            return None;
        }
        let since = |last: Option<Duration>, limit: Option<u32>| {
            let limit = limit.map(|seconds| Duration::from_secs(seconds.into()));
            last.zip(limit)
                .is_some_and(|(last, limit)| now - last >= limit)
        };
        if since(self.loot.map(|(_, at)| at), end.no_loot) {
            Some("no new loot")
        } else if since(self.damage.map(|(_, at)| at), end.no_damage) {
            Some("no new damage")
        } else {
            None
        }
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
        }
    }

    /// Plays steps of seconds, gold left and damage. When it ended and why.
    fn play(end: &End, steps: &[(u64, u32, u32)]) -> Option<(u64, &'static str)> {
        let mut watch = Watch::default();
        steps.iter().find_map(|&(at, gold, damage)| {
            let why = watch.over(end, Duration::from_secs(at), loot(gold), Some(damage));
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
    fn what_cant_be_read_ends_nothing() {
        let mut watch = Watch::default();
        for at in 0..100 {
            assert_eq!(
                watch.over(&end(), Duration::from_secs(at), None, None),
                None
            );
        }
    }
}
