//! What to do when the game shows a message instead of the village. The game
//! has to be in English, like everywhere.

use std::time::Duration;

use coc_device::Dialog;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recovery {
    /// Start the game again.
    Reload,
    /// Someone opened the village somewhere else, most likely its owner.
    Elsewhere,
    /// Nobody can play for so long.
    Break(Duration),
    /// This village can't be played any more.
    Banned(String),
    /// Only the user can do something about it.
    Stop(String),
}

/// How long a maintenance break is if the game doesn't say.
const MAINTENANCE: u64 = 15;
/// Minutes the villagers rest after too long without a shield.
const PERSONAL: u64 = 6;

pub fn after(dialog: &Dialog) -> Recovery {
    let has = |text: &str| dialog.title.contains(text) || dialog.message.contains(text);
    let minutes = |minutes: u64| Recovery::Break(Duration::from_secs(minutes * 60));
    if has("Another device") {
        Recovery::Elsewhere
    } else if has("Maintenance") || has("maintenance") {
        minutes(estimate(&dialog.message))
    } else if has("Personal Break") || has("Extended Break") {
        minutes(PERSONAL)
    } else if has("Update is available") || has("new version of the game is available") {
        Recovery::Stop("The game needs an update".into())
    } else if has("banned") {
        Recovery::Banned(dialog.to_string())
    } else {
        Recovery::Reload
    }
}

/// The button that gets rid of a message that's only a question, and what it says. Android asks
/// what to do with an app that doesn't respond, mostly because the computer is busy.
pub fn answer(dialog: &Dialog) -> Option<(&'static str, (f64, f64))> {
    let rate = dialog.title.starts_with("Rate ");
    let never = dialog.button("Never").filter(|_| rate);
    let never = never.map(|at| ("Never", at));
    let known = ["Wait", "Close"].into_iter();
    never.or_else(|| {
        known
            .filter_map(|says| Some((says, dialog.button(says)?)))
            .next()
    })
}

/// Minutes from the game's own words, like "in about 25 minutes".
fn estimate(message: &str) -> u64 {
    let known = [
        ("hour and a half", 90),
        ("about an hour", 60),
        ("couple hours", 120),
        ("few hours", 180),
        ("few minutes", 5),
    ];
    if let Some((_, minutes)) = known.iter().find(|(text, _)| message.contains(text)) {
        return *minutes;
    }
    let mut words = message.split_whitespace();
    words
        .find_map(|word| word.parse().ok())
        .filter(|minutes| (1..=600).contains(minutes))
        .unwrap_or(MAINTENANCE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(title: &str, message: &str) -> Recovery {
        after(&Dialog {
            title: title.into(),
            message: message.into(),
            buttons: Vec::new(),
        })
    }

    #[test]
    fn knows_the_games_messages() {
        let minutes = |m: u64| Recovery::Break(Duration::from_secs(m * 60));
        let away = "You have been disconnected due to inactivity.";
        assert_eq!(told("Anyone there?", away), Recovery::Reload);
        let lost = "You have lost connection with the server.";
        assert_eq!(told("Connection lost", lost), Recovery::Reload);
        let other = "Another device is connecting to this Village.";
        assert_eq!(told("Connection lost", other), Recovery::Elsewhere);
        let shield = "Villagers need a short break due to being too long without Shield";
        assert_eq!(told("Personal Break", shield), minutes(6));
        let update = "Good news! A new version of the game is available.";
        let stop = told("Update is available!", update);
        assert_eq!(stop, Recovery::Stop("The game needs an update".into()));
        // One of its texts mentions updates, but it only has to load again.
        let sync = "Client and server are out of sync! Please check if your application store has a new version available to improve reliability";
        assert_eq!(told("Error!", sync), Recovery::Reload);
    }

    #[test]
    fn answers_only_questions() {
        let never = vec![("NEVER".to_string(), (5.0, 6.0))];
        let dialog = |title: &str| Dialog {
            title: title.into(),
            message: String::new(),
            buttons: never.clone(),
        };
        assert_eq!(
            answer(&dialog("Rate Clash of Clans")),
            Some(("Never", (5.0, 6.0)))
        );
        assert_eq!(answer(&dialog("Connection lost")), None);
    }

    #[test]
    fn waits_as_long_as_the_maintenance_takes() {
        for (rest, minutes) in [
            ("later.", 15),
            ("in a few hours.", 180),
            ("in a couple hours.", 120),
            ("in about an hour and a half.", 90),
            ("in about an hour.", 60),
            ("in about 25 minutes.", 25),
            ("in a few minutes.", 5),
        ] {
            let message =
                format!("Sorry, the servers are under maintenance. Please try again {rest}");
            let wait = Recovery::Break(Duration::from_secs(minutes * 60));
            assert_eq!(told("Maintenance Break", &message), wait, "{rest}");
        }
    }
}
