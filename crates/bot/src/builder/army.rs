//! Puts the army together that the user wants in the Builder Base.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_vision::Word;
use coc_vision::screens::builder_army::{self, Card, EDIT, PLACES};
use tracing::{info, warn};

use crate::config::BuilderArmy;
use crate::known::Known;
use crate::record;
use crate::screen::Screen;
use crate::screen::building::missing;
use crate::screen::view::View;

/// How long a window may take to open.
const OPENS: Duration = Duration::from_secs(5);

impl Screen {
    /// Sets the army, unless it was set already. It stays in the game, so once is enough.
    pub(super) async fn set_builder_army(&mut self, army: &BuilderArmy) -> Result<(), Error> {
        if self.notes.builder_army.as_ref() == Some(army) {
            return Ok(());
        }
        self.builder_home().await?;
        let start = Instant::now();
        loop {
            let look = self.look().await?;
            match look.view {
                View::BuilderMenu => break,
                View::BuilderHome => self.go(&look, Word::Battle).await?,
                _ => self.pause(0.2, 0.4).await,
            }
            if start.elapsed() > OPENS * 2 {
                return Err(missing("the button to attack"));
            }
        }
        self.tap_place(EDIT, 0.06, 0.03).await?;
        let trash = |frame: &_, known: &Known| builder_army::trash(frame, &known.lettering);
        let Some((x, y)) = self.until_still(OPENS, trash).await? else {
            record::keep("army", &self.device.frame().await?);
            return Err(missing("the window to choose an army"));
        };
        self.tap(x, y, 0.06, 0.03).await?;
        self.pause(0.8, 1.3).await;
        let cards = |frame: &_, known: &Known| {
            let cards = builder_army::cards(frame, &known.units);
            (!cards.is_empty()).then_some(cards)
        };
        let mut found = self.until_still(OPENS, cards).await?;
        // They get their colors one after the other.
        let all_there = |found: &Vec<Card>| {
            let mut wanted = army.troops.iter().chain([&army.hero]);
            wanted.all(|name| found.iter().any(|card| card.name == *name))
        };
        if !found.as_ref().is_some_and(all_there) {
            self.pause(0.8, 1.2).await;
            found = self.until_still(OPENS, cards).await?;
        }
        let Some(cards) = found else {
            record::keep("army", &self.device.frame().await?);
            return Err(missing("the troops for the army"));
        };
        let (heroes, troops): (Vec<Card>, Vec<Card>) = cards.into_iter().partition(|c| c.hero);
        if let Some(hero) = choose(&heroes, std::slice::from_ref(&army.hero)).first() {
            self.tap(hero.at.0, hero.at.1, 0.05, 0.05).await?;
            self.pause(0.3, 0.6).await;
        }
        let chosen = choose(&troops, &army.troops);
        for place in 0..PLACES {
            // The last one takes all places that are left.
            let Some(card) = chosen.get(place).or(chosen.last()) else {
                break;
            };
            self.tap(card.at.0, card.at.1, 0.05, 0.05).await?;
            self.pause(0.3, 0.6).await;
            // Not everyone has all places yet.
            let frame = self.device.frame().await?;
            let left = builder_army::cards(&frame, &self.known.units);
            if !left.iter().any(|card| !card.hero) {
                break;
            }
        }
        info!("Set the army of the Builder Base");
        self.notes.builder_army = Some(army.clone());
        self.builder_home().await
    }
}

/// The wanted ones, as far as they're there. Anyone if none is, because an army can't be empty.
fn choose<'a>(there: &'a [Card], wanted: &[String]) -> Vec<&'a Card> {
    let find = |name: &String| {
        let card = there.iter().find(|card| card.name == *name);
        if card.is_none() {
            warn!(
                "{} isn't available",
                name.trim_start_matches(coc_game::BUILDER)
            );
        }
        card
    };
    let found: Vec<&Card> = wanted.iter().filter_map(find).collect();
    if found.is_empty() {
        there.iter().take(1).collect()
    } else {
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_army_is_never_empty() {
        let card = |name: &str| Card {
            name: name.into(),
            hero: false,
            at: (0.0, 0.0),
        };
        let there = [card("a"), card("b")];
        let names = |wanted: &[&str]| {
            let wanted: Vec<String> = wanted.iter().map(|name| (*name).into()).collect();
            let found = choose(&there, &wanted).into_iter();
            found.map(|card| card.name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(names(&["b", "x", "b", "a"]), ["b", "b", "a"]);
        assert_eq!(names(&["x"]), ["a"]);
    }
}
