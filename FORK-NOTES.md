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

## Rear camera from the mirrors (2026-12-21)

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

## Telegram notifications

`crates/telegram` (`westplay-telegram`): a Telegram client of the player's own, in Rust (`grammers`, no C++ to build).
The player signs in with their phone number, the code Telegram sends and, if they have one, their cloud password;
after that, each incoming message is shown as a banner on the cab's screen. Only incoming messages are read, as they
arrive (no history, no contacts, nothing is sent). Privacy: show the text or the name only; private chats only unless
groups, channels or bots are switched on. It needs the player's own `api_id` and `api_hash` from my.telegram.org.

Where it is wired:
- `crates/telegram/src/link.rs`: `Link`, shared by the app's commands and the host's loop. Keeps `credentials.json`,
  `settings.json` and `session.sqlite` in `<app local data>/telegram/` (the session is the key to the account: never
  share or commit it), starts the service when there are credentials, and turns notices into cab messages.
- `crates/host`: `Config.telegram`; the loop calls `telegram.pump()` and posts each message to the cab's page.
- `app/src/main.rs`: `telegram_*` commands (status, setup, request code, submit code/password, sign out, settings).
- UI: companion Accounts page (`pages/TelegramPanel.tsx`, `companion/telegram.ts`); cab `HostMessage` `telegram`,
  `cabin/state/telegram.ts` and `cabin/shell/TelegramBanner.tsx` (shown 6 s).

Checked: the crate builds, 11 tests pass; tsc and 526 UI tests pass; the companion page was walked through in a browser
with the preview's made-up answers; the cab's banner shows and leaves on a made-up host message. Not checked: the host/app
Rust glue (Windows-only, not compiled here), the real sign-in against Telegram, how the banner looks on the game's screen.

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
