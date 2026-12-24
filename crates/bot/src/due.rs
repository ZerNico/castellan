//! When chores that aren't worth doing every round are due again.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use coc_vision::rewards::Rewards;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Chore {
    /// Collecting, gifts and obstacles, which hardly change from one attack to the next.
    Village,
    SuperTroops,
    Treasury,
    Request,
    Helpers,
    Equipment,
    Rewards(Rewards),
}

/// Everything is due that isn't in here.
#[derive(Default)]
pub struct Due(HashMap<Chore, Instant>);

impl Due {
    pub fn is(&self, chore: Chore) -> bool {
        self.0.get(&chore).is_none_or(|at| *at <= Instant::now())
    }

    pub fn again(&mut self, chore: Chore, after: Duration) {
        self.0.insert(chore, Instant::now() + after);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_due_until_its_done() {
        let mut due = Due::default();
        assert!(due.is(Chore::Helpers));
        due.again(Chore::Helpers, Duration::from_secs(60));
        assert!(!due.is(Chore::Helpers) && due.is(Chore::Village));
        due.again(Chore::Helpers, Duration::ZERO);
        assert!(due.is(Chore::Helpers));
    }
}
