//! WestPlay's Telegram notifications: the player signs in to Telegram with a client of their own (their phone
//! number, the code Telegram sends, their cloud password if they have one) and the cab's screen is told of the
//! messages that come in, as much of them as they allow ([`Privacy`]).
//!
//! [`Service::spawn`] runs the client on a thread of its own. The app sends it [`Command`]s and takes the
//! [`Event`]s it answers with (as it does the pages' messages); nothing here waits on the app.
//!
//! Only incoming messages are read, as they arrive, with the picture, sticker or GIF in them and the chat's photo;
//! nothing is ever sent. The cab's Telegram app also reads the latest chats and their messages when it's open (`chats.rs`). Where a message comes without its chat's name, the name is looked up (in the list of chats
//! if need be: only the names are used).

mod chats;
mod incoming;
mod link;
mod notice;
mod route;
mod service;

pub use link::{Link, Snapshot};
pub use notice::{Attachment, AttachmentKind, Format, Kind, Notice, Picture, Privacy, Raw, Settings, shape};
pub use route::Route;
pub use service::{Command, Config, Event, Service, State};
