//! When the bot plays, and its breaks.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::Range;

/// A part of some days, in minutes after midnight. It can go into the next one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Hours {
    #[schema(maximum = 1439)]
    pub from: u32,
    #[schema(maximum = 1439)]
    pub to: u32,
    /// On which days it begins.
    #[serde(default = "every_day")]
    #[schema(min_items = 1)]
    pub days: Vec<Weekday>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

pub fn every_day() -> Vec<Weekday> {
    use Weekday::*;
    vec![
        Monday, Tuesday, Wednesday, Thursday, Friday, Saturday, Sunday,
    ]
}

/// How many minutes it plays until a break, and how long that is. Anything from the least to
/// the most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Breaks {
    pub play: Range,
    pub rest: Range,
}

impl Breaks {
    /// Whether they can be kept.
    pub fn is_fine(&self) -> bool {
        [self.play, self.rest]
            .iter()
            .all(|range| 0 < range.from && range.from <= range.to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn hours_can_go_past_midnight() {
        let mut config = Config::default();
        assert_eq!(config.starts_in(0), 0);
        let hours = |from, to, days: &[Weekday]| Hours {
            from,
            to,
            days: days.to_vec(),
        };
        let every = every_day();
        config.playing = vec![hours(480, 720, &every), hours(1320, 60, &every)];
        let minutes = [0, 59, 60, 479, 480, 719, 720, 1319, 1320, 1439];
        let starts = minutes.map(|minute| config.starts_in(minute * 60) / 60);
        assert_eq!(starts, [0, 0, 420, 1, 0, 0, 600, 1, 0, 0]);

        // Sunday evening goes on into Monday, and Monday's is a whole day.
        config.playing = vec![hours(1320, 60, &[Weekday::Sunday])];
        assert_eq!(config.starts_in(59 * 60), 0);
        assert_eq!(config.starts_in(60 * 60), (6 * 1440 + 1260) * 60);
        config.playing = vec![hours(60, 60, &[Weekday::Monday])];
        assert_eq!(config.starts_in(0), 3600);
        assert_eq!(config.starts_in(1440 * 60), 0);
    }
}
