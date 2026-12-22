//! The cab's Telegram app: the latest chats and a chat's latest messages, read when the page asks. Only read: nothing is
//! sent, and nothing is marked as seen.

use std::time::Duration;

use grammers_client::message::Message;
use grammers_client::peer::Peer;
use grammers_session::types::PeerId;
use grammers_tl_types as tl;
use serde::Serialize;
use tokio::time::timeout;

use crate::incoming::{Incoming, attachment, kind_of, name_of};
use crate::notice::{Attachment, Kind, Picture, Privacy, Settings};
use crate::service::Event;

/// How many chats the app lists, and how many of a chat's messages it shows.
const CHATS: usize = 30;
const MESSAGES: usize = 30;
/// Most characters of a message shown in its chat.
const MOST_TEXT: usize = 1500;
const PREVIEW_TEXT: usize = 140;
/// The largest picture of a message in the app: they're many at once.
const PICTURE_BYTES: usize = 120_000;
const READ: Duration = Duration::from_secs(20);

/// A chat in the app's list, with its last message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    /// Telegram's number for it, as words (too long for the page's numbers).
    pub id: String,
    pub kind: Kind,
    pub name: String,
    /// The player's own notes (Saved Messages).
    pub saved: bool,
    pub unread: i32,
    pub last: Option<Line>,
}

/// A message in the app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub id: i32,
    /// The player wrote it.
    pub mine: bool,
    /// Who wrote it, in a group.
    pub sender: Option<String>,
    /// None where there are no words, or the player keeps them off the screen (`hidden`).
    pub text: Option<String>,
    pub attachment: Option<Attachment>,
    pub hidden: bool,
    pub at: i64,
}

/// What the app is told. Lists are none when Telegram couldn't be asked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type")]
pub enum Told {
    #[serde(rename = "telegramChats")]
    Chats { chats: Option<Vec<Chat>> },
    #[serde(rename = "telegramAvatar")]
    Avatar { chat: String, src: String },
    #[serde(rename = "telegramMessages")]
    Messages { chat: String, messages: Option<Vec<Line>> },
    #[serde(rename = "telegramPicture")]
    Picture { chat: String, id: i32, picture: Picture },
}

pub fn chat_id(id: PeerId) -> String {
    id.bot_api_dialog_id().map(|id| id.to_string()).unwrap_or_default()
}

fn parse_id(id: &str) -> Option<PeerId> {
    PeerId::from_bot_api_dialog_id(id.parse().ok()?)
}

fn line(message: &Message, kind: Kind, settings: &Settings, most: usize) -> Option<Line> {
    let attachment = attachment(message)?;
    let hidden = settings.privacy == Privacy::NameOnly;
    let sender = (kind == Kind::Group && !message.outgoing())
        .then(|| message.sender().map(name_of).filter(|name| !name.is_empty()))
        .flatten();
    Some(Line {
        id: message.id(),
        mine: message.outgoing(),
        sender,
        text: if hidden { None } else { cut(message.text(), most) },
        attachment: attachment.filter(|_| !hidden),
        hidden,
        at: message.date().as_second(),
    })
}

/// `text` without the space around it, at most `most` characters; none for none.
fn cut(text: &str, most: usize) -> Option<String> {
    let text = text.trim();
    if text.chars().count() <= most {
        return (!text.is_empty()).then(|| text.to_owned());
    }
    let short: String = text.chars().take(most - 1).collect();
    Some(format!("{}…", short.trim_end()))
}

impl Incoming {
    fn told(&self, told: Told) {
        let _ = self.events.send(Event::App(told));
    }

    /// Tells the latest chats, then the photos of those the page hasn't (`have`: their ids).
    pub async fn chats(self, settings: Settings, have: Vec<String>) {
        // Apart: `grammers` gives up on a list it can't make sense of by panicking, which mustn't end the client.
        let reading = {
            let client = self.client.clone();
            tokio::spawn(async move {
                let mut list = client.iter_dialogs().limit(CHATS);
                let mut found = Vec::new();
                while let Some(chat) = list.next().await? {
                    found.push(chat);
                }
                Ok::<_, grammers_mtsender::InvocationError>(found)
            })
        };
        let stop = reading.abort_handle();
        let Ok(Ok(Ok(found))) = timeout(READ, reading).await else {
            stop.abort();
            return self.told(Told::Chats { chats: None });
        };
        let mut chats = Vec::new();
        let mut peers: Vec<(String, Peer)> = Vec::new();
        for dialog in found {
            // Not the archive's folder, only chats.
            let tl::enums::Dialog::Dialog(raw) = &dialog.raw else { continue };
            let peer = dialog.peer();
            let id = chat_id(peer.id());
            if id.is_empty() {
                continue;
            }
            self.known().peers.insert(peer.id(), peer.clone());
            let kind = kind_of(peer);
            chats.push(Chat {
                id: id.clone(),
                kind,
                name: name_of(peer),
                saved: matches!(peer, Peer::User(user) if user.is_self()),
                unread: raw.unread_count.max(0),
                last: dialog.last_message.as_ref().and_then(|message| line(message, kind, &settings, PREVIEW_TEXT)),
            });
            if !have.contains(&id) {
                peers.push((id, peer.clone()));
            }
        }
        self.told(Told::Chats { chats: Some(chats) });
        for (chat, peer) in peers {
            let this = self.clone();
            tokio::spawn(async move {
                let Ok(_turn) = this.browsing.acquire().await else { return };
                if let Some(src) = this.photo(&peer).await {
                    this.told(Told::Avatar { chat, src });
                }
            });
        }
    }

    /// Tells a chat's latest messages, oldest first, then the pictures of those the page hasn't (`have`: their ids).
    pub async fn messages(self, chat: String, settings: Settings, have: Vec<i32>) {
        let read = async {
            let id = parse_id(&chat)?;
            let peer = self.peer(None, id, None, true).await?;
            let mut list = self.client.iter_messages(peer.to_ref().await.ok()??).limit(MESSAGES);
            let mut found = Vec::new();
            while let Some(message) = list.next().await.ok()? {
                found.push(message);
            }
            found.reverse();
            Some((kind_of(&peer), found))
        };
        let Some((kind, found)) = timeout(READ, read).await.ok().flatten() else {
            return self.told(Told::Messages { chat, messages: None });
        };
        let messages = found.iter().filter_map(|message| line(message, kind, &settings, MOST_TEXT)).collect();
        self.told(Told::Messages { chat: chat.clone(), messages: Some(messages) });
        if settings.privacy == Privacy::NameOnly {
            return;
        }
        // The newest first: those are on the screen.
        for message in found.into_iter().rev() {
            let Some(media) = message.media().filter(|_| !have.contains(&message.id())) else { continue };
            let (this, chat) = (self.clone(), chat.clone());
            tokio::spawn(async move {
                let Ok(_turn) = this.browsing.acquire().await else { return };
                if let Some(picture) = this.still_of(&media, PICTURE_BYTES).await {
                    this.told(Told::Picture { chat, id: message.id(), picture });
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chats_number_comes_back_as_it_went() {
        for id in [PeerId::user(777000), PeerId::chat(4242), PeerId::channel(1234567890)] {
            let id = id.unwrap();
            assert_eq!(parse_id(&chat_id(id)), Some(id));
        }
        assert_eq!(parse_id("nonsense"), None);
        assert_eq!(parse_id("0"), None);
    }

    #[test]
    fn long_words_are_cut_and_their_lines_kept() {
        assert_eq!(cut("  a\nb ", 10).as_deref(), Some("a\nb"));
        assert_eq!(cut(" \n", 10), None);
        assert_eq!(cut("приветики", 5).as_deref(), Some("прив…"));
    }

    #[test]
    fn the_page_is_told_by_type() {
        let json = serde_json::to_value(Told::Chats { chats: None }).unwrap();
        assert_eq!(json, serde_json::json!({ "type": "telegramChats", "chats": null }));
        let line = Line { id: 1, mine: true, sender: None, text: None, attachment: None, hidden: false, at: 5 };
        let told = Told::Messages { chat: "7".into(), messages: Some(vec![line]) };
        assert_eq!(serde_json::to_value(told).unwrap()["messages"][0]["mine"], true);
    }
}
