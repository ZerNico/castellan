//! A Discord bot of the user's own. It writes to them directly, and takes slash commands from
//! them, also on a server. Discord sends those over a socket that stays open, so nothing has to
//! reach this computer from outside.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::time::Instant;
use tokio_stream::StreamExt;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};
use tracing::warn;

use crate::alerts::{parts, quiet};
use crate::remote::{Context, Wish};

const API: &str = "https://discord.com/api/v10";
const GATEWAY: &str = "wss://gateway.discord.gg/?v=10&encoding=json";
/// Discord wants to know who asks.
const AGENT: &str = concat!(
    "DiscordBot (https://github.com/byzeni/castellan, ",
    env!("CARGO_PKG_VERSION"),
    ")"
);
/// How long until it connects again. That doubles each time up to the longest, because a bot may
/// only do so 1000 times a day.
const AGAIN: Duration = Duration::from_secs(5);
const LONGEST: Duration = Duration::from_secs(10 * 60);
/// Once it lasted this long, everything was fine.
const FINE: Duration = Duration::from_secs(5 * 60);
/// What Discord may take for the first message.
const GREETS: Duration = Duration::from_secs(20);
/// Reasons to close that don't go away by trying again, like a wrong token.
const FATAL: [u16; 6] = [4004, 4010, 4011, 4012, 4013, 4014];
/// The longest message.
const MOST: usize = 2000;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// What comes over the socket.
mod op {
    pub const EVENT: u64 = 0;
    pub const BEAT: u64 = 1;
    pub const IDENTIFY: u64 = 2;
    pub const RECONNECT: u64 = 7;
    pub const INVALID: u64 = 9;
    pub const HELLO: u64 = 10;
    pub const HEARD: u64 = 11;
}

/// Why the socket is closed.
#[derive(Debug, PartialEq, Eq)]
enum End {
    Lost(String),
    /// Trying again doesn't help.
    Refused(String),
}

/// A body and its type.
type Body = (String, Vec<u8>);

fn body(value: &Value) -> Body {
    ("application/json".into(), value.to_string().into_bytes())
}

/// Asks Discord for something, and gives its answer. Errors never have the token in them.
async fn call(
    token: Option<&str>,
    method: &'static str,
    path: &str,
    body: Option<Body>,
) -> Result<Value, String> {
    let mut request = ureq::http::Request::builder()
        .method(method)
        .uri(format!("{API}{path}"))
        .header("user-agent", AGENT);
    if let Some(token) = token {
        let odd = |c: char| !c.is_ascii_alphanumeric() && !"._-".contains(c);
        if token.is_empty() || token.contains(odd) {
            return Err("That isn't a Discord token".into());
        }
        request = request.header("authorization", format!("Bot {token}"));
    }
    let (kind, data) = body.unwrap_or_default();
    if !kind.is_empty() {
        request = request.header("content-type", kind);
    }
    let request = request.body(data).map_err(|_| "That isn't possible")?;
    let ask = move || {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .max_redirects(0)
            .http_status_as_error(false)
            .build();
        let answer = ureq::Agent::new_with_config(config).run(request);
        let mut answer = answer.map_err(|_| "Discord can't be reached".to_string())?;
        let status = answer.status().as_u16();
        let text = answer.body_mut().read_to_string().unwrap_or_default();
        let value: Value = serde_json::from_str(&text).unwrap_or_default();
        match status {
            200..300 => Ok(value),
            401 => Err("Discord doesn't know this token".into()),
            _ => {
                let why = value["message"].as_str().unwrap_or("no reason");
                Err(format!("Discord answered {status}, {why}"))
            }
        }
    };
    let done = tokio::task::spawn_blocking(ask).await;
    done.map_err(|_| "Discord can't be reached".to_string())?
}

fn message(text: &str) -> Value {
    quiet(&text.chars().take(MOST).collect::<String>())
}

/// A message as a body, with a picture if there's one.
fn written(text: &str, picture: Option<&[u8]>) -> Body {
    let message = message(text);
    match picture {
        None => body(&message),
        Some(picture) => parts(
            &[("payload_json", message.to_string())],
            "files[0]",
            picture,
        ),
    }
}

/// Writes to someone directly.
pub async fn write(
    token: String,
    user: String,
    text: String,
    picture: Option<Vec<u8>>,
) -> Result<(), String> {
    let token = Some(token.as_str());
    if user.parse::<u64>().is_err() {
        return Err("That isn't a user ID, it's a long number".into());
    }
    let to = body(&json!({ "recipient_id": user }));
    let sent = async {
        let chat = call(token, "POST", "/users/@me/channels", Some(to)).await?;
        let chat = chat["id"].as_str().ok_or("Discord didn't open a chat")?;
        let path = format!("/channels/{chat}/messages");
        call(
            token,
            "POST",
            &path,
            Some(written(&text, picture.as_deref())),
        )
        .await
    };
    let Err(why) = sent.await else { return Ok(()) };
    // Bots can only write to people they share a server with.
    if !why.contains("403") {
        return Err(why);
    }
    let app = call(token, "GET", "/applications/@me", None).await?;
    let app = app["id"].as_str().unwrap_or_default();
    Err(format!(
        "The bot can't write to you. Invite it to a server you're on: \
         https://discord.com/oauth2/authorize?client_id={app}&scope=bot+applications.commands"
    ))
}

/// Answers these users for as long as it isn't dropped.
pub async fn listen(token: String, users: Vec<String>, context: Arc<Context>) {
    let mut wait = AGAIN;
    loop {
        let start = Instant::now();
        let end = follow(&token, &users, &context).await;
        if start.elapsed() > FINE {
            wait = AGAIN;
        }
        match end {
            // Discord asks for that every few hours.
            End::Lost(why) => tracing::debug!("Discord's connection ended: {why}"),
            End::Refused(why) => {
                warn!("Discord doesn't let the bot listen: {why}");
                wait = LONGEST;
            }
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(LONGEST);
    }
}

/// Listens until the connection ends.
async fn follow(token: &str, users: &[String], context: &Arc<Context>) -> End {
    let told = async {
        let app = call(Some(token), "GET", "/applications/@me", None).await?;
        let app = app["id"].as_str().ok_or("no application")?.to_string();
        let path = format!("/applications/{app}/commands");
        call(Some(token), "PUT", &path, Some(body(&commands()))).await
    };
    if let Err(why) = told.await {
        return if why.contains("token") {
            End::Refused(why)
        } else {
            End::Lost(why)
        };
    }
    attend(token, |command| {
        // Answering takes a while, and the socket can't wait for that.
        let (allowed, context) = (is_from(&command, users), context.clone());
        tokio::spawn(async move {
            if let Err(e) = answer(&command, allowed, &context).await {
                warn!("An answer wasn't sent: {e}");
            }
        });
    })
    .await
}

/// Keeps the socket open and gives on what users want.
async fn attend(token: &str, on_command: impl Fn(Value)) -> End {
    let mut socket = match connect_async(GATEWAY).await {
        Ok((socket, _)) => socket,
        Err(e) => return End::Lost(e.to_string()),
    };
    let hello = tokio::time::timeout(GREETS, next(&mut socket)).await;
    let hello = match hello {
        Ok(Ok(hello)) if hello["op"] == op::HELLO => hello,
        Ok(Err(end)) => return end,
        _ => return End::Lost("it didn't greet".into()),
    };
    let Some(every) = hello["d"]["heartbeat_interval"].as_u64() else {
        return End::Lost("it didn't greet".into());
    };
    let every = Duration::from_millis(every.max(1000));
    let who = json!({ "op": op::IDENTIFY, "d": {
        "token": token,
        // Commands come without any.
        "intents": 0,
        "properties": { "os": std::env::consts::OS, "browser": "castellan", "device": "castellan" },
    } });
    if let Err(end) = say(&mut socket, &who).await {
        return end;
    }
    // The first one comes earlier, so not all bots do it at the same time.
    let mut beats = tokio::time::interval_at(Instant::now() + every / 3, every);
    let (mut last, mut heard) = (Value::Null, true);
    loop {
        tokio::select! {
            _ = beats.tick() => {
                if !std::mem::take(&mut heard) {
                    return End::Lost("it went quiet".into());
                }
                if let Err(end) = say(&mut socket, &json!({ "op": op::BEAT, "d": last })).await {
                    return end;
                }
            }
            event = next(&mut socket) => {
                let event = match event {
                    Ok(event) => event,
                    Err(end) => return end,
                };
                if !event["s"].is_null() {
                    last = event["s"].clone();
                }
                match event["op"].as_u64() {
                    Some(op::HEARD) => heard = true,
                    Some(op::BEAT) => {
                        let beat = json!({ "op": op::BEAT, "d": last });
                        if let Err(end) = say(&mut socket, &beat).await {
                            return end;
                        }
                    }
                    Some(op::RECONNECT | op::INVALID) => return End::Lost("it asked for it".into()),
                    Some(op::EVENT) if event["t"] == "INTERACTION_CREATE" => {
                        on_command(event["d"].clone());
                    }
                    _ => {}
                }
            }
        }
    }
}

async fn say(socket: &mut Socket, what: &Value) -> Result<(), End> {
    use futures_util::SinkExt;
    let sent = socket.send(Message::text(what.to_string())).await;
    sent.map_err(|e| End::Lost(e.to_string()))
}

/// What comes next. Can be dropped at any time without losing anything.
async fn next(socket: &mut Socket) -> Result<Value, End> {
    loop {
        match socket.next().await {
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str(&text).map_err(|e| End::Lost(e.to_string()));
            }
            Some(Ok(Message::Close(why))) => {
                let (code, why) = why.map_or((0, String::new()), |why| {
                    (u16::from(why.code), why.reason.to_string())
                });
                return Err(ended(code, why));
            }
            Some(Ok(_)) => {}
            Some(Err(e)) => return Err(End::Lost(e.to_string())),
            None => return Err(End::Lost("closed".into())),
        }
    }
}

fn ended(code: u16, why: String) -> End {
    if FATAL.contains(&code) {
        End::Refused(why)
    } else {
        End::Lost(why)
    }
}

/// The commands Discord suggests while typing.
fn commands() -> Value {
    let number = json!([{
        "type": 4,
        "name": "number",
        "description": "From /status, if there are several",
        "min_value": 1,
    }]);
    let command = |name: &str, about: &str, numbered: bool| {
        json!({
            "name": name,
            "description": about,
            "options": if numbered { number.clone() } else { json!([]) },
            // On servers and in the chat with the bot.
            "integration_types": [0],
            "contexts": [0, 1],
        })
    };
    json!([
        command("status", "What all bots do", false),
        command("picture", "What a device shows", true),
        command("start", "Starts a bot, or lets it go on", true),
        command("pause", "Pauses a bot", true),
        command("stop", "Stops a bot", true),
        command("next", "Plays an account next", true),
    ])
}

/// Whether one of these users wrote a command. On servers they're there as a member.
fn is_from(command: &Value, users: &[String]) -> bool {
    let user = &command["member"]["user"]["id"];
    let user = user.as_str().or_else(|| command["user"]["id"].as_str());
    user.is_some_and(|user| users.iter().any(|one| one == user))
}

/// What a command wants. `None` if it's something else.
fn wish(command: &Value) -> Option<Wish> {
    if command["type"] != 2 {
        return None;
    }
    let data = &command["data"];
    let number = data["options"][0]["value"].as_u64();
    let number = number.and_then(|number| usize::try_from(number).ok());
    Some(Wish::of(data["name"].as_str()?, number))
}

async fn answer(command: &Value, allowed: bool, context: &Context) -> Result<(), String> {
    /// Only whoever asked sees it, also on a server.
    const HIDDEN: u64 = 64;
    let of = |key: &str| command[key].as_str().unwrap_or_default().to_string();
    let (id, key, app) = (of("id"), of("token"), of("application_id"));
    let path = format!("/interactions/{id}/{key}/callback");
    let Some(wish) = wish(command) else {
        return Ok(());
    };
    if !allowed {
        let no = json!({ "type": 4, "data": {
            "content": "You can't control this bot", "flags": HIDDEN } });
        return call(None, "POST", &path, Some(body(&no))).await.map(drop);
    }
    // It has to know within three seconds that something comes.
    let soon = json!({ "type": 5, "data": { "flags": HIDDEN } });
    call(None, "POST", &path, Some(body(&soon))).await?;
    let (text, picture) = context.fulfill(wish).await;
    let path = format!("/webhooks/{app}/{key}/messages/@original");
    let answer = written(&text, picture.as_deref());
    call(None, "PATCH", &path, Some(answer)).await.map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_users_themselves_count() {
        let users = ["7".to_string(), "9".to_string()];
        let on_server = json!({ "member": { "user": { "id": "7" } } });
        let directly = json!({ "user": { "id": "9" } });
        assert!(is_from(&on_server, &users) && is_from(&directly, &users));
        assert!(!is_from(&json!({ "user": { "id": "8" } }), &users));
        assert!(!is_from(&json!({}), &users));
    }

    #[test]
    fn reads_commands() {
        let command = |name: &str, options: Value| {
            wish(&json!({ "type": 2, "data": { "name": name, "options": options } }))
        };
        assert_eq!(command("status", Value::Null), Some(Wish::Status));
        let second = json!([{ "name": "number", "value": 2 }]);
        assert_eq!(command("stop", second), Some(Wish::Stop(Some(2))));
        assert_eq!(command("other", Value::Null), Some(Wish::Help));
        assert_eq!(wish(&json!({ "type": 3 })), None);
        // All it offers are known.
        for one in commands().as_array().unwrap() {
            let name = one["name"].as_str().unwrap();
            assert_ne!(command(name, Value::Null), Some(Wish::Help), "{name}");
        }
    }

    #[test]
    fn a_wrong_token_isnt_tried_all_the_time() {
        assert_eq!(ended(4004, "no".into()), End::Refused("no".into()));
        assert_eq!(ended(1001, "bye".into()), End::Lost("bye".into()));
    }

    /// The real one, up to where it takes a real token.
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn discord_is_reached() {
        let end = tokio::time::timeout(GREETS, attend("a.b.c", |_| {})).await;
        assert!(matches!(end, Ok(End::Refused(_))), "{end:?}");
        let app = call(Some("a.b.c"), "GET", "/applications/@me", None).await;
        assert_eq!(app, Err("Discord doesn't know this token".into()));
    }

    #[tokio::test]
    async fn odd_tokens_and_users_go_nowhere() {
        let token = call(Some("a b\n"), "GET", "/x", None).await;
        assert_eq!(token, Err("That isn't a Discord token".into()));
        let user = write("a.b".into(), "me".into(), "hi".into(), None).await;
        assert!(user.unwrap_err().contains("user ID"));
    }

    #[test]
    fn messages_are_short_and_call_nobody() {
        let long = message(&"ä".repeat(3000));
        assert_eq!(long["content"].as_str().unwrap().chars().count(), MOST);
        assert_eq!(long["allowed_mentions"]["parse"], json!([]));
        let (kind, data) = written("Stuck", Some(b"PNG"));
        assert!(kind.starts_with("multipart/form-data"));
        assert!(
            String::from_utf8(data)
                .unwrap()
                .contains("name=\"files[0]\"")
        );
    }
}
