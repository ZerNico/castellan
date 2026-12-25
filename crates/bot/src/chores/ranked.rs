//! Ranked battles: signs up every week, and plays all attacks there are, one in each round.

use std::time::{Duration, Instant};

use coc_device::Error;
use coc_vision::screens::ranked::{self, Ranked};
use coc_vision::screens::windows::{CONFIRM_ATTACK, JOIN_TOURNAMENT};
use coc_vision::{Loot, Word};
use tracing::{debug, info};

use super::{EVERY_ROUND, FAILED};
use crate::config::{End, Farming, Rule};
use crate::known::Known;
use crate::player::Player;
use crate::screen::view::View;

const OPENS: Duration = Duration::from_secs(6);
/// How long the search may take. After that the game gives half a minute to look at the base.
const SEARCH: Duration = Duration::from_secs(40);
/// Tournaments last for days, and signing up is possible for hours.
const LATER: Duration = Duration::from_secs(3 * 60 * 60);

/// When nothing happened for so many seconds it's over.
const STUCK: u32 = 30;

/// The user's usual attack, or their script for this. There are only a few of these attacks, so
/// none is given up for want of loot.
fn rule(settings: &Farming) -> Rule {
    let usual = settings.rules.iter().find(|rule| rule.on);
    let usual = usual.cloned().unwrap_or_default();
    let script = settings.ranked_script.clone().or(usual.script);
    Rule {
        script,
        end: End {
            no_loot: None,
            loot_left: None,
            no_damage: usual.end.no_damage.or(Some(STUCK)),
            ..usual.end
        },
        ..usual
    }
}

impl Player {
    /// Tells how long it can wait after that.
    pub(super) async fn play_ranked(&mut self, settings: &Farming) -> Result<Duration, Error> {
        let screen = self.screen();
        screen.home().await?;
        let look = screen.look().await?;
        if look.view != View::Home {
            return Ok(FAILED);
        }
        screen.go(&look, Word::Battle).await?;
        let state = |frame: &_, known: &Known| ranked::state(frame, &known.lettering);
        let wait = match screen.until_still(OPENS, state).await? {
            Some(Ranked::Open((x, y))) => {
                screen.tap(x, y, 0.06, 0.02).await?;
                if screen.use_opened(&JOIN_TOURNAMENT).await? {
                    info!("Signed up for ranked battles");
                    LATER
                } else {
                    FAILED
                }
            }
            Some(Ranked::Ready((x, y))) => {
                screen.tap(x, y, 0.06, 0.02).await?;
                if self.attack_ranked(settings).await? {
                    EVERY_ROUND
                } else {
                    FAILED
                }
            }
            // It may be locked, or all attacks are used up.
            Some(Ranked::Joined) => LATER,
            None => {
                debug!("Ranked battles are locked, or all are played");
                LATER
            }
        };
        self.screen().home().await?;
        Ok(wait)
    }

    /// From the army to the end of the battle. `false` if it didn't come to one.
    async fn attack_ranked(&mut self, settings: &Farming) -> Result<bool, Error> {
        let screen = self.screen();
        let start = Instant::now();
        let mut confirmed = false;
        let loot = loop {
            if start.elapsed() > SEARCH {
                return Ok(false);
            }
            let look = screen.look().await?;
            let (frame, lettering) = (&look.frame, &screen.known.lettering);
            match look.view {
                View::Army if !confirmed => screen.go(&look, Word::Attack).await?,
                View::Battle if confirmed => {
                    let loot = screen.loot(frame);
                    if let Some(loot) = loot {
                        break loot;
                    }
                }
                // That's no ranked one, which can't be skipped.
                View::Scout => return Ok(false),
                _ => {
                    if let Some((x, y)) = CONFIRM_ATTACK.button(frame, lettering) {
                        screen.pause(0.4, 0.9).await;
                        screen.tap(x, y, 0.05, 0.02).await?;
                        confirmed = true;
                    }
                }
            }
            screen.pause(0.3, 0.6).await;
        };
        let Loot { gold, elixir, .. } = loot;
        info!("Ranked battle: {gold} gold, {elixir} elixir");
        let attack = self
            .farm
            .attack_in_view(settings, &rule(settings), loot)
            .await?;
        Ok(attack.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Goal;

    #[test]
    fn its_the_usual_attack_but_not_given_up_for_loot() {
        let usual = Rule {
            goal: Goal::DarkElixir,
            sides: 3,
            script: Some("usual".into()),
            end: End {
                no_loot: Some(20),
                damage: Some(90),
                ..End::default()
            },
            ..Rule::default()
        };
        let off = Rule {
            on: false,
            ..Rule::default()
        };
        let mut settings = Farming {
            rules: vec![off, usual],
            ..Farming::default()
        };
        let ranked = rule(&settings);
        assert_eq!((ranked.goal, ranked.sides), (Goal::DarkElixir, 3));
        assert_eq!(ranked.script.as_deref(), Some("usual"));
        assert_eq!(
            (ranked.end.no_loot, ranked.end.no_damage),
            (None, Some(STUCK))
        );
        assert_eq!(ranked.end.damage, Some(90));
        settings.ranked_script = Some("own".into());
        assert_eq!(rule(&settings).script.as_deref(), Some("own"));
    }
}
