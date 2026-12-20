//! The Telegram client itself: sign-in, then the stream of new messages.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use grammers_client::Client;
use grammers_client::client::{LoginToken, PasswordToken};
use grammers_client::peer::Peer;
use grammers_client::update::Update;
use grammers_client::SignInError;
use grammers_mtsender::{SenderPool, UpdatesConfiguration};
use grammers_session::storages::SqliteSession;
use serde::Serialize;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::notice::{Kind, Notice, Raw, Settings, shape};

/// What the service needs to start. `api_id` and `api_hash` are the player's own (from my.telegram.org): the
/// app has none of its own to give out.
pub struct Config {
    pub api_id: i32,
    pub api_hash: String,
    /// The session file: where Telegram's login is kept between runs. It's the key to the account; it stays on
    /// this PC and nothing else reads it.
    pub session_path: PathBuf,
    pub settings: Settings,
}

/// What the app asks.
#[derive(Debug)]
pub enum Command {
    /// Telegram sends a code to this phone number (international form, +7...).
    RequestCode(String),
    SubmitCode(String),
    /// The cloud password (Telegram's two-step verification).
    SubmitPassword(String),
    SignOut,
    Settings(Settings),
    Stop,
}

/// Where the sign-in is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum State {
    /// Opening the session, reaching Telegram.
    Connecting,
    SignedOut,
    CodeSent,
    PasswordNeeded { hint: Option<String> },
    SignedIn { name: String },
}

/// What the service tells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    State(State),
    Notice(Notice),
    /// Something failed; the words are for the log, `problem` for the player's screen.
    Failed { problem: Problem, detail: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Problem {
    WrongCode,
    WrongPassword,
    /// The phone number Telegram doesn't take, or asks to wait on.
    Phone,
    /// A new account: Telegram wants its own apps for that.
    SignUp,
    Network,
}

/// The running client.
pub struct Service {
    commands: UnboundedSender<Command>,
    events: Receiver<Event>,
    thread: Option<JoinHandle<()>>,
}

impl Service {
    pub fn spawn(config: Config) -> std::io::Result<Self> {
        let (commands, command_rx) = unbounded_channel();
        let (event_tx, events) = channel();
        let thread = std::thread::Builder::new().name("telegram".into()).spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = event_tx.send(Event::Failed { problem: Problem::Network, detail: error.to_string() });
                    return;
                }
            };
            if let Err(detail) = runtime.block_on(run(config, command_rx, &event_tx)) {
                let _ = event_tx.send(Event::Failed { problem: Problem::Network, detail });
            }
        })?;
        Ok(Self { commands, events, thread: Some(thread) })
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    /// What the service told since the last call, oldest first.
    pub fn take_events(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }

    pub fn stop(mut self) {
        let _ = self.commands.send(Command::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Stop);
    }
}

fn tell(events: &Sender<Event>, event: Event) {
    let _ = events.send(event);
}

async fn run(config: Config, mut commands: UnboundedReceiver<Command>, events: &Sender<Event>) -> Result<(), String> {
    tell(events, Event::State(State::Connecting));
    let session = Arc::new(SqliteSession::open(&config.session_path).await.map_err(|e| format!("session: {e}"))?);
    let SenderPool { runner, updates, handle } = SenderPool::new(Arc::clone(&session), config.api_id);
    let client = Client::new(handle.clone());
    let pool = tokio::spawn(runner.run());
    let result = signed_in_loop(&config, &client, updates, &mut commands, events).await;
    handle.quit();
    let _ = pool.await;
    result
}

async fn signed_in_loop(
    config: &Config,
    client: &Client,
    updates: tokio::sync::mpsc::Receiver<grammers_session::updates::UpdatesLike>,
    commands: &mut UnboundedReceiver<Command>,
    events: &Sender<Event>,
) -> Result<(), String> {
    let mut settings = config.settings.clone();
    let mut name = if client.is_authorized().await.map_err(|e| e.to_string())? {
        Some(own_name(client).await)
    } else {
        None
    };
    // Sign-in, until there's an account (or the app stops the service).
    let mut login: Option<LoginToken> = None;
    let mut password: Option<PasswordToken> = None;
    while name.is_none() {
        tell(events, Event::State(State::SignedOut));
        'asking: loop {
            let Some(command) = commands.recv().await else { return Ok(()) };
            match command {
                Command::Stop => return Ok(()),
                Command::Settings(new) => settings = new,
                Command::SignOut => {}
                Command::RequestCode(phone) => match client.request_login_code(phone.trim(), &config.api_hash).await {
                    Ok(token) => {
                        login = Some(token);
                        tell(events, Event::State(State::CodeSent));
                    }
                    Err(error) => tell(events, Event::Failed { problem: Problem::Phone, detail: error.to_string() }),
                },
                Command::SubmitCode(code) => {
                    let Some(token) = login.as_ref() else { continue };
                    match client.sign_in(token, code.trim()).await {
                        Ok(user) => {
                            name = Some(user.full_name());
                            break 'asking;
                        }
                        Err(SignInError::PasswordRequired(token)) => {
                            tell(events, Event::State(State::PasswordNeeded { hint: token.hint().map(str::to_owned) }));
                            password = Some(token);
                        }
                        Err(SignInError::InvalidCode) => {
                            tell(events, Event::Failed { problem: Problem::WrongCode, detail: "invalid code".into() })
                        }
                        Err(SignInError::SignUpRequired) => {
                            tell(events, Event::Failed { problem: Problem::SignUp, detail: "sign-up required".into() })
                        }
                        Err(error) => tell(events, Event::Failed { problem: Problem::Network, detail: error.to_string() }),
                    }
                }
                Command::SubmitPassword(text) => {
                    let Some(token) = password.take() else { continue };
                    match client.check_password(token, text).await {
                        Ok(user) => {
                            name = Some(user.full_name());
                            break 'asking;
                        }
                        Err(SignInError::InvalidPassword(token)) => {
                            tell(events, Event::State(State::PasswordNeeded { hint: token.hint().map(str::to_owned) }));
                            password = Some(token);
                            tell(events, Event::Failed { problem: Problem::WrongPassword, detail: "invalid password".into() });
                        }
                        Err(error) => tell(events, Event::Failed { problem: Problem::Network, detail: error.to_string() }),
                    }
                }
            }
        }
    }
    tell(events, Event::State(State::SignedIn { name: name.unwrap_or_default() }));

    // Signed in: new messages as they come (none from before this run: the player hasn't got a backlog to read).
    let mut stream = client
        .stream_updates(updates, UpdatesConfiguration { catch_up: false })
        .await
        .map_err(|e| e.to_string())?;
    loop {
        tokio::select! {
            command = commands.recv() => match command {
                None | Some(Command::Stop) => break,
                Some(Command::Settings(new)) => settings = new,
                Some(Command::SignOut) => {
                    let _ = client.sign_out().await;
                    tell(events, Event::State(State::SignedOut));
                    break;
                }
                Some(_) => {}
            },
            update = stream.next() => match update {
                Ok(Update::NewMessage(message)) if !message.outgoing() => {
                    if let Some(notice) = shape(raw(&message), &settings) {
                        tell(events, Event::Notice(notice));
                    }
                }
                Ok(_) => {}
                Err(error) => return Err(error.to_string()),
            },
        }
    }
    let _ = stream.sync_update_state().await;
    Ok(())
}

async fn own_name(client: &Client) -> String {
    client.get_me().await.map(|user| user.full_name()).unwrap_or_default()
}

fn raw(message: &grammers_client::message::Message) -> Raw {
    let (kind, chat) = match message.peer() {
        Some(Peer::User(user)) => (if user.is_bot() { Kind::Bot } else { Kind::Private }, user.full_name()),
        Some(Peer::Group(group)) => (Kind::Group, group.title().unwrap_or_default().to_owned()),
        Some(Peer::Channel(channel)) => (Kind::Channel, channel.title().to_owned()),
        Some(Peer::Community(community)) => (Kind::Channel, community.title().to_owned()),
        None => (Kind::Private, String::new()),
    };
    Raw {
        id: message.id(),
        kind,
        chat,
        sender: message.sender().and_then(|peer| peer.name().map(str::to_owned)),
        text: message.text().to_owned(),
        media: message.media().is_some(),
        at: message.date().as_second(),
    }
}
