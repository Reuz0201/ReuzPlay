//! A new message on its way to the screen: whose it is, what it says and what's in it. The words go first, at once;
//! the pictures (the sticker, the GIF, the chat's photo) follow when they're here.

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use base64::Engine;
use grammers_client::Client;
use grammers_client::media::{Document, Downloadable, Media, PhotoSize};
use grammers_client::message::Message;
use grammers_client::peer::Peer;
use grammers_session::types::{PeerId, PeerRef};
use grammers_tl_types as tl;
use tokio::sync::Semaphore;
use tokio::time::timeout;

use crate::chats::chat_id;
use crate::notice::{Attachment, AttachmentKind, Format, Kind, Picture, Raw, Settings, shape};
use crate::service::Event;

/// Most bytes fetched for one message's picture: a larger GIF shows its still instead.
const MOST_BYTES: usize = 2_500_000;
/// A photo is fetched in the largest size up to this: the banner shows it small.
const PHOTO_BYTES: usize = 250_000;
/// A picture that takes longer isn't waited for: the banner is gone by then.
const FETCH: Duration = Duration::from_secs(12);
const LOOK_UP: Duration = Duration::from_secs(8);
/// How far down the list of chats a name is looked for: whoever just wrote is at its top.
const CHATS_LOOKED_AT: usize = 40;
const PHOTOS_KEPT: usize = 60;

/// What's remembered between messages.
#[derive(Default)]
pub(crate) struct Known {
    pub(crate) peers: HashMap<PeerId, Peer>,
    /// The chats' photos, as `data:` addresses; none for a chat without one.
    photos: HashMap<PeerId, Option<String>>,
}

#[derive(Clone)]
pub struct Incoming {
    pub(crate) client: Client,
    pub(crate) events: Sender<Event>,
    known: Arc<Mutex<Known>>,
    /// A few messages' pictures at a time.
    fetching: Arc<Semaphore>,
    /// The same for the cab's app (chats.rs), apart: it never keeps a new message waiting.
    pub(crate) browsing: Arc<Semaphore>,
}

impl Incoming {
    pub fn new(client: Client, events: Sender<Event>) -> Self {
        let turns = |count| Arc::new(Semaphore::new(count));
        Self { client, events, known: Arc::default(), fetching: turns(3), browsing: turns(3) }
    }

    pub(crate) fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Tells the screen of `message`, if the player wants it told.
    pub async fn take(self, message: Message, settings: Settings) {
        let Some(attachment) = attachment(&message) else { return };
        let chat_ref = message.peer_ref().await.ok().flatten();
        let chat = self.peer(message.peer(), message.peer_id(), chat_ref, true).await;
        let (kind, name) = match &chat {
            Some(chat) => (kind_of(chat), name_of(chat)),
            // Nobody known by that id: told as what it can only be, a person's (the page gives it a name).
            None => (kind_by_id(message.peer_id()), String::new()),
        };
        let sender = match message.sender_id() {
            Some(id) if kind == Kind::Group => {
                let sender_ref = message.sender_ref().await.ok().flatten();
                self.peer(message.sender(), id, sender_ref, false).await.map(|peer| name_of(&peer))
            }
            _ => None,
        };
        let raw = Raw {
            id: message.id(),
            chat_id: chat_id(message.peer_id()),
            kind,
            chat: name,
            sender,
            text: message.text().to_owned(),
            attachment,
            at: message.date().as_second(),
        };
        let Some(mut notice) = shape(raw, &settings) else { return };
        let _ = self.events.send(Event::Notice(notice.clone()));

        let Ok(_turn) = self.fetching.acquire().await else { return };
        let picture = async {
            match (&notice.attachment, message.media()) {
                (Some(_), Some(media)) => self.picture(&media).await,
                _ => None,
            }
        };
        let photo = async {
            match &chat {
                Some(chat) => self.photo(chat).await,
                None => None,
            }
        };
        let (picture, photo) = tokio::join!(picture, photo);
        if picture.is_none() && photo.is_none() {
            return;
        }
        if let Some(attachment) = &mut notice.attachment {
            attachment.picture = picture;
        }
        notice.avatar = photo;
        notice.more = true;
        let _ = self.events.send(Event::Notice(notice));
    }

    /// Who has this id. Telegram often sends a message with the id alone: then as remembered, asked of Telegram, or
    /// found in the list of chats (`listed`).
    pub(crate) async fn peer(
        &self,
        given: Option<&Peer>,
        id: PeerId,
        reference: Option<PeerRef>,
        listed: bool,
    ) -> Option<Peer> {
        if let Some(peer) = given.filter(|peer| !name_of(peer).is_empty()) {
            self.known().peers.insert(id, peer.clone());
            return Some(peer.clone());
        }
        if let Some(peer) = self.known().peers.get(&id) {
            return Some(peer.clone());
        }
        let asked = async {
            if let Some(reference) = reference {
                if let Ok(peer) = self.client.resolve_peer(reference).await {
                    return Some(peer);
                }
            }
            if !listed {
                return None;
            }
            let mut chats = self.client.iter_dialogs();
            for _ in 0..CHATS_LOOKED_AT {
                let chat = chats.next().await.ok()??;
                self.known().peers.insert(chat.peer_id(), chat.peer().clone());
                if chat.peer_id() == id {
                    return Some(chat.peer().clone());
                }
            }
            None
        };
        let found = timeout(LOOK_UP, asked).await.ok().flatten();
        if let Some(peer) = &found {
            self.known().peers.insert(id, peer.clone());
        }
        found.or_else(|| given.cloned())
    }

    /// The chat's photo, small.
    pub(crate) async fn photo(&self, chat: &Peer) -> Option<String> {
        if let Some(kept) = self.known().photos.get(&chat.id()) {
            return kept.clone();
        }
        let photo = match chat.photo(false).await.ok()? {
            // One that couldn't be fetched is tried again with the next message.
            Some(photo) => {
                let bytes = self.fetch(&photo, PHOTO_BYTES).await?;
                Some(address(image_type(&bytes)?, &bytes))
            }
            None => None,
        };
        let mut known = self.known();
        if known.photos.len() >= PHOTOS_KEPT {
            known.photos.clear();
        }
        known.photos.insert(chat.id(), photo.clone());
        photo
    }

    async fn picture(&self, media: &Media) -> Option<Picture> {
        match media {
            // One that deletes itself once seen isn't shown.
            Media::Photo(photo) if photo.ttl_seconds().is_none() => self.still(&photo.thumbs(), PHOTO_BYTES).await,
            Media::Sticker(sticker) => self.moving(&sticker.document).await,
            Media::Document(document) if document.raw.ttl_seconds.is_none() => match document_kind(document).0 {
                AttachmentKind::Gif => self.moving(document).await,
                AttachmentKind::Video | AttachmentKind::VideoNote | AttachmentKind::File => {
                    self.still(&document.thumbs(), PHOTO_BYTES).await
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// The sticker or GIF itself, or its still when it's too large or of an unknown kind.
    async fn moving(&self, document: &Document) -> Option<Picture> {
        let mime = document.mime_type().unwrap_or_default();
        let format = match mime {
            "application/x-tgsticker" => Some(Format::Lottie),
            "video/webm" | "video/mp4" => Some(Format::Video),
            "image/webp" | "image/gif" | "image/png" | "image/jpeg" => Some(Format::Image),
            _ => None,
        };
        if let Some(format) = format {
            if document.size().is_some_and(|size| size <= MOST_BYTES) {
                if let Some(bytes) = self.fetch(document, MOST_BYTES).await {
                    let mime = if format == Format::Lottie { "application/gzip" } else { mime };
                    return Some(Picture { format, src: address(mime, &bytes) });
                }
            }
        }
        self.still(&document.thumbs(), PHOTO_BYTES).await
    }

    /// A picture of what was sent that stands still, at most `most` bytes: the app shows many at once.
    pub(crate) async fn still_of(&self, media: &Media, most: usize) -> Option<Picture> {
        match media {
            Media::Photo(photo) if photo.ttl_seconds().is_none() => self.still(&photo.thumbs(), most).await,
            Media::Sticker(sticker) => self.still(&sticker.document.thumbs(), most).await,
            Media::Document(document) if document.raw.ttl_seconds.is_none() => match document_kind(document).0 {
                AttachmentKind::Gif | AttachmentKind::Video | AttachmentKind::VideoNote | AttachmentKind::File => {
                    self.still(&document.thumbs(), most).await
                }
                _ => None,
            },
            _ => None,
        }
    }

    async fn still(&self, sizes: &[PhotoSize], most: usize) -> Option<Picture> {
        let real = |size: &&PhotoSize| {
            matches!(size, PhotoSize::Size(_) | PhotoSize::Cached(_) | PhotoSize::Progressive(_))
                && size.size() <= most
        };
        // None but the few bytes that came with the message: those, blurred.
        let size = sizes
            .iter()
            .filter(real)
            .max_by_key(|size| size.size())
            .or_else(|| sizes.iter().find(|size| matches!(size, PhotoSize::Stripped(_)) && size.size() > 0))?;
        let bytes = self.fetch(size, most).await?;
        Some(Picture { format: Format::Image, src: address(image_type(&bytes)?, &bytes) })
    }

    async fn fetch<D: Downloadable>(&self, what: &D, most: usize) -> Option<Vec<u8>> {
        let all = async {
            let mut chunks = self.client.iter_download(what);
            let mut bytes = Vec::new();
            while let Some(chunk) = chunks.next().await.ok()? {
                bytes.extend(chunk);
                if bytes.len() > most {
                    return None;
                }
            }
            (!bytes.is_empty()).then_some(bytes)
        };
        timeout(FETCH, all).await.ok().flatten()
    }
}

pub(crate) fn kind_of(peer: &Peer) -> Kind {
    match peer {
        Peer::User(user) if user.is_bot() => Kind::Bot,
        Peer::User(_) => Kind::Private,
        Peer::Group(_) => Kind::Group,
        Peer::Channel(_) | Peer::Community(_) => Kind::Channel,
    }
}

/// A group is one the player may not have asked for: a chat not known isn't taken for a person's.
fn kind_by_id(id: PeerId) -> Kind {
    match id.kind() {
        grammers_session::types::PeerKind::User => Kind::Private,
        grammers_session::types::PeerKind::Chat => Kind::Group,
        _ => Kind::Channel,
    }
}

/// The name people see: a person's in full, or their @name.
pub(crate) fn name_of(peer: &Peer) -> String {
    let name = match peer {
        Peer::User(user) => user.full_name(),
        other => other.name().unwrap_or_default().to_owned(),
    };
    if !name.trim().is_empty() {
        return name.trim().to_owned();
    }
    peer.username().map(|name| format!("@{name}")).unwrap_or_default()
}

/// What `message` has with it (`Some(None)`: only words); none for one there's nothing to tell of (someone joined, a
/// photo was changed).
pub(crate) fn attachment(message: &Message) -> Option<Option<Attachment>> {
    if let Some(action) = message.action() {
        let missed = matches!(
            action,
            tl::enums::MessageAction::PhoneCall(call)
                if matches!(call.reason, Some(tl::enums::PhoneCallDiscardReason::Missed))
        );
        return missed.then(|| Some(Attachment::new(AttachmentKind::MissedCall)));
    }
    let Some(media) = message.media() else {
        let bare = message.text().is_empty();
        return Some(bare.then(|| Attachment::new(AttachmentKind::Other)));
    };
    Some(attached(&media))
}

fn attached(media: &Media) -> Option<Attachment> {
    let plain = |kind| Some(Attachment::new(kind));
    match media {
        // A link's preview: the link is in the words.
        Media::WebPage(_) => None,
        Media::Photo(_) => plain(AttachmentKind::Photo),
        Media::Sticker(sticker) => Some(Attachment {
            emoji: Some(sticker.emoji().to_owned()).filter(|emoji| !emoji.is_empty()),
            ..Attachment::new(AttachmentKind::Sticker)
        }),
        Media::Document(document) => {
            let (kind, name, seconds) = document_kind(document);
            Some(Attachment { name, seconds, ..Attachment::new(kind) })
        }
        Media::Dice(dice) => {
            Some(Attachment { emoji: Some(dice.emoji().to_owned()), ..Attachment::new(AttachmentKind::Dice) })
        }
        Media::Contact(contact) => {
            let name = format!("{} {}", contact.raw.first_name, contact.raw.last_name).trim().to_owned();
            Some(Attachment { name: Some(name), ..Attachment::new(AttachmentKind::Contact) })
        }
        Media::Venue(venue) => {
            Some(Attachment { name: Some(venue.title().to_owned()), ..Attachment::new(AttachmentKind::Location) })
        }
        Media::Geo(_) | Media::GeoLive(_) => plain(AttachmentKind::Location),
        Media::Poll(_) => plain(AttachmentKind::Poll),
        _ => plain(AttachmentKind::Other),
    }
}

/// What a document is, its name where that says something, and how long it lasts.
fn document_kind(document: &Document) -> (AttachmentKind, Option<String>, Option<u32>) {
    use tl::enums::DocumentAttribute as Is;
    let Some(tl::enums::Document::Document(raw)) = &document.raw.document else {
        return (AttachmentKind::Other, None, None);
    };
    let animated = raw.attributes.iter().any(|attribute| matches!(attribute, Is::Animated));
    for attribute in &raw.attributes {
        match attribute {
            Is::Audio(audio) if audio.voice => {
                return (AttachmentKind::Voice, None, Some(audio.duration.max(0) as u32));
            }
            Is::Audio(audio) => {
                let title = [audio.performer.as_deref(), audio.title.as_deref()];
                let title = title.into_iter().flatten().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" – ");
                let name = Some(title).filter(|title| !title.is_empty()).or_else(|| document.name().map(str::to_owned));
                return (AttachmentKind::Audio, name, Some(audio.duration.max(0) as u32));
            }
            Is::Video(video) if !animated => {
                let kind = if video.round_message { AttachmentKind::VideoNote } else { AttachmentKind::Video };
                return (kind, None, Some(video.duration.max(0.0) as u32));
            }
            _ => {}
        }
    }
    if animated || raw.mime_type == "image/gif" {
        return (AttachmentKind::Gif, None, None);
    }
    (AttachmentKind::File, document.name().filter(|name| !name.is_empty()).map(str::to_owned), None)
}

fn address(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// What kind of picture `bytes` are, by how they start; none, not one the page can show.
fn image_type(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xff, 0xd8, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(mime: &str, attributes: Vec<tl::enums::DocumentAttribute>) -> Media {
        let raw = tl::types::Document {
            id: 1,
            access_hash: 0,
            file_reference: Vec::new(),
            date: 0,
            mime_type: mime.into(),
            size: 10,
            thumbs: None,
            video_thumbs: None,
            dc_id: 2,
            attributes,
        };
        let media = tl::types::MessageMediaDocument {
            nopremium: false,
            spoiler: false,
            video: false,
            round: false,
            voice: false,
            document: Some(raw.into()),
            alt_documents: None,
            video_cover: None,
            video_timestamp: None,
            ttl_seconds: None,
        };
        Media::from_raw(media.into()).unwrap()
    }

    fn video(round_message: bool) -> tl::enums::DocumentAttribute {
        tl::types::DocumentAttributeVideo {
            round_message,
            supports_streaming: false,
            nosound: false,
            duration: 12.6,
            w: 1,
            h: 1,
            preload_prefix_size: None,
            video_start_ts: None,
            video_codec: None,
        }
        .into()
    }

    #[test]
    fn a_gif_is_told_from_a_video() {
        let gif = attached(&document("video/mp4", vec![video(false), tl::enums::DocumentAttribute::Animated])).unwrap();
        assert_eq!(gif.kind, AttachmentKind::Gif);
        let film = attached(&document("video/mp4", vec![video(false)])).unwrap();
        assert_eq!((film.kind, film.seconds), (AttachmentKind::Video, Some(12)));
        assert_eq!(attached(&document("video/mp4", vec![video(true)])).unwrap().kind, AttachmentKind::VideoNote);
    }

    #[test]
    fn a_sticker_has_its_emoji() {
        let sticker = tl::types::DocumentAttributeSticker {
            mask: false,
            alt: "😂".into(),
            stickerset: tl::enums::InputStickerSet::Empty,
            mask_coords: None,
        };
        let sticker = attached(&document("image/webp", vec![sticker.into()])).unwrap();
        assert_eq!((sticker.kind, sticker.emoji.as_deref()), (AttachmentKind::Sticker, Some("😂")));
    }

    #[test]
    fn a_file_has_its_name_and_a_voice_message_its_length() {
        let name = tl::types::DocumentAttributeFilename { file_name: "cmr.pdf".into() };
        let file = attached(&document("application/pdf", vec![name.into()])).unwrap();
        assert_eq!((file.kind, file.name.as_deref()), (AttachmentKind::File, Some("cmr.pdf")));
        let voice =
            tl::types::DocumentAttributeAudio { voice: true, duration: 7, title: None, performer: None, waveform: None };
        let voice = attached(&document("audio/ogg", vec![voice.into()])).unwrap();
        assert_eq!((voice.kind, voice.seconds), (AttachmentKind::Voice, Some(7)));
    }

    #[test]
    fn pictures_are_known_by_their_first_bytes() {
        assert_eq!(image_type(&[0xff, 0xd8, 0xff]), Some("image/jpeg"));
        assert_eq!(image_type(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(image_type(b"<svg"), None);
        assert_eq!(address("image/png", &[1, 2, 3]), "data:image/png;base64,AQID");
    }
}
