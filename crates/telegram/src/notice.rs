//! What a Telegram message becomes on the cab's screen: who wrote, and, as the player allows, what.
//!
//! Nothing here touches the network: a message is reduced to a [`Raw`] (who, where, what) by the client, and
//! [`shape`] decides whether the player is told of it and how much of it the screen may show.

use serde::{Deserialize, Serialize};

/// How much of a message the cab's screen shows (it's in view of passengers, a stream, a friend beside the player).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Privacy {
    /// Who wrote and the message's first words.
    #[default]
    NameAndText,
    /// Only who wrote ("New message").
    NameOnly,
}

/// What kind of chat a message came in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Private,
    Bot,
    Group,
    Channel,
}

/// What the player wants to be told of. Private chats only by default: groups and channels are many a minute.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub privacy: Privacy,
    pub private_chats: bool,
    pub groups: bool,
    pub channels: bool,
    pub bots: bool,
    /// Most characters of a message's text sent to the screen; more are cut with an ellipsis (the banner has room for
    /// about these).
    pub max_text: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self { privacy: Privacy::NameAndText, private_chats: true, groups: false, channels: false, bots: false, max_text: 120 }
    }
}

impl Settings {
    fn wants(&self, kind: Kind) -> bool {
        match kind {
            Kind::Private => self.private_chats,
            Kind::Bot => self.bots,
            Kind::Group => self.groups,
            Kind::Channel => self.channels,
        }
    }
}

/// What a message has with it, or is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttachmentKind {
    Photo,
    Sticker,
    Gif,
    Video,
    /// A round video message.
    VideoNote,
    Voice,
    Audio,
    File,
    Location,
    Contact,
    Poll,
    Dice,
    /// A call the player didn't take.
    MissedCall,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub kind: AttachmentKind,
    /// The sticker's emoji, or the dice's.
    pub emoji: Option<String>,
    /// A file's name, a song's title, a contact's, a place's.
    pub name: Option<String>,
    pub seconds: Option<u32>,
    /// What it looks like; none until it's fetched, or where there's nothing to show.
    pub picture: Option<Picture>,
}

impl Attachment {
    pub fn new(kind: AttachmentKind) -> Self {
        Self { kind, emoji: None, name: None, seconds: None, picture: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Format {
    Image,
    /// Played over and over, without sound: a GIF, a video sticker.
    Video,
    /// An animated sticker: Lottie, gzipped.
    Lottie,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Picture {
    pub format: Format,
    /// A `data:` address: nothing is written to disk.
    pub src: String,
}

/// A new message as the client saw it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raw {
    pub id: i32,
    pub chat_id: String,
    pub kind: Kind,
    /// The chat's name (a person's, a group's, a channel's).
    pub chat: String,
    /// Who wrote it, in a group: the chat's name is the group's, not theirs.
    pub sender: Option<String>,
    pub text: String,
    /// The picture, file, voice message or such with it.
    pub attachment: Option<Attachment>,
    /// Unix time, seconds.
    pub at: i64,
}

/// What the cab's screen is sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub id: i32,
    /// The chat, as the cab's app knows it (chats.rs).
    pub chat_id: String,
    pub kind: Kind,
    pub chat: String,
    pub sender: Option<String>,
    /// The message's words, cut short; none when the player keeps them off the screen or there are none (media).
    pub text: Option<String>,
    /// What came with it; none when the player keeps what's written off the screen.
    pub attachment: Option<Attachment>,
    /// The player keeps what's written off the screen: only who wrote is told.
    pub hidden: bool,
    /// The chat's photo, a `data:` address; none until it's fetched, or where it has none.
    pub avatar: Option<String>,
    /// The notice was sent before: this is the same with its pictures, fetched meanwhile.
    pub more: bool,
    pub at: i64,
}

/// The notice for `raw`, or none when the player doesn't want one for this kind of chat.
pub fn shape(raw: Raw, settings: &Settings) -> Option<Notice> {
    if !settings.wants(raw.kind) {
        return None;
    }
    let text = match settings.privacy {
        Privacy::NameOnly => None,
        Privacy::NameAndText => {
            let line = one_line(&raw.text, settings.max_text);
            (!line.is_empty()).then_some(line)
        }
    };
    // In a group the sender is told with the chat; in a private chat the chat's name is the sender's.
    let sender = if raw.kind == Kind::Group { raw.sender.filter(|name| !name.is_empty()) } else { None };
    let hidden = settings.privacy == Privacy::NameOnly;
    let attachment = raw.attachment.filter(|_| !hidden);
    Some(Notice {
        id: raw.id,
        chat_id: raw.chat_id,
        kind: raw.kind,
        chat: raw.chat,
        sender,
        text,
        attachment,
        hidden,
        avatar: None,
        more: false,
        at: raw.at,
    })
}

/// `text` on one line (its line breaks and runs of spaces as one space), at most `max` characters, an ellipsis
/// where it was cut.
fn one_line(text: &str, max: usize) -> String {
    let joined = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if joined.chars().count() <= max {
        return joined;
    }
    let mut cut: String = joined.chars().take(max.saturating_sub(1)).collect();
    while cut.ends_with(' ') {
        cut.pop();
    }
    cut.push('…');
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(kind: Kind, text: &str) -> Raw {
        Raw { id: 1, chat_id: "7".into(), kind, chat: "Соня".into(), sender: Some("Соня".into()), text: text.into(), attachment: None, at: 0 }
    }

    #[test]
    fn a_private_message_is_shown_with_its_words() {
        let notice = shape(raw(Kind::Private, "привет"), &Settings::default()).unwrap();
        assert_eq!(notice.chat, "Соня");
        assert_eq!(notice.text.as_deref(), Some("привет"));
        assert_eq!(notice.sender, None);
    }

    #[test]
    fn name_only_keeps_the_words_off_the_screen() {
        let settings = Settings { privacy: Privacy::NameOnly, ..Settings::default() };
        let notice = shape(raw(Kind::Private, "секрет"), &settings).unwrap();
        assert_eq!(notice.text, None);
        assert!(notice.hidden);
        // Nor what came with them.
        let mut message = raw(Kind::Private, "");
        message.attachment = Some(Attachment::new(AttachmentKind::Photo));
        assert_eq!(shape(message, &settings).unwrap().attachment, None);
    }

    #[test]
    fn chats_the_player_didnt_ask_for_say_nothing() {
        let settings = Settings::default();
        for kind in [Kind::Group, Kind::Channel, Kind::Bot] {
            assert_eq!(shape(raw(kind, "hi"), &settings), None);
        }
        let all = Settings { groups: true, channels: true, bots: true, ..Settings::default() };
        for kind in [Kind::Group, Kind::Channel, Kind::Bot] {
            assert!(shape(raw(kind, "hi"), &all).is_some());
        }
        let none = Settings { private_chats: false, ..Settings::default() };
        assert_eq!(shape(raw(Kind::Private, "hi"), &none), None);
    }

    #[test]
    fn a_group_message_names_who_wrote_it() {
        let all = Settings { groups: true, ..Settings::default() };
        let mut message = raw(Kind::Group, "едем?");
        message.chat = "Дальнобои".into();
        message.sender = Some("Серёга".into());
        let notice = shape(message, &all).unwrap();
        assert_eq!(notice.chat, "Дальнобои");
        assert_eq!(notice.sender.as_deref(), Some("Серёга"));
    }

    #[test]
    fn text_is_one_line_and_cut_with_an_ellipsis() {
        assert_eq!(one_line("a\n\n b   c", 20), "a b c");
        assert_eq!(one_line("абвгдеёжз", 5), "абвг…");
        // Exactly the limit isn't cut.
        assert_eq!(one_line("абвгд", 5), "абвгд");
        // A cut doesn't leave a space before the ellipsis.
        assert_eq!(one_line("ab cd ef", 7), "ab cd…");
    }

    #[test]
    fn media_without_words_has_no_text() {
        let mut message = raw(Kind::Private, "");
        message.attachment = Some(Attachment::new(AttachmentKind::Sticker));
        let notice = shape(message, &Settings::default()).unwrap();
        assert_eq!(notice.attachment.unwrap().kind, AttachmentKind::Sticker);
        assert_eq!(notice.text, None);
    }

    #[test]
    fn saved_settings_missing_a_field_get_its_default() {
        let settings: Settings = serde_json::from_str(r#"{"groups":true}"#).unwrap();
        assert!(settings.groups && settings.private_chats);
        assert_eq!(settings.max_text, 120);
    }
}
