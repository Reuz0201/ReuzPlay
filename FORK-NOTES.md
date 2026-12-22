# WestPlay Lite: a lighter fork of WestPlay 2.4.1

This is a modified copy of [WestPlay 2.4.1](https://github.com/enes-less/WestPlay/tree/v2.4.1) (tag `v2.4.1`), the
last release published with its source, under the GNU General Public License, version 3 or later (see `LICENSE`).
It is not WestPlay 3, whose licence doesn't allow changing it, and it is not affiliated with or endorsed by WestPlay's
author. Changes are marked in the code with "lite fork" comments. Per GPL section 5(a), this file is the notice that
the work was modified.

The goal: a lighter mod, meaning less GPU, processor and memory taken from the game while the screen is on the
dashboard. Nothing was removed from what WestPlay shows or does.

## What changed

| Where | Change | Why it's lighter |
|---|---|---|
| `crates/host/src/capture.rs` | Frames published to the game: 60 → 30 per second (`MAX_FPS`) | Half the GPU copies, cursor paints and capture work; the dashboard panel is small and 30 fps reads as smooth |
| `crates/host/src/capture.rs` | While the game isn't drawing WestPlay's screen, frames go out at 5 per second (`IDLE_FPS`), and the cursor isn't redrawn | Nobody sees those frames; coming back into view, the next frame is due within one active interval (`Mailbox::set_interval`) |
| `crates/host/src/capture.rs` | Cursor redraw spacing: 6 ms → 16 ms (`CURSOR_INTERVAL`) | Up to ~60 cursor frames a second instead of ~166 while the mouse moves |
| `crates/host/src/lib.rs` | Tells the capture each second whether the screen is in view (`set_in_view`) | Feeds the idle rate above |
| `crates/host/src/webview.rs` | One `--disable-features` list that also switches off Translate, OptimizationHints, MediaRouter and AutofillServerCommunication in WebView2 | Less background work in Chromium's processes. (It has to be a single list: with several, Chromium keeps only the last) |
| `ui/src/cabin/state/store.ts` | Reduce Transparency is on by default (it's the same Settings › Appearance switch, which still turns it off) | The glass panels' backdrop blurs are redrawn by Chromium on the GPU the game is using; flat panels take none. Probably the biggest saving of the list (a guess from how the UI is drawn, not measured). A profile that saved the setting before keeps its choice |
| `ui/src/cabin/state/launch.ts` | `VIEW_TRANSITIONS = false`: app windows open and close, and light/dark changes, with no View Transition | In Chromium here (headless, also the upstream 2.4.1 interface) the page crashed (`STATUS_BREAKPOINT`) on the companion's Accounts and Map pages whenever the preview screen changed app; with the transitions off it doesn't, on every page. Also less GPU work: a transition draws the whole screen into snapshots each time. Set it to `true` to bring the animations back |
| `app/src/update.rs` | `LITE_FORK = true`: no update checks | The updater's endpoint and key are upstream's; the update it would offer (WestPlay 3) would replace this build |

Tests: the UI's tests (523) and its type check pass here. `capture.rs` has a new test (`out_of_view_frames_are_slow_and_coming_back_into_view_is_prompt`) and the
existing schedule test now expects `MAX_FPS`. The mailbox logic (the part that sets the rates) was run on its own and
passes; the Windows-only code (capture, WebView2, the app) needs a Windows machine to build and has not been built or
run in the game yet.

## ReuzPlay (2026-12-20)

The lite fork renamed ReuzPlay and given its own look, frame-rate choice and updates. Internal names (crates, the
game plugin `westplay.dll`, the mod's files, `Documents\WestPlay`, the app's identifier `app.westplay`) are unchanged,
so the game side and the player's saved settings keep working.

| Where | Change |
|---|---|
| `assets/logo.svg`, `app/icons/*`, `ui/public/reuzplay.png` | The logo: an R in the W's style (dark card, green stroke). Icons made with `npx tauri icon app/icons/source.png -o app/icons` |
| `ui/src/**`, `ui/*.html`, `app/tauri.conf.json` | "WestPlay" shown to the player is "ReuzPlay"; product name ReuzPlay, version 1.0.0 |
| `ui/src/cabin/shell/reuzplay.css` (+ `.reuz-rail` in `Sidebar.tsx`) | ReuzPlay's look over the CarPlay-like base: squarer panels (`--sidebar-radius` 26 px), the sidebar's green rail, green clock and a bar by the current app, plates under the sidebar buttons, Home's apps on cards, bar-shaped page marks, ReuzPlay green as the accent in Settings |
| `crates/host/src/capture.rs`, `crates/host/src/lib.rs` | `Capture::set_max_fps`: 30 or 60 frames a second in view (`FRAME_RATES`), from the page's `frameRate` message |
| `ui/src/cabin/state/store.ts`, `SettingsApp.tsx`, `strings/*` | Settings › Appearance › Frame Rate (30 / 60, kept, 30 by default), posted to the host as the page connects and as it changes |
| `app/src/update.rs`, `app/tauri.conf.json` | Updates on again, from ReuzPlay's GitHub releases, signed with ReuzPlay's own key |
| `.github/workflows/release.yml`, `tools/release/version.ps1` | Releases: a `v*` tag builds the NSIS installer and publishes it with `latest.json` |
| `crates/host/src/main.rs` | The standalone host builds again (it lacked the Telegram link) |

Tests: UI type check passes; the UI's tests pass but for `connectHost.test.ts`, whose 6 tests fail on this PC's Node 26 for a reason
outside these changes (Node 26 has a `localStorage` global that's undefined without `--localstorage-file`). Host
library tests pass but for `a_game_run_normally_isnt_elevated`, which fails when the tests themselves run elevated.

## Tablets mirror the dashboard's screen (2026-12-21)

The tablet accessory (an iPad, bought in the truck shop under Hanging Items or as a dashboard set of its own) used to
stay blank in a truck whose own screen shows ReuzPlay. Now it shows the same picture as the dashboard's screen
(`crates/plugin/src/screens.rs`, `mirrors_own`): the newest frame is copied into the tablet's texture too, and the
tablet never tells the app its layout, so the page stays laid out for the truck's own screen (both telling it is what
froze the page upstream). In a truck with no screen of ReuzPlay's and in a bus, the tablet works as before. The frame
is laid out for the truck's own screen, so on the tablet it can sit with a margin where that screen shows only part
of it (DAF 2021, Volvo FH).

## Different apps on the cab's screens (2026-12-21)

The cab's Settings › Screens chooses what each tablet shows while the truck's own screen (Monitor 1) shows ReuzPlay:
**Tablet 1**, the hanging one, and **Tablet 2**, the one standing on the dashboard (as a set of its own or on a set's
toy spot), each "Same as Main Screen" (as before, the default) or an app of its own: Maps, Dashboard, Spotify, Music,
YouTube Music, Weather, Calendar. One cab page, one capture: the frame is a part per screen, side by side.

| Where | Change |
|---|---|
| `crates/shared/screen_layouts.txt`, `crates/setup/src/tablet.rs`, `game_mod.rs` | Layout `tablet-2`, last (the other layouts' textures keep their heights): the standing models' glass uses `screen_2.mat` on its texture, the hanging one keeps `screen.mat` on `tablet`'s |
| `crates/shared/src/lib.rs` | `tablet_of`, `is_tablet`, `told_layout` (both tablets told to the app as `tablet`), `MAX_REGIONS` (3), `screen_regions` (a part for each tablet's app, one for the same app on both; none unless the truck's own screen is the main one) and `shown_region`; `HostBlock::tablet_regions`, bridge v31 |
| `crates/plugin/src/frame.rs`, `screens.rs` | Frames 1 to 3 × `FRAME_WIDTH` wide; the truck's own screen copies part 0, a tablet mirroring it the part chosen for it (`[r × W, (r + 1) × W)`), a part the frame doesn't have yet the main one's |
| `crates/host/src/lib.rs`, `webview.rs` | The page's `screens` message → `place_regions`: the stage and the cab's page N parts wide, the capture and the shared texture made anew as wide (a new generation), each tablet's part in the bridge, `screenRegions` back to the page. While the tablets mirror (N = 1) nothing costs more than before |
| `crates/host/src/youtube.rs`, `youtube_music.rs` | `region_of`: a player's picture kept to the part of the page it's in, and placed there |
| `ui/src/cabin/state/regions.ts`, `shell/TabletRegion.tsx`, `tabletRegion.css`, `CabinApp.tsx` | The main shell in the first part; each tablet's app full size in its own (no sidebar), laid out in the tablet's shape (1280 × 898) and squeezed into the page's height as the frame is |
| `ui/src/cabin/state/store.ts`, `apps/settings/*`, `strings/{en_us,ru_ru,index}.ts` | `tablets` kept, posted as `screens` on connect and on change; Settings › Screens. Other languages say it in English (`Strings.screens` optional) |

Limits (v1): the cursor and clicks are the main screen's only, the tablets only show. A player app (Spotify, Music,
YouTube Music) is drawn once: open on the main screen, the tablet showing it says "Open on the main screen". YouTube
Music's music video doesn't show on a tablet (its picture is cut into the main screen's page only). The tablets show
apps of their own only beside a truck's own screen of ReuzPlay's: where a tablet is the main screen (no such screen,
or a bus), both show the main screen's picture. A truck with no tablets still captures the parts chosen (wider
frames for nobody): choose "Same as Main Screen" there.

Checked: `cargo test` of shared (38 pass), plugin (50 pass), setup (87 pass; the same 3 fail as before this change:
`puts_the_frames_rows…`, `names_a_folder_as_windows_does`, `the_coaches_gps_parts_screen…`), host (250 pass; `a_game_run_normally_isnt_elevated` fails
when the tests run elevated, as before), `cargo check --workspace`, `cargo build --release -p westplay-plugin`; UI type check,
528 UI tests pass (the 6 known `connectHost.test.ts` failures on Node 26); the wide page and Settings › Screens in a
browser at 3840 × 793 (`cabin.html?layout=generic&regions=weather,spotify`). Not yet seen in the game.

## Rear camera from the mirrors (2026-12-21)

**Switched off (2026-12-21, `REAR_CAMERA = false` in `game_mod.rs`):** with the camera in the trucks' scripts, the
truck's own mirrors in the cab showed the mirror textures' placeholder ("close" lettering, red and green lines) instead
of the picture, with either set of materials. The scripts are patched as before the camera; the code stays for a
later way that doesn't touch the mirrors' textures.

The coaches of the Coaches DLC show their rear camera on the dashboard's screen as they reverse: in their GPS script a
group with id 910 holding `<img src=/material/environment/mirror/park_1x1_ui.mat>`, which the game shows itself and
the mod already lifts over WestPlay's screen (`lift_parking_camera`). Now every truck's GPS script gets such a group of
its own (`crates/setup/src/game_mod.rs`, `add_rear_camera`, `REAR_CAMERA_VIEWS`), beside the "screen on" group and on the
part the display shows: a black background and the truck's mirrors as the coaches' camera mirrors show them
(`/material/environment/mirror/close_1x2_ui`, `close_s_1x1_ui`, `far_s_1x1_ui`, `far_1x2_ui`): the driver's side on the
left, the passenger's on the right. It goes through the coaches' path whole: lifted over WestPlay's screen, with the
parking mark, so the plugin tells the host and the screen takes no mouse while it shows. Scripts with a camera of their
own (the coaches') stay as they were. Nothing in the plugin or the app changed.

Tried in the game (owner's Scania S, 2026-12-21): the game shows the group in a truck as it reverses and takes it
away 3-4 seconds after driving off forward (its own timing). The first try, with CabinPlay's `*_mirror_reflection`
materials, showed the mirrors under a placeholder's "close" lettering; `park_1x1_ui` and the front mirror showed only
their placeholders (the game doesn't draw them in a truck): the second try uses the coaches' `*_ui` materials, not yet
seen in the game. Checked here: the test `a_trucks_script_gets_the_mirrors_as_its_parking_camera` (run on the
functions alone) and `cargo check` of the setup crate for Windows. The test
`puts_the_frames_rows_on_the_screen_and_the_textures_extra_rows_below_it` fails with or without this change: it
expects `FRAME_HEIGHT` 720, now 1080 (`FRAME_SCALE` 3/2).

## The BMW M3 CS's wide screen (2026-12-22)

Layout `bmw-m3-cs` (index 12, after `tablet-2`): `ui/dashboard/m3cs_gps.sii` of the BMW M3 CS (G80) mod v1.1 by carbon901
& Deppelover. That mod has a place for WestPlay of its own (its `westplay.dds`, 1280 x 724, in the middle of the screen
between black bars), which ReuzPlay doesn't recognise: its textures are 1920 wide (`FRAME_SCALE`). ReuzPlay draws on
the whole screen instead.

- `game_mod.rs`, `ModScreens`: the script is read from the player's installed copy of the mod and patched on their PC;
  no mod, or a script that can't be patched: the layout is left out and the rest is made. The app makes ReuzPlay's mod
  again when that mod is installed, updated or taken out (`mod_screens_current`). The mod's licence forbids sharing its
  files, so a `westplay.scs` made with it installed must not be shared, nor its script put in this repository.
- The glass (its model's `gps.tobj` piece): 34.2 x 12.65 cm along its curve, so the page is 1280 x 474. It sits a little
  turned to its picture, hiding up to 5.3% at the top left and 5.6% at the bottom right: `ScreenProfile.safeTop`
  (`--safe-top`) keeps the sidebar and the screens clear at the top; the bottom's is in the climate bar.

## Telegram notifications

`crates/telegram` (`westplay-telegram`): a Telegram client of the player's own, in Rust (`grammers`, no C++ to build).
The player signs in with their phone number, the code Telegram sends and, if they have one, their cloud password;
after that, each incoming message is shown as a banner on the cab's screen. Only incoming messages are shown, as they
arrive, with their picture and the chat's photo; nothing is sent. A message that comes without its chat's name has it
looked up, in the list of chats if need be (only the names are used). Privacy: show the text or the name only; private chats only unless
groups, channels or bots are switched on. It needs the player's own `api_id` and `api_hash` from my.telegram.org.

Reaching Telegram where it's blocked (`route.rs`): `grammers` connects to a relay of ours on 127.0.0.1 (SOCKS5, a
password made each run, Telegram's addresses only), which takes the first way that answers a real MTProto request:
Windows' system proxy (a VPN app in proxy mode, which plain sockets ignore), Telegram's WebSocket servers
(`kws<N>.web.telegram.org/apiws`, with and without the name in the TLS greeting), the servers' own addresses. No third
party's server. Measured from Russia on 2026-12-22 (home line, zapret running, so not known without it): direct,
nothing; WebSocket, data centres 2 and 4 only (1, 3 and 5 don't connect); the system proxy, all five.
`cargo test -p westplay-telegram routes -- --ignored --nocapture` measures it again; `REUZPLAY_TELEGRAM_NO_PROXY=1` runs
the app as with the VPN off. The WebSocket servers take one packet a message: the relay keeps packets whole.

The cab's Telegram app (`cabin/apps/telegram`, `cabin/state/telegramApp.ts`): the 30 latest chats and a chat's 30 latest
messages, read only when the page asks (`crates/telegram/src/chats.rs`): as it opens, as a message comes in, and each
minute while it's open. Nothing is sent or marked as seen; every chat is listed, whatever the notices are set to, but
"name only" hides the words here too.

The chime (`cabin/state/chime.ts`, `ui/public/sounds/telegram.mp3`): the cab's own page plays it through `cab_sound.js`,
as the players do. The host posts `cabSound` (speakers, head, camera) just before a notice, only with the truck's
electrics on and out of the game's menus; without it the page stays silent.

Where it is wired:
- `crates/telegram/src/incoming.rs`: a message's name, picture and chat photo; the words are told first, the pictures
  after in the same notice again (`more`).
- `crates/telegram/src/link.rs`: `Link`, shared by the app's commands and the host's loop. Keeps `credentials.json`,
  `settings.json` and `session.sqlite` in `<app local data>/telegram/` (the session is the key to the account: never
  share or commit it), starts the service when there are credentials, and turns notices into cab messages.
- `crates/host`: `Config.telegram`; the loop calls `telegram.pump()` and posts each message to the cab's page.
- `app/src/main.rs`: `telegram_*` commands (status, setup, request code, submit code/password, sign out, settings).
- UI: companion Accounts page (`pages/TelegramPanel.tsx`, `companion/telegram.ts`); cab `HostMessage` `telegram`,
  `cabin/state/telegram.ts` and `cabin/shell/TelegramBanner.tsx` (shown 9 to 16 s; animated stickers by `lottie-web`).

Checked (2026-12-22): the crate's tests; the client itself against Telegram without the proxy (a new key made and a
request answered over the WebSocket servers, no account used); the companion page and the banners (words, emoji, a GIF,
an animated sticker) in a browser with made-up messages; the app the same way, and the chime's way through two speakers
with a made-up tone. Not checked: a real account's messages by the new routes, how
the new banner looks on the game's screen. `connectHost.test.ts` fails 6 tests under Node 26 with or without this work
(no `localStorage` there).

## Tuning

If 30 fps feels too choppy on your screen, raise `MAX_FPS` in `crates/host/src/capture.rs`; if you want more savings,
lower it (20 is still fine for a map and a music screen) or lower `IDLE_FPS`.

## Building (Windows 10 or 11, 64-bit)

As in upstream 2.4.1: Rust (edition 2024), Node.js, the Microsoft WebView2 runtime and the Tauri 2 prerequisites.

```powershell
npm install            # the workspace root and ui/
cargo build --release  # or: npm run tauri build, as upstream's package.json defines
```

See `package.json` and `app/tauri.conf.json` for the exact scripts. A build made without upstream's private signing key
produces an installer that works but is unsigned for upstream's updater, which is why updates are off here.
