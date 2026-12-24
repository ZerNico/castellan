//! A script that plays. It runs on a thread of its own and asks for everything it wants
//! to know or do, see `coc_script`.

use std::sync::mpsc;
use std::time::Duration;

use coc_script::{Answer, Battlefield, Request, Village};
use tokio::sync::{mpsc as channel, oneshot};

/// Longer than a script may think. Then it hangs somewhere it can't be stopped.
const SILENT: Duration = Duration::from_secs(10);

/// The script's end of the connection.
struct Asking {
    requests: channel::UnboundedSender<Request>,
    answers: mpsc::Receiver<Answer>,
}

impl Battlefield for Asking {
    fn answer(&mut self, request: Request) -> Answer {
        let sent = self.requests.send(request).is_ok();
        let answer = sent.then(|| self.answers.recv().ok()).flatten();
        // Nobody answers any more if the bot was stopped.
        answer.unwrap_or(Answer::Over)
    }
}

pub struct Playing {
    asked: channel::UnboundedReceiver<Request>,
    answers: mpsc::Sender<Answer>,
    result: oneshot::Receiver<Result<(), String>>,
}

impl Playing {
    pub fn start(script: &str, village: Village) -> Self {
        let (requests, asked) = channel::unbounded_channel();
        let (answers, given) = mpsc::channel();
        let (done, result) = oneshot::channel();
        let script = script.to_string();
        std::thread::spawn(move || {
            let answers = given;
            let result = coc_script::run(&script, village, Asking { requests, answers });
            let _ = done.send(result);
        });
        Self {
            asked,
            answers,
            result,
        }
    }

    /// What it asks for next, which needs an answer. `None` once it's done. The error is
    /// what's wrong with it.
    pub async fn next(&mut self) -> Result<Option<Request>, String> {
        match tokio::time::timeout(SILENT, self.asked.recv()).await {
            // Its thread goes on, but nobody listens to it any more.
            Err(_) => Err("The script doesn't answer any more".into()),
            Ok(Some(request)) => Ok(Some(request)),
            Ok(None) => match (&mut self.result).await {
                Ok(Err(problem)) => Err(format!("The script stopped. {problem}")),
                _ => Ok(None),
            },
        }
    }

    pub fn answer(&self, answer: Answer) {
        let _ = self.answers.send(answer);
    }
}
