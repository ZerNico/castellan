//! Which screen the game shows, told from the words on it.

use coc_game::Frame;
use coc_vision::screens::{builder, speech};
use coc_vision::{Seen, Word};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Home,
    /// Either village of the Builder Base.
    BuilderHome,
    /// Its window to start a battle, with Find Now.
    BuilderMenu,
    /// The elixir cart's window, with Collect.
    Cart,
    /// Something with only an Okay in the middle.
    Notice,
    /// Multiplayer, with Find a Match.
    BattleMenu,
    /// The army, with Attack.
    Army,
    /// A base that can be attacked or skipped.
    Scout,
    Battle,
    /// A battle's result, with Return Home.
    Result,
    /// The star bonus, which only closes once it's claimed.
    StarBonus,
    /// The daily rewards, which only close once today's is claimed.
    DailyReward,
    /// A chest that wants to be tapped open.
    Chest,
    /// What came out of a chest, with Continue.
    Reward,
    /// Asks whether to skip a chest's opening. It still gives what's in it.
    SkipChest,
    /// Someone from the game explains something.
    Introduction,
    /// Asks whether to quit the game.
    Quit,
    /// Someone attacks the own village. It only takes waiting.
    Attacked,
    /// Shows something new, until it's tapped away.
    Unlocked,
    /// Something with an X over the village.
    Popup,
    Unknown,
}

impl View {
    /// Like `of`, with what words alone don't tell.
    pub fn seen(frame: &Frame, words: &[Seen]) -> Self {
        // With a choice, Okay is on the right.
        let middle = frame.width as i64 / 2;
        let okay = |s: &Seen| {
            s.word == Word::Okay && s.lit && (s.at.0 - middle).abs() < frame.height as i64 / 20
        };
        match Self::of(words) {
            Self::Home if builder::shown(frame) => Self::BuilderHome,
            Self::Unknown if words.iter().any(okay) => Self::Notice,
            Self::Unknown if speech::answer(frame).is_some() => Self::Introduction,
            view => view,
        }
    }

    pub fn of(words: &[Seen]) -> Self {
        // Dim words are behind a window. But the chest's blinks, and this one is red.
        let always = [Word::Tap, Word::LiveReplay];
        let lit = |word| {
            words
                .iter()
                .any(|s| s.word == word && (s.lit || always.contains(&word)))
        };
        // Only the question whether to skip a chest is answered with yes. The chest is behind it.
        let chest = words
            .iter()
            .any(|s| [Word::Skip, Word::Tap].contains(&s.word));
        if lit(Word::Yes) && chest {
            return Self::SkipChest;
        }
        // The most telling words first: some screens show others' words, too.
        let telling = [
            (Word::ConfirmExit, Self::Quit),
            (Word::LiveReplay, Self::Attacked),
            (Word::Unlocked, Self::Unlocked),
            (Word::DailyReward, Self::DailyReward),
            (Word::Claim, Self::StarBonus),
            (Word::Continue, Self::Reward),
            (Word::Tap, Self::Chest),
            (Word::Skip, Self::Chest),
            (Word::Attack, Self::Army),
            (Word::FindMatch, Self::BattleMenu),
            (Word::Return, Self::Result),
            (Word::FindNow, Self::BuilderMenu),
            (Word::Collect, Self::Cart),
            (Word::Next, Self::Scout),
            (Word::Surrender, Self::Battle),
            (Word::EndBattle, Self::Battle),
            (Word::Close, Self::Popup),
        ];
        if let Some((_, view)) = telling.into_iter().find(|(word, _)| lit(*word)) {
            // Others say Claim, too, but can be closed. Those the bot knows are claimed where
            // it opens them.
            return match view {
                Self::StarBonus if lit(Word::Close) => Self::Popup,
                view => view,
            };
        }
        if lit(Word::Battle) && lit(Word::Build) {
            Self::Home
        } else {
            Self::Unknown
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(words: &[(Word, bool)]) -> View {
        let seen = |&(word, lit)| Seen {
            word,
            at: (0, 0),
            fit: 0.9,
            lit,
        };
        View::of(&words.iter().map(seen).collect::<Vec<_>>())
    }

    #[test]
    fn a_window_over_the_village_isnt_home() {
        let (battle, build) = ((Word::Battle, true), (Word::Build, true));
        assert_eq!(seen(&[battle, build]), View::Home);
        let behind = [(Word::Battle, false), (Word::Build, false)];
        assert_eq!(seen(&behind), View::Unknown);
        assert_eq!(
            seen(&[behind[0], behind[1], (Word::Close, true)]),
            View::Popup
        );
        assert_eq!(seen(&[battle]), View::Unknown);
    }

    #[test]
    fn only_the_star_bonus_has_to_be_claimed() {
        let claim = (Word::Claim, true);
        assert_eq!(seen(&[claim]), View::StarBonus);
        assert_eq!(seen(&[claim, (Word::Close, true)]), View::Popup);
        assert_eq!(seen(&[claim, (Word::Close, false)]), View::StarBonus);
    }

    #[test]
    fn a_chest_blinks() {
        assert_eq!(seen(&[(Word::Tap, false)]), View::Chest);
    }

    #[test]
    fn army_and_skip_have_other_words_too() {
        assert_eq!(
            seen(&[(Word::Close, true), (Word::Attack, true)]),
            View::Army
        );
        assert_eq!(
            seen(&[(Word::Skip, false), (Word::Yes, true)]),
            View::SkipChest
        );
        assert_eq!(
            seen(&[(Word::EndBattle, true), (Word::Next, true)]),
            View::Scout
        );
        assert_eq!(seen(&[]), View::Unknown);
    }
}
