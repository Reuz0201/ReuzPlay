//! ReuzPlay: the other players of the game's own multiplayer, Convoy, read from the game's memory as the weather is
//! (weather.rs): read-only, from outside the game, on a thread of its own. The SDK says nothing of them.
//!
//! A global points to the game's multiplayer session (null: none). It holds an array of its players' pointers (one of
//! the game's arrays: `+0x08` the entries, `+0x10` how many) and, 0x28 before that array, the pointer to the player's
//! own. Found in the game's code by the walk along that array ([`WALK`]). Of a player:
//!
//! - `+0x10`: the number the session gave them (u16; the `client_id` the game logs as they connect);
//! - `+0xa8`, `+0xb0`: where they are, before and now (each two floats: the game's x and z);
//! - `+0xf0`: their name (UTF-8), its length in bytes at `+0xf8`.
//!
//! Worked out on version 1.61 in a Convoy of two, both driving (2026-12-22). What's read is checked, and a player that
//! doesn't add up is left out; a game whose code doesn't match shows none.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use westplay_shared::BridgeMapping;
use westplay_shared::navigator::find_unique;

use crate::route::{Memory, Process, Section, section};

/// How often they're read in a session, and how often one is looked for.
const READ_EVERY: Duration = Duration::from_millis(250);
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// How long before a game whose session couldn't be found is looked at again.
const RETRY_AFTER: Duration = Duration::from_secs(30);

/// The player's own pointer, this far before the players' array.
const OWN_BEFORE: usize = 0x28;
const PLAYER_ID: usize = 0x10;
const PLAYER_AT: usize = 0xb0;
const PLAYER_NAME: usize = 0xf0;
const PLAYER_NAME_LENGTH: usize = 0xf8;
const PLAYER_SIZE: usize = 0x100;
/// More than any session has, a longer name than the game takes, and further out than any map: a layout misread.
const MAX_PLAYERS: usize = 256;
const MAX_NAME: usize = 256;
const MAX_AWAY: f32 = 1_000_000.0;

/// Another player: their number in the session, where they are (the game's x and z) and their name.
#[derive(Clone, Debug, PartialEq)]
pub struct ConvoyPlayer {
    pub id: u16,
    pub x: f32,
    pub z: f32,
    pub name: String,
}

/// The global pointing to the session (its offset in the executable), and the players' array in the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Layout {
    global_rva: usize,
    players: usize,
}

/// The other players, sent at every read while there are any (a page just loaded has them at once), and once as there
/// are none any more.
pub struct ConvoyWatch {
    pub updates: Receiver<Vec<ConvoyPlayer>>,
    /// Its thread ends with it (`worker`).
    _ending: crate::worker::Ending,
}

impl ConvoyWatch {
    pub fn start(bridge: Arc<BridgeMapping>) -> Self {
        let (sender, updates) = mpsc::channel();
        let (ending, ended) = crate::worker::ending();
        let _ = std::thread::Builder::new().name("westplay-convoy".into()).spawn(move || {
            let mut game: Option<(Process, Layout)> = None;
            let mut failed: Option<(u32, Instant)> = None;
            let mut count = 0;
            while !ended.now() {
                let pid = bridge.bridge().plugin.pid.load(Ordering::Acquire);
                if game.as_ref().map(|(process, _)| process.pid) != Some(pid) {
                    game = None;
                    let retry = failed.is_none_or(|(failed_pid, at)| failed_pid != pid || at.elapsed() >= RETRY_AFTER);
                    if pid != 0 && retry {
                        game = open(pid);
                        failed = game.is_none().then(|| (pid, Instant::now()));
                    }
                }
                let players = game.as_ref().and_then(|(process, layout)| read(process, process.base, layout));
                let players = players.unwrap_or_default();
                let before = std::mem::replace(&mut count, players.len());
                if before != count {
                    log!("convoy: {count} other players");
                }
                if (before > 0 || count > 0) && sender.send(players).is_err() {
                    return;
                }
                std::thread::sleep(if count > 0 { READ_EVERY } else { LOOK_EVERY });
            }
        });
        Self { updates, _ending: ending }
    }
}

/// The game's process, and where it keeps its session (from its executable file).
fn open(pid: u32) -> Option<(Process, Layout)> {
    let process = Process::open(pid, "convoy")?;
    let image = std::fs::read(&process.exe).ok()?;
    let Some(layout) = section(&image, b".text\0").and_then(|text| locate(&text)) else {
        log!("convoy: the game's session wasn't found in {} (a new game version?)", process.exe.display());
        return None;
    };
    log!("convoy: found in the game ({layout:x?})");
    Some((process, layout))
}

/// The session's other players, read through `layout` from the game loaded at `base`; `None` with no session, or one
/// that doesn't add up.
fn read(memory: &impl Memory, base: usize, layout: &Layout) -> Option<Vec<ConvoyPlayer>> {
    let session = memory.u64_at(base.checked_add(layout.global_rva)?)? as usize;
    if session == 0 {
        return None;
    }
    let array = session.checked_add(layout.players)?;
    let own = memory.u64_at(array.checked_sub(OWN_BEFORE)?)? as usize;
    let entries = memory.u64_at(array.checked_add(0x08)?)? as usize;
    let count = memory.u64_at(array.checked_add(0x10)?)? as usize;
    // Not joined yet: without the player's own, theirs would be shown as another's.
    if own == 0 || entries == 0 || count > MAX_PLAYERS {
        return None;
    }
    let others = (0..count).filter_map(|index| {
        let player = memory.u64_at(entries.checked_add(index * 8)?)? as usize;
        (player != 0 && player != own).then(|| read_player(memory, player)).flatten()
    });
    Some(others.collect())
}

/// The player at `address`, if they add up and are somewhere (one still joining is at 0, 0).
fn read_player(memory: &impl Memory, address: usize) -> Option<ConvoyPlayer> {
    let mut bytes = [0u8; PLAYER_SIZE];
    if !memory.read(address, &mut bytes) {
        return None;
    }
    let float = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let id = u16::from_le_bytes(bytes[PLAYER_ID..PLAYER_ID + 2].try_into().unwrap());
    let (x, z) = (float(PLAYER_AT), float(PLAYER_AT + 4));
    let somewhere = x.is_finite() && z.is_finite() && x.abs() < MAX_AWAY && z.abs() < MAX_AWAY && (x, z) != (0.0, 0.0);
    if !somewhere {
        return None;
    }
    let name = u64::from_le_bytes(bytes[PLAYER_NAME..PLAYER_NAME + 8].try_into().unwrap()) as usize;
    let length =
        u32::from_le_bytes(bytes[PLAYER_NAME_LENGTH..PLAYER_NAME_LENGTH + 4].try_into().unwrap()) as usize;
    if name == 0 || length > MAX_NAME {
        return None;
    }
    let mut text = vec![0u8; length];
    if length > 0 && !memory.read(name, &mut text) {
        return None;
    }
    Some(ConvoyPlayer { id, x, z, name: String::from_utf8(text).ok()? })
}

/// The game's walk along the session's players: `mov rbx, [global]; mov rbp, [rbx+count]; test rbp, rbp; je …;
/// cmp rdi, [rbx+count]; jae …; lea rcx, [rbx+players]; cmp rdi, [rcx+10h]; jae …; mov rax, [rcx+8];
/// mov rdx, [rax+rdi*8]; test rdx, rdx`.
#[rustfmt::skip]
const WALK: [Option<u8>; 52] = [
    Some(0x48), Some(0x8b), Some(0x1d), None, None, None, None, // mov rbx, [rip+global]
    Some(0x48), Some(0x8b), Some(0xab), None, None, Some(0x00), Some(0x00), // mov rbp, [rbx+count]
    Some(0x48), Some(0x85), Some(0xed), // test rbp, rbp
    Some(0x74), None, // je
    Some(0x48), Some(0x3b), Some(0xbb), None, None, Some(0x00), Some(0x00), // cmp rdi, [rbx+count]
    Some(0x73), None, // jae
    Some(0x48), Some(0x8d), Some(0x8b), None, None, Some(0x00), Some(0x00), // lea rcx, [rbx+players]
    Some(0x48), Some(0x3b), Some(0x79), Some(0x10), // cmp rdi, [rcx+10h]
    Some(0x73), None, // jae
    Some(0x48), Some(0x8b), Some(0x41), Some(0x08), // mov rax, [rcx+8]
    Some(0x48), Some(0x8b), Some(0x14), Some(0xf8), // mov rdx, [rax+rdi*8]
    Some(0x48), Some(0x85), Some(0xd2), // test rdx, rdx
];

/// The session's layout, from the game's code (`.text`): the one place shaped as [`WALK`], adding up.
fn locate(text: &Section) -> Option<Layout> {
    let at = find_unique(text.bytes, &WALK)?;
    let word = |offset: usize| {
        let bytes = text.bytes[at + offset..at + offset + 4].try_into().unwrap();
        i32::from_le_bytes(bytes)
    };
    let (count, again, players) = (word(10) as usize, word(22) as usize, word(31) as usize);
    let global_rva = (text.rva + at + 7).wrapping_add_signed(word(3) as isize);
    (count == again && count == players + 0x10 && players >= OWN_BEFORE).then_some(Layout { global_rva, players })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    /// The walk as ETS2 1.61 has it.
    const CODE: [u8; 52] = [
        0x48, 0x8b, 0x1d, 0x83, 0x0e, 0x53, 0x02, 0x48, 0x8b, 0xab, 0xe8, 0x02, 0x00, 0x00, 0x48, 0x85, 0xed, 0x74, 0x43,
        0x48, 0x3b, 0xbb, 0xe8, 0x02, 0x00, 0x00, 0x73, 0x32, 0x48, 0x8d, 0x8b, 0xd8, 0x02, 0x00, 0x00, 0x48, 0x3b, 0x79,
        0x10, 0x73, 0x55, 0x48, 0x8b, 0x41, 0x08, 0x48, 0x8b, 0x14, 0xf8, 0x48, 0x85, 0xd2,
    ];

    #[test]
    fn finds_the_session_by_the_walk_along_its_players() {
        let layout = Layout { global_rva: 0x37171f8, players: 0x2d8 };
        assert_eq!(locate(&Section { rva: 0x11e636e, bytes: &CODE }), Some(layout));
        // Two such places, or one whose offsets don't add up: none.
        assert_eq!(locate(&Section { rva: 0x1000, bytes: &[CODE, CODE].concat() }), None);
        let mut other = CODE;
        other[22] = 0xe0;
        assert_eq!(locate(&Section { rva: 0x1000, bytes: &other }), None);
    }

    #[derive(Default)]
    struct FakeMemory {
        blocks: BTreeMap<usize, Vec<u8>>,
    }

    impl Memory for FakeMemory {
        fn read(&self, address: usize, buffer: &mut [u8]) -> bool {
            let Some((&start, block)) = self.blocks.range(..=address).next_back() else { return false };
            let Some(bytes) = block.get(address - start..address - start + buffer.len()) else { return false };
            buffer.copy_from_slice(bytes);
            true
        }
    }

    const LAYOUT: Layout = Layout { global_rva: 0x100, players: 0x2d8 };

    fn player(id: u16, at: [f32; 2], name: usize, length: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; PLAYER_SIZE];
        bytes[0x10..0x12].copy_from_slice(&id.to_le_bytes());
        bytes[0xb0..0xb4].copy_from_slice(&at[0].to_le_bytes());
        bytes[0xb4..0xb8].copy_from_slice(&at[1].to_le_bytes());
        bytes[0xf0..0xf8].copy_from_slice(&(name as u64).to_le_bytes());
        bytes[0xf8..0xfc].copy_from_slice(&(length as u32).to_le_bytes());
        bytes
    }

    /// The game loaded at 0x1000, in a session with the player (10) and a friend (1) at `at`.
    fn game(at: [f32; 2]) -> FakeMemory {
        let mut memory = FakeMemory::default();
        let name = "друг";
        let words = |words: &[u64]| words.iter().flat_map(|word| word.to_le_bytes()).collect::<Vec<u8>>();
        memory.blocks.insert(0x1100, words(&[0x20000]));
        let mut session = vec![0u8; 0x300];
        session[0x2b0..0x2b8].copy_from_slice(&0x50000u64.to_le_bytes());
        session[0x2e0..0x2f0].copy_from_slice(&words(&[0x30000, 2]));
        memory.blocks.insert(0x20000, session);
        memory.blocks.insert(0x30000, words(&[0x40000, 0x50000]));
        memory.blocks.insert(0x40000, player(1, at, 0x60000, name.len()));
        memory.blocks.insert(0x50000, player(10, [1.0, 2.0], 0x60000, name.len()));
        memory.blocks.insert(0x60000, name.as_bytes().to_vec());
        memory
    }

    #[test]
    fn reads_the_others_with_their_names() {
        let friend = ConvoyPlayer { id: 1, x: 45631.5, z: 39297.0, name: "друг".into() };
        assert_eq!(read(&game([45631.5, 39297.0]), 0x1000, &LAYOUT), Some(vec![friend]));
    }

    #[test]
    fn leaves_out_who_is_nowhere_and_reads_no_session_as_none() {
        assert_eq!(read(&game([0.0, 0.0]), 0x1000, &LAYOUT), Some(vec![]));
        assert_eq!(read(&game([f32::NAN, 1.0]), 0x1000, &LAYOUT), Some(vec![]));
        let mut alone = game([1.0, 1.0]);
        alone.blocks.insert(0x1100, vec![0u8; 8]);
        assert_eq!(read(&alone, 0x1000, &LAYOUT), None);
    }
}
