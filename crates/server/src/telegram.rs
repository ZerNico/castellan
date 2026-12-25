//! Asks the user's Telegram bot what they wrote to it. Whoever else finds the bot gets no answer.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tracing::warn;

use crate::alerts::{Target, send, send_with};
use crate::remote::{Context, Wish};

/// How long Telegram waits for news before it answers, in seconds.
const POLL: u64 = 25;
/// How long until it's tried again after an error.
const AGAIN: Duration = Duration::from_secs(10);

/// What the allowed chats wrote, and the number of the last update, to ask for later ones.
fn read(answer: &Value, chats: &[String]) -> (Option<i64>, Vec<(String, Wish)>) {
    let updates = answer["result"].as_array().map_or(&[][..], Vec::as_slice);
    let last = updates
        .iter()
        .filter_map(|one| one["update_id"].as_i64())
        .max();
    let wish = |update: &Value| {
        let message = &update["message"];
        let from = message["chat"]["id"].as_i64()?.to_string();
        let private = message["chat"]["type"] == "private";
        let wish = Wish::read(message["text"].as_str()?)?;
        (private && chats.contains(&from)).then_some((from, wish))
    };
    (last, updates.iter().filter_map(wish).collect())
}

/// Answers these chats for as long as it isn't dropped.
pub async fn listen(token: String, chats: Vec<String>, context: Arc<Context>) {
    // What was read already.
    let mut last: Option<i64> = None;
    loop {
        // What was written before it listened doesn't count any more.
        let (offset, wait) = last.map_or((-1, 0), |last| (last + 1, POLL));
        let Some(answer) = ask(&token, offset, wait).await else {
            tokio::time::sleep(AGAIN).await;
            continue;
        };
        let (newest, wishes) = read(&answer, &chats);
        let first = last.is_none();
        last = Some(newest.or(last).unwrap_or(0));
        if first {
            continue;
        }
        for (chat, wish) in wishes {
            let token = token.clone();
            let target = Target::Telegram { token, chat };
            let sent = match context.fulfill(wish).await {
                (text, Some(picture)) => send_with(target, text, picture).await,
                (text, None) => send(target, text).await,
            };
            if let Err(e) = sent {
                warn!("An answer wasn't sent: {e}");
            }
        }
    }
}

/// `None` if Telegram can't be reached or doesn't like it.
async fn ask(token: &str, offset: i64, wait: u64) -> Option<Value> {
    let url = format!("https://api.telegram.org/bot{token}/getUpdates");
    let body = json!({ "offset": offset, "timeout": wait, "allowed_updates": ["message"] });
    let get = move || {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(wait + 15)))
            .max_redirects(0)
            .build();
        let agent = ureq::Agent::new_with_config(config);
        let answer = agent.post(&url).header("content-type", "application/json");
        let mut answer = answer.send(body.to_string()).ok()?;
        serde_json::from_str(&answer.body_mut().read_to_string().ok()?).ok()
    };
    tokio::task::spawn_blocking(get).await.ok()?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_users_chat_counts() {
        let from = |id: i64, chat: i64, text: &str| {
            let chat = json!({ "id": chat, "type": "private" });
            json!({ "update_id": id, "message": { "chat": chat, "text": text } })
        };
        let answer = json!({ "ok": true, "result": [
            from(5, 7, "/status"),
            from(6, 8, "/stop"),
            from(7, 7, "/Stop@my_bot 2"),
            from(8, 7, "hello"),
            { "update_id": 9, "message": { "chat": { "id": 7, "type": "private" } } },
            { "update_id": 4, "message": { "text": "/stop", "chat": { "id": 7, "type": "group" } } },
        ] });
        let chats = ["7".to_string()];
        let (last, wishes) = read(&answer, &chats);
        assert_eq!(last, Some(9));
        let all = [Wish::Status, Wish::Stop(Some(2))];
        assert_eq!(wishes, all.map(|wish| ("7".to_string(), wish)));
        assert_eq!(
            read(&json!({ "ok": true, "result": [] }), &chats),
            (None, vec![])
        );
    }
}
