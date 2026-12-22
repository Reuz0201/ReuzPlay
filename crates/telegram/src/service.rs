//! The Telegram client itself: sign-in, then the stream of new messages.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use grammers_client::Client;
use grammers_client::client::{LoginToken, PasswordToken};
use grammers_client::update::Update;
use grammers_client::SignInError;
use grammers_mtproto::transport::Abridged;
use grammers_mtsender::{ConnectionParams, InvocationError, SenderPool, UpdatesConfiguration};
use grammers_session::Session;
use grammers_session::storages::SqliteSession;
use serde::Serialize;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::watch;

use crate::chats::Told;
use crate::incoming::Incoming;
use crate::notice::{Notice, Settings};
use crate::route::{Relay, Route};

/// How long to wait before trying Telegram again, the first time and at most (each time twice as long).
const RETRY_FIRST: Duration = Duration::from_secs(3);
const RETRY_MOST: Duration = Duration::from_secs(60);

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
    /// The cab's app: its latest chats (`have`: those whose photo it has).
    Chats { have: Vec<String> },
    /// The latest messages of one (`have`: those whose picture it has).
    Messages { chat: String, have: Vec<i32> },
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
    /// What the cab's app asked for.
    App(Told),
    /// Telegram was reached this way.
    Route(Route),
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
    /// Ends the client wherever it is, a connection on its way included.
    stop: watch::Sender<bool>,
    thread: Option<JoinHandle<()>>,
}

impl Service {
    pub fn spawn(config: Config) -> std::io::Result<Self> {
        let (commands, command_rx) = unbounded_channel();
        let (event_tx, events) = channel();
        let (stop, mut stopped) = watch::channel(false);
        let thread = std::thread::Builder::new().name("telegram".into()).spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = event_tx.send(Event::Failed { problem: Problem::Network, detail: error.to_string() });
                    return;
                }
            };
            runtime.block_on(async {
                tokio::select! {
                    () = keep_running(config, command_rx, &event_tx) => {}
                    _ = stopped.wait_for(|stop| *stop) => {}
                }
            });
        })?;
        Ok(Self { commands, events, stop, thread: Some(thread) })
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    /// What the service told since the last call, oldest first.
    pub fn take_events(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }

    pub fn stop(mut self) {
        let _ = self.stop.send(true);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
    }
}

fn tell(events: &Sender<Event>, event: Event) {
    let _ = events.send(event);
}

/// Runs the client, again after it fails or signs out, until it's stopped.
async fn keep_running(mut config: Config, mut commands: UnboundedReceiver<Command>, events: &Sender<Event>) {
    let mut wait = RETRY_FIRST;
    loop {
        tell(events, Event::State(State::Connecting));
        let started = tokio::time::Instant::now();
        match run(&mut config, &mut commands, events).await {
            Ok(Ended::SignedOut) => {
                wait = RETRY_FIRST;
                continue;
            }
            Ok(Ended::Closed) => return,
            Err(detail) => tell(events, Event::Failed { problem: Problem::Network, detail }),
        }
        // It ran a good while: this is a new failure, not the same one.
        if started.elapsed() > RETRY_MOST * 2 {
            wait = RETRY_FIRST;
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(RETRY_MOST);
    }
}

/// Why the client ended, when nothing failed.
enum Ended {
    SignedOut,
    /// Nobody sends commands any more: the app is gone.
    Closed,
}

async fn run(
    config: &mut Config,
    commands: &mut UnboundedReceiver<Command>,
    events: &Sender<Event>,
) -> Result<Ended, String> {
    let session = Arc::new(SqliteSession::open(&config.session_path).await.map_err(|e| format!("session: {e}"))?);
    let relay = {
        let centres = Arc::clone(&session);
        let home = Arc::clone(&session);
        let events = events.clone();
        Relay::start(
            Arc::new(move |address| {
                (1..=5).find(|id| {
                    centres.dc_option(*id).ok().flatten().is_some_and(|centre| {
                        SocketAddr::from(centre.ipv4) == address || SocketAddr::from(centre.ipv6) == address
                    })
                })
            }),
            Arc::new(move |centre, reached| {
                // Only the account's own data centre: the others are for pictures.
                if home.home_dc_id().is_ok_and(|home| home == centre) {
                    match reached {
                        Ok(route) => tell(&events, Event::Route(route)),
                        Err(detail) => tell(&events, Event::Failed { problem: Problem::Network, detail }),
                    }
                }
            }),
        )
        .await
        .map_err(|e| format!("relay: {e}"))?
    };
    let params = ConnectionParams {
        proxy_url: Some(relay.url),
        transport: Box::new(|| Box::new(Abridged::new())),
        ..ConnectionParams::default()
    };
    let SenderPool { runner, updates, handle } =
        SenderPool::with_configuration(Arc::clone(&session), config.api_id, params);
    let client = Client::new(handle.clone());
    let pool = tokio::spawn(runner.run());
    let result = signed_in_loop(config, &client, updates, commands, events).await;
    handle.quit();
    let _ = pool.await;
    result
}

async fn signed_in_loop(
    config: &mut Config,
    client: &Client,
    updates: tokio::sync::mpsc::Receiver<grammers_session::updates::UpdatesLike>,
    commands: &mut UnboundedReceiver<Command>,
    events: &Sender<Event>,
) -> Result<Ended, String> {
    let Config { settings, api_hash, .. } = config;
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
            let Some(command) = commands.recv().await else { return Ok(Ended::Closed) };
            match command {
                Command::Settings(new) => *settings = new,
                Command::SignOut | Command::Chats { .. } | Command::Messages { .. } => {}
                Command::RequestCode(phone) => match client.request_login_code(phone.trim(), api_hash).await {
                    Ok(token) => {
                        login = Some(token);
                        tell(events, Event::State(State::CodeSent));
                    }
                    Err(error) => {
                        let refused = matches!(error, InvocationError::Rpc(_));
                        let problem = if refused { Problem::Phone } else { Problem::Network };
                        tell(events, Event::Failed { problem, detail: error.to_string() });
                    }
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
    let name = name.unwrap_or_default();
    tell(events, Event::State(State::SignedIn { name: name.clone() }));

    // Signed in: new messages as they come (none from before this run: the player hasn't got a backlog to read).
    let mut stream = client
        .stream_updates(updates, UpdatesConfiguration { catch_up: false })
        .await
        .map_err(|e| e.to_string())?;
    let incoming = Incoming::new(client.clone(), events.clone());
    loop {
        tokio::select! {
            command = commands.recv() => match command {
                None => return Ok(Ended::Closed),
                Some(Command::Settings(new)) => *settings = new,
                Some(Command::SignOut) => {
                    client.sign_out().await.map_err(|e| e.to_string())?;
                    return Ok(Ended::SignedOut);
                }
                Some(Command::Chats { have }) => {
                    tokio::spawn(incoming.clone().chats(settings.clone(), have));
                }
                Some(Command::Messages { chat, have }) => {
                    tokio::spawn(incoming.clone().messages(chat, settings.clone(), have));
                }
                Some(_) => {}
            },
            update = stream.next() => match update {
                Ok(Update::NewMessage(message)) if !message.outgoing() => {
                    // Apart: a name or a picture on its way holds up nothing.
                    tokio::spawn(incoming.clone().take((*message).clone(), settings.clone()));
                }
                Ok(_) => {}
                Err(error) => {
                    // The same stream goes on once Telegram is back: it asks for what came meanwhile.
                    tell(events, Event::State(State::Connecting));
                    tell(events, Event::Failed { problem: Problem::Network, detail: error.to_string() });
                    back(client).await?;
                    tell(events, Event::State(State::SignedIn { name: name.clone() }));
                }
            },
        }
    }
}

/// Waits until Telegram answers again. An error: the account isn't signed in any more, or it took too long and
/// everything is started anew.
async fn back(client: &Client) -> Result<(), String> {
    let mut wait = RETRY_FIRST;
    for _ in 0..12 {
        tokio::time::sleep(wait).await;
        match client.is_authorized().await {
            Ok(true) => return Ok(()),
            Ok(false) => return Err("signed out elsewhere".into()),
            Err(InvocationError::Rpc(error)) => return Err(error.to_string()),
            Err(_) => wait = (wait * 2).min(RETRY_MOST),
        }
    }
    Err("no connection for a while".into())
}

async fn own_name(client: &Client) -> String {
    client.get_me().await.map(|user| user.full_name()).unwrap_or_default()
}
