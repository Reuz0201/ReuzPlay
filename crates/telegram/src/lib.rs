//! WestPlay's Telegram notifications: the player signs in to Telegram with a client of their own (their phone
//! number, the code Telegram sends, their cloud password if they have one) and the cab's screen is told of the
//! messages that come in, as much of them as they allow ([`Privacy`]).
//!
//! [`Service::spawn`] runs the client on a thread of its own. The app sends it [`Command`]s and takes the
//! [`Event`]s it answers with (as it does the pages' messages); nothing here waits on the app.
//!
//! Only incoming messages are read, as they arrive: no history, no contacts, and nothing is ever sent.

mod link;
mod notice;
mod service;

pub use link::{Link, Snapshot};
pub use notice::{Kind, Notice, Privacy, Raw, Settings, shape};
pub use service::{Command, Config, Event, Service, State};
