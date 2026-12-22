//! The link between the app and the Telegram service: one shared handle the companion's commands and the
//! host's loop both hold. It keeps the player's api id/hash and settings on disk, starts the service when
//! there are credentials, and turns what the service tells into the cab's messages.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::notice::{Kind, Notice, Settings};
use crate::route::Route;
use crate::service::{Command, Config, Event, Problem, Service, State};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Credentials {
    api_id: i32,
    api_hash: String,
}

/// What the companion shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// The player has given an api id and hash.
    pub configured: bool,
    /// Where the sign-in is; `None` until there are credentials.
    pub state: Option<State>,
    /// The last thing that went wrong (cleared by the next step).
    pub problem: Option<Problem>,
    /// How Telegram was last reached.
    pub route: Option<Route>,
    pub settings: Settings,
}

struct Inner {
    credentials: Option<Credentials>,
    settings: Settings,
    service: Option<Service>,
    state: Option<State>,
    problem: Option<Problem>,
    route: Option<Route>,
    /// The cab's messages made here (the companion's example), for the next pump.
    waiting: Vec<String>,
    /// Lines for the app's log. Never what a message says, nor who wrote.
    log: Vec<String>,
    /// Starting the service failed: not tried again until the player changes something.
    spawn_failed: bool,
}

pub struct Link {
    dir: PathBuf,
    inner: Mutex<Inner>,
}

impl Link {
    /// `dir` holds `credentials.json`, `settings.json` and the session (`session.sqlite`). Nothing starts yet.
    pub fn new(dir: PathBuf) -> Self {
        let credentials = read(&dir.join("credentials.json"));
        let settings = read(&dir.join("settings.json")).unwrap_or_default();
        Self {
            dir,
            inner: Mutex::new(Inner {
                credentials,
                settings,
                service: None,
                state: None,
                problem: None,
                route: None,
                waiting: Vec::new(),
                log: Vec::new(),
                spawn_failed: false,
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn snapshot(&self) -> Snapshot {
        let inner = self.lock();
        Snapshot {
            configured: inner.credentials.is_some(),
            state: inner.state.clone(),
            problem: inner.problem,
            route: inner.route,
            settings: inner.settings.clone(),
        }
    }

    /// The player's own api id and hash (my.telegram.org). Starts the service with them.
    pub fn setup(&self, api_id: i32, api_hash: &str) -> Result<(), String> {
        let api_hash = api_hash.trim().to_string();
        if api_id <= 0 || api_hash.len() < 16 {
            return Err("api_id / api_hash look wrong".into());
        }
        let credentials = Credentials { api_id, api_hash };
        std::fs::create_dir_all(&self.dir).map_err(|error| error.to_string())?;
        let text = serde_json::to_string(&credentials).map_err(|error| error.to_string())?;
        std::fs::write(self.dir.join("credentials.json"), text).map_err(|error| error.to_string())?;
        let mut inner = self.lock();
        if let Some(service) = inner.service.take() {
            service.stop();
        }
        inner.credentials = Some(credentials);
        inner.state = Some(State::Connecting);
        inner.problem = None;
        inner.spawn_failed = false;
        self.start(&mut inner);
        Ok(())
    }

    pub fn request_code(&self, phone: &str) {
        self.send(Command::RequestCode(phone.trim().to_string()));
    }

    pub fn submit_code(&self, code: &str) {
        self.send(Command::SubmitCode(code.trim().to_string()));
    }

    pub fn submit_password(&self, password: &str) {
        self.send(Command::SubmitPassword(password.to_string()));
    }

    pub fn sign_out(&self) {
        self.send(Command::SignOut);
    }

    /// The cab's app opened, or wants its list anew: where Telegram is, and the chats once they're read.
    pub fn ask_chats(&self, have: Vec<String>) {
        self.ask(Command::Chats { have });
    }

    /// A chat opened in the cab's app.
    pub fn ask_messages(&self, chat: String, have: Vec<i32>) {
        self.ask(Command::Messages { chat, have });
    }

    fn ask(&self, command: Command) {
        let mut inner = self.lock();
        let status = status_message(inner.state.as_ref());
        inner.waiting.push(status);
        if let (Some(service), Some(State::SignedIn { .. })) = (&inner.service, &inner.state) {
            service.send(command);
        }
    }

    pub fn set_settings(&self, settings: Settings) {
        if std::fs::create_dir_all(&self.dir).is_ok() {
            if let Ok(text) = serde_json::to_string(&settings) {
                let _ = std::fs::write(self.dir.join("settings.json"), text);
            }
        }
        let mut inner = self.lock();
        inner.settings = settings.clone();
        if let Some(service) = &inner.service {
            service.send(Command::Settings(settings));
        }
    }

    /// An example on the cab's screen, to see how a message shows (the companion's button).
    pub fn example(&self, name: &str, text: &str) {
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let notice = Notice {
            id: at.subsec_nanos() as i32,
            chat_id: String::new(),
            kind: Kind::Private,
            chat: name.to_owned(),
            sender: None,
            text: Some(text.to_owned()),
            attachment: None,
            hidden: false,
            avatar: None,
            more: false,
            at: at.as_secs() as i64,
        };
        self.lock().waiting.extend(cab_message(&notice));
    }

    /// What to write in the app's log since the last call.
    pub fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut self.lock().log)
    }

    fn send(&self, command: Command) {
        let mut inner = self.lock();
        inner.problem = None;
        if let Some(service) = &inner.service {
            service.send(command);
        }
    }

    fn start(&self, inner: &mut Inner) {
        let Some(credentials) = inner.credentials.clone() else { return };
        let config = Config {
            api_id: credentials.api_id,
            api_hash: credentials.api_hash,
            session_path: self.dir.join("session.sqlite"),
            settings: inner.settings.clone(),
        };
        let _ = std::fs::create_dir_all(&self.dir);
        match Service::spawn(config) {
            Ok(service) => {
                inner.service = Some(service);
                inner.state = Some(State::Connecting);
            }
            Err(_) => {
                inner.spawn_failed = true;
                inner.problem = Some(Problem::Network);
            }
        }
    }

    /// Called often by the host's loop: starts the service if there are credentials, takes what it told, and
    /// gives the cab's messages (JSON) for the notices.
    pub fn pump(&self) -> Vec<String> {
        let mut inner = self.lock();
        if inner.service.is_none() && inner.credentials.is_some() && !inner.spawn_failed {
            self.start(&mut inner);
        }
        let events = inner.service.as_ref().map(Service::take_events).unwrap_or_default();
        let mut messages = std::mem::take(&mut inner.waiting);
        messages.extend(apply(&mut inner, events));
        messages
    }

    /// Stops the service (the app is closing).
    pub fn stop(&self) {
        if let Some(service) = self.lock().service.take() {
            service.stop();
        }
    }
}

fn apply(inner: &mut Inner, events: Vec<Event>) -> Vec<String> {
    let mut messages = Vec::new();
    for event in events {
        match event {
            Event::State(state) => {
                // Trying again: what went wrong stays told until it's put right.
                if state != State::Connecting {
                    inner.problem = None;
                }
                let name = match &state {
                    State::Connecting => "connecting",
                    State::SignedOut => "signed out",
                    State::CodeSent => "code sent",
                    State::PasswordNeeded { .. } => "password needed",
                    State::SignedIn { .. } => "signed in",
                };
                inner.log.push(name.to_owned());
                messages.push(status_message(Some(&state)));
                inner.state = Some(state);
            }
            Event::Route(route) => {
                if inner.route != Some(route) {
                    inner.log.push(format!("reached by {route:?}"));
                }
                inner.route = Some(route);
            }
            Event::Failed { problem, detail } => {
                inner.log.push(format!("{problem:?}: {detail}"));
                inner.problem = Some(problem);
            }
            Event::App(told) => messages.extend(serde_json::to_string(&told).ok()),
            Event::Notice(notice) => {
                if let Some(json) = cab_message(&notice) {
                    messages.push(json);
                }
            }
        }
    }
    messages
}

/// `{"type":"telegramStatus","status":"ready"}`: whether the cab's app has an account to read (`off`: none signed in).
fn status_message(state: Option<&State>) -> String {
    let status = match state {
        Some(State::SignedIn { .. }) => "ready",
        Some(State::Connecting) => "connecting",
        _ => "off",
    };
    serde_json::json!({ "type": "telegramStatus", "status": status }).to_string()
}

/// The message the cab's page gets for a notice.
fn cab_message(notice: &Notice) -> Option<String> {
    serde_json::to_string(&serde_json::json!({ "type": "telegram", "notice": notice })).ok()
}

fn read<T: for<'de> Deserialize<'de>>(path: &std::path::Path) -> Option<T> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notice::Kind;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("westplay-telegram-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn nothing_is_configured_at_first() {
        let link = Link::new(dir("fresh"));
        let snapshot = link.snapshot();
        assert!(!snapshot.configured);
        assert_eq!(snapshot.state, None);
        assert!(link.pump().is_empty());
    }

    #[test]
    fn setup_checks_and_keeps_the_credentials() {
        let path = dir("setup");
        let link = Link::new(path.clone());
        assert!(link.setup(0, "short").is_err());
        assert!(!link.snapshot().configured);
        assert!(path.join("credentials.json").exists() == false);
        let again = Link::new(path.clone());
        assert!(!again.snapshot().configured);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("credentials.json"), r#"{"api_id":1,"api_hash":"0123456789abcdef0123456789abcdef"}"#).unwrap();
        assert!(Link::new(path).snapshot().configured);
    }

    #[test]
    fn settings_are_kept_between_runs() {
        let path = dir("settings");
        let link = Link::new(path.clone());
        let settings = Settings { groups: true, ..Settings::default() };
        link.set_settings(settings.clone());
        assert_eq!(Link::new(path).snapshot().settings, settings);
    }

    #[test]
    fn events_become_state_problem_and_cab_messages() {
        let mut inner = Inner {
            credentials: None,
            settings: Settings::default(),
            service: None,
            state: None,
            problem: None,
            route: None,
            waiting: Vec::new(),
            log: Vec::new(),
            spawn_failed: false,
        };
        let notice = Notice {
            id: 1,
            chat_id: "7".into(),
            kind: Kind::Private,
            chat: "Anna".into(),
            sender: None,
            text: Some("hi".into()),
            attachment: None,
            hidden: false,
            avatar: None,
            more: false,
            at: 0,
        };
        let messages = apply(
            &mut inner,
            vec![
                Event::State(State::CodeSent),
                Event::Failed { problem: Problem::WrongCode, detail: String::new() },
                Event::Notice(notice),
            ],
        );
        assert_eq!(inner.state, Some(State::CodeSent));
        assert_eq!(inner.problem, Some(Problem::WrongCode));
        assert_eq!(messages.len(), 2);
        assert!(messages[0].contains("telegramStatus"));
        let value: serde_json::Value = serde_json::from_str(&messages[1]).unwrap();
        assert_eq!(value["type"], "telegram");
        assert_eq!(value["notice"]["chat"], "Anna");
        assert_eq!(value["notice"]["text"], "hi");
        // Trying again doesn't clear the problem; a new state does.
        apply(&mut inner, vec![Event::State(State::Connecting)]);
        assert_eq!(inner.problem, Some(Problem::WrongCode));
        apply(&mut inner, vec![Event::State(State::SignedOut)]);
        assert_eq!(inner.problem, None);
        // The log never has who wrote or what.
        assert!(inner.log.iter().all(|line| !line.contains("Anna") && !line.contains("hi ")));
    }

    #[test]
    fn the_app_is_told_there_is_no_account() {
        let link = Link::new(dir("app"));
        link.ask_chats(Vec::new());
        assert_eq!(link.pump(), [r#"{"status":"off","type":"telegramStatus"}"#]);
    }

    #[test]
    fn the_example_needs_no_sign_in() {
        let link = Link::new(dir("example"));
        link.example("Соня", "привет");
        let messages = link.pump();
        assert_eq!(messages.len(), 1);
        assert!(messages[0].contains("Соня"));
        assert!(link.pump().is_empty());
    }
}
