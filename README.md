<p align="center">
  <img src="brand/natizap-wordmark.svg" alt="natizap" width="420">
</p>

<p align="center">
  A native desktop WhatsApp client, written in Rust with
  <a href="https://gpui.rs">GPUI</a>, the GPU-accelerated UI framework behind Zed.
</p>

<p align="center">
  <a href="https://github.com/Murilinho145SG/natizap/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/Murilinho145SG/natizap?color=ff7a1a&label=release"></a>
  <a href="LICENSE"><img alt="License: AGPL-3.0-or-later" src="https://img.shields.io/badge/license-AGPL--3.0--or--later-ff7a1a"></a>
  <a href="https://discord.gg/UQyfh4qqHT"><img alt="Join the Discord server" src="https://img.shields.io/badge/chat-Discord-ff7a1a?logo=discord&logoColor=white"></a>
  <img alt="Platforms: Linux, Windows and macOS" src="https://img.shields.io/badge/platforms-Linux%20%7C%20Windows%20%7C%20macOS-1a1d22">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-1a1d22">
</p>

<p align="center">
  <b>49 MB</b> of memory at rest &nbsp;·&nbsp; no browser inside &nbsp;·&nbsp;
  speech, translation and photo search on your own computer
</p>

<p align="center">
  <a href="#what-it-does">Features</a> &nbsp;·&nbsp;
  <a href="#benchmarks">Benchmarks</a> &nbsp;·&nbsp;
  <a href="#installing">Install</a> &nbsp;·&nbsp;
  <a href="#building">Build</a> &nbsp;·&nbsp;
  <a href="#contributing">Contribute</a> &nbsp;·&nbsp;
  <a href="https://discord.gg/UQyfh4qqHT">Discord</a>
</p>

<p align="center">
  <img src="docs/screenshots/hero.png" alt="natizap with a trip group open among four tabs: an album of three beach photos, a voice note drawn as its waveform, a reply quoting the album, and the chat list beside it" width="100%">
</p>

## Why

WhatsApp Web and the official desktop apps are slow, memory-hungry and
unreliable; only the phone apps feel good. On Windows, WhatsApp is now
WebView2, a browser in a window, and on Linux there is no app at all.
natizap gives the desktop what the phone has: instant startup, smooth
scrolling through long chats, little memory, and an interface that never
makes you wait.

It links to your phone as a companion device, exactly like WhatsApp Web, and
speaks the WhatsApp multi-device protocol directly through
[whatsapp-rust](https://github.com/oxidezap/whatsapp-rust). Messages stay
end-to-end encrypted; keys and history live only on your machine.

### At a glance

|                                 | **natizap**                       | WhatsApp for Windows        | WhatsApp Web          |
| ------------------------------- | --------------------------------- | --------------------------- | --------------------- |
| Built with                      | Native Rust, drawn on the GPU     | WebView2 (Chromium)         | A browser tab         |
| Memory at rest                  | **49 MB**                         | about 600 MB¹               | about 800 MB²         |
| Memory scrolling through chats  | **about 120 MB**                  | 1.2 to 2.2 GB¹ ²            | —                     |
| Linux                           | Native app and packages           | None                        | In a browser          |
| Runs on a server, no window     | Yes (`natizap headless`)          | No                          | No                    |
| AI agents (MCP)                 | Yes, once you let them in         | No                          | No                    |
| Themes built in                 | 21, and your own                  | Light and dark              | Light and dark        |
| Source code                     | Open (AGPL-3.0)                   | Closed                      | Closed                |

¹ ² WhatsApp's figures are [Windows Latest's measurements on Windows
11](https://www.windowslatest.com/2026/11/02/i-uninstalled-windows-11s-worst-app-the-2gb-ram-eating-whatsapp-and-the-website-does-the-job-with-less-while-mac-users-still-get-a-native-app/)
(and [their first test](https://www.windowslatest.com/2025/11/22/i-tested-the-new-whatsapp-for-windows-11-a-web-wrapper-and-its-a-performance-nightmare/)),
not ours: a different computer and system, so read them as an order of
magnitude, not a race. natizap's come from the benchmarks below.

## What it does

### Chats and messages

- **Linking** by QR code, with the chat list and history synced from the phone
  and cached locally, so it opens instantly, even offline.
- **Several accounts at once**, all connected and notifying; the rail
  shows the others with their unread chats.
- **Chat list**: search by name or number and through every chat's messages,
  unread and group filters, archived chats, pins, mutes, unread counts and
  verified business seals. A right click archives, mutes, pins, marks read,
  blocks, clears or deletes a chat without opening it.
- **Groups**: create one (Ctrl+Shift+N) and, as an admin, run it from its
  profile: name, description, picture, members and admins, who may send and
  edit, the invite link and join requests.
- **Conversations**: WhatsApp formatting, clickable links, email addresses,
  phone numbers and Brazilian tax IDs, code blocks with syntax colors,
  replies that jump to the quoted message, reactions, forwarding, starring,
  pinning and deleting, text selection and search through the whole chat.
- **Panes, tabs and spaces**, as an editor keeps files: split the chat area
  into as many panes as fit (Ctrl+\\, or drag a chat from the list onto an
  edge), each holding its chats as tabs. A chat picked in the list shows in
  a passing tab the next one takes over, until you send a message there or
  double click it; a middle click or Ctrl+T opens one in a tab of its own,
  and Ctrl+click in a pane beside. Spaces hold whole arrangements of
  panes, one shown at a time (Ctrl+Shift+T). Panes, tabs and spaces come
  back as you left them.
- **A window that fits**: drag the side column, the profile and the gaps
  between panes to the sizes you like; narrower windows fold the chat list
  to its pictures and then into a drawer.
- **Mentions**: typing `@` in a group lists its members; mentions open the
  person's profile.
- **Catch up**: a chat with many unread messages sums up what you missed
  (who wrote most, what it was about, what involves you, what stood out and
  what was shared), read by simple rules on your computer, with no language
  model (Ctrl+Shift+U).
- **Reminders**: any message can come back in an hour, tonight or tomorrow
  morning, with a notification, even in a muted chat.
- **Export**: a chat written as a page in the theme's colours with its media,
  and as the text file WhatsApp's own export makes.

<p align="center">
  <img src="docs/screenshots/panes.png" alt="Two panes side by side: the trip group, with tabs for two more chats, showing a PDF's first page and a link's card, and a chat with Ana where lunch was agreed, offering to add it to the calendar" width="100%">
  <br><sub>Two chats side by side, each pane with its own tabs; the chat list steps aside when the window is too narrow for both.</sub>
</p>

<p align="center">
  <img src="docs/screenshots/catch-up.png" alt="The catch-up card over a book club chat: who wrote most, what it was about, a question for you and the messages that stood out" width="88%">
  <br><sub>Thirty unread messages, summed up on your computer by simple rules.</sub>
</p>

### Media

- Photos filling their bubble to the rim, with a full-size viewer, and
  albums laid out as a mosaic; videos and GIFs in a built-in player; voice
  notes drawn as their waveform, played and sought along it, at three
  speeds; stickers, shared contacts and polls tallied as votes arrive.
- **Documents** as cards showing their first page, drawn on your computer
  when the sender's phone sent none (PDFs and pictures), and **links** as
  cards with their title, description and picture.
- **Video notes** played in their circle, and recorded from the camera.
- **GIFs** playing in the chat, and a GIF tab beside the emoji listing every
  GIF sent and received, favorites first, found by caption or sender.
  Nothing is looked up online.
- **Places** shown on an OpenStreetMap map, kept on disk once seen.
- **Stickers**: favorites synced with the phone, sent from the emoji tray
  with the sound they have;
  animated ones play, Lottie included, and so do those with a sound.
- **Sending**: text, voice notes, video notes, contacts, polls, and up to 30
  files, photos and documents dropped, pasted or picked, previewed first with
  captions. A photo can be cropped, turned, drawn and written on, or have parts
  hidden before it goes.
- **View once**: a photo or video sent to be opened only once. WhatsApp gives
  linked devices only the notice of the ones you receive, so those open on
  the phone.
- **Status**: everyone's updates of the last day, played in a viewer, replied
  to, and your own posted, text or media.

<p align="center">
  <img src="docs/screenshots/map-and-poll.png" alt="A shared place drawn on an OpenStreetMap map, and a poll with its votes" width="56%">
  <br><sub>A shared place on its map, and a poll tallied as votes arrive.</sub>
</p>

### Calls

- **Voice and video calls**, one to one, placed from a chat and answered from
  a card that rings, kept in a bar across the window while you keep
  chatting: docked over the chat, filling its area, floating, in a window of
  their own or full screen. Video tiles can be focused, dragged to any corner
  or set side by side; echo is cancelled.
- **Screen sharing** in any call, with or without a camera.
- **Live captions**: what the other end says written under the call as they
  speak, and translated if you ask, on your computer (Ctrl+Shift+L).
- **Call history**, each call a way back to its chat.

### On your own computer

Nothing in this list leaves your machine. Each model is downloaded once,
when you agree.

- **Voice notes transcribed**, **dictation** into the composer, the words
  appearing as you speak, and **captions in calls** (whisper.cpp).
- **Messages and captions translated** into your language (OPUS-MT, run on
  the CPU).
- **Photos found by the text in them**, through the message search (ocrs).
- **Spelling** checked as you type, in Portuguese and English at once.
- **Calendar**: when a plan is agreed in a chat ("amanhã às 15h reunião?",
  "bora"), natizap offers to add it, read by rules in Portuguese and English.
  Nothing is added until you say so.

<p align="center">
  <img src="docs/screenshots/calendar.png" alt="The calendar beside a chat where lunch on Saturday was agreed, offering to add it" width="100%">
  <br><sub>Lunch agreed in a chat; natizap offers to add it and waits for you to say so.</sub>
</p>

### Privacy

- **App lock**: a password before natizap opens, again after you have been
  away (or Ctrl+Alt+L), and **locked chats** kept in a folder of their own,
  out of search and notifications.
- **Do Not Disturb**, by hand or on a weekly schedule, with the chats you let
  through still ringing (Ctrl+Alt+D).
- **Encrypted backups** of the local data, daily, weekly or when asked, sealed
  with a key only you keep. WhatsApp sends a linked device its history only
  once, so this is the copy that cannot be synced again.

### Everywhere else

- **Notifications** while natizap is in the background, with **Reply** and
  **Mark as read**; a reply opens a small window in the screen's corner, as
  answering from the phone's notification does. **Alert words** you choose
  notify even in muted and archived chats.
- **Themes**: natizap's own Graphite and ports of well-known palettes
  (Catppuccin, Dracula, GitHub, Nord, …), plus your own, with the app icon
  following the theme. The rail, the chat list, the header and the composer
  float as glass, thinner, thicker or opaque as you like, and motion can be
  turned off.
- **Tray**: closing the window keeps natizap running, connected and notifying,
  even on a desktop with no tray, such as plain GNOME: opening natizap again
  brings the window back, and Ctrl+Q quits.
- **Channels** and **communities**: follow, read and react; open or join a
  community's groups.
- **Keyboard first**: Ctrl+K to switch chats, Ctrl+Shift+P for every command,
  Ctrl+/ for the shortcuts.
- **AI agents** over MCP (`natizap mcp`): they list chats, read, search and
  send, once you let them in, and the chats they work in say so.
- **Headless**: `natizap headless` runs on a server with no window, linked,
  synced, serving agents and updating itself.
- **Languages**: English and Brazilian Portuguese.

<p align="center">
  <img src="docs/screenshots/themes.png" alt="The same chat in Catppuccin Latte, Nord, Rosé Pine and Gruvbox Dark" width="100%">
  <br><sub>Catppuccin Latte, Nord, Rosé Pine and Gruvbox Dark, four of the themes built in.</sub>
</p>

<p align="center">
  <img src="docs/screenshots/command-palette.png" alt="The command palette, listing commands with their shortcuts" width="100%">
  <br><sub>Every command a keystroke away (Ctrl+Shift+P).</sub>
</p>

<sub>The screenshots use made-up chats, names, numbers and files. Their photos are
CC0, from Wikimedia Commons; the map is © OpenStreetMap contributors.</sub>

## Benchmarks

Measured on natizap 0.8.0, a release build, on Ubuntu (Wayland) with an
AMD Ryzen 9 7950X and an NVIDIA GTX 1050 Ti, with a real account's local
data: 128 chats and about 19,000 messages.

| What                                             | natizap 0.8.0 |
| ------------------------------------------------ | ------------- |
| Memory of its own at rest (what System Monitor shows) | **49 MB**     |
| Memory after opening chats full of photos and statuses | **about 120 MB** |
| Resident set at rest, shared libraries and GPU driver included | 219 MB |
| CPU at rest, a minute after opening              | 0.5 %         |
| Download (installer or package)                  | 30 to 50 MB   |

"Memory of its own" is the private memory, what the system would get
back if natizap quit, and what Task Manager and System Monitor show. The
resident set also counts the program's own code and the graphics
driver's libraries, shared with every other app and dropped by the
system when it needs the room.

0.8.0 halved what 0.7.0 used. In the same session, opening chats full
of photos and the status viewer:

| Resident set              | Start  | After the session |
| ------------------------- | ------ | ----------------- |
| natizap 0.7.0             | 273 MB | 668 MB            |
| natizap 0.8.0             | 239 MB | 336 MB            |

The gains come from decoding each picture at the size it is drawn and
letting it go once off screen, jemalloc in place of glibc's allocator,
spelling dictionaries read only once you type, and phone numbers
written without libphonenumber's 15 MB of metadata.

## Not yet

Group calls are on the roadmap: natizap targets full parity with the phone
apps. Sharing your own location is left out on purpose: a computer has no
reliable way to tell where it is.

## Caveat

natizap is an unofficial client built on a reverse-engineered protocol. It is
not affiliated with WhatsApp or Meta. WhatsApp may change the protocol at any
time or restrict accounts that use unofficial clients: use it at your own
risk.

## Installing

Every [release](https://github.com/Murilinho145SG/natizap/releases) has
builds for x86-64 (Intel and AMD) and ARM64 (Apple Silicon on a Mac):

| System                      | x86-64                                   | ARM64                                     |
| --------------------------- | ---------------------------------------- | ----------------------------------------- |
| Debian, Ubuntu, Mint        | `natizap_<version>-1_amd64.deb`          | `natizap_<version>-1_arm64.deb`           |
| Fedora, openSUSE, RHEL      | `natizap-<version>-1.x86_64.rpm`         | `natizap-<version>-1.aarch64.rpm`         |
| Arch, Manjaro               | `natizap-<version>-1-x86_64.pkg.tar.zst` | `natizap-<version>-1-aarch64.pkg.tar.zst` |
| Any Linux                   | `natizap-<version>-x86_64.AppImage`      | `natizap-<version>-aarch64.AppImage`      |
| Any Linux, unpacked by hand | `natizap-<version>-x86_64-linux.tar.gz`  | `natizap-<version>-aarch64-linux.tar.gz`  |
| Windows 10 and 11           | `natizap-<version>-x86_64-setup.exe`     | `natizap-<version>-arm64-setup.exe`       |
| Windows, without installing | `natizap-<version>-x86_64-windows.zip`   | `natizap-<version>-arm64-windows.zip`     |
| macOS 11 and later          | `natizap-<version>-x86_64-macos.dmg`     | `natizap-<version>-aarch64-macos.dmg`     |

On a Mac, open the `.dmg` and drag natizap onto Applications. natizap is
not signed with an Apple Developer ID yet, so the first time you open it
macOS refuses: go to System Settings → Privacy & Security and choose
**Open Anyway**. It opens normally from then on.

natizap keeps itself up to date: when a new release is out it downloads it
in the background, checks it against the release's `SHA256SUMS`, and offers
to restart into it from the title bar. Packages are installed through your
package manager (it asks for your password); the AppImage and the Windows
installer update in place, and so does the Linux archive. The zip and the
Mac app only tell you a release is out.

The `SHA256SUMS` must carry natizap's signature, made with a key that
never leaves the maintainer's computer: a release changed by anyone else,
even on GitHub, is never offered. To check a download by hand, with
[minisign](https://jedisct1.github.io/minisign/):

```sh
minisign -Vm SHA256SUMS -P RWRetq4r6a9u/eKhNjbqbLg8+pvrBWpHhPXgjRNlu6hhgg/0QRDdi3Ct
sha256sum --check --ignore-missing SHA256SUMS
```

### On a server, without a window

`natizap headless` runs natizap with no window and no desktop: it stays
linked to your phone, keeps your chats and messages synced locally, and
serves AI agents over MCP. It installs updates itself, then quits for its
service to start the new version. On Ubuntu or Debian, as the user it
should run as:

```sh
curl -fsSL https://raw.githubusercontent.com/Murilinho145SG/natizap/main/packaging/linux/install-headless.sh | sh
```

The script unpacks the newest Linux archive into `~/.local/lib/natizap`
and starts it as a systemd user service that runs from boot. Link it by
scanning the QR code it prints in its log:

```sh
journalctl --user -u natizap -f -o cat
```

Agents stay out until you let them in, which on a server means writing
`agents=on` to `~/.local/share/natizap/mcp.conf` and restarting the
service (`systemctl --user restart natizap`). To let them send files too, add
`files=` with the folder they may send from. An agent on another machine
reaches it through ssh: `ssh you@server ~/.local/lib/natizap/natizap mcp`.

## Building

natizap builds FFmpeg from source and links it statically, which needs `nasm`
and `libclang`, plus the usual GPUI dependencies. On Linux, sharing the screen
in a call reads it through PipeWire, which needs its development files. On
Debian or Ubuntu:

```sh
sudo apt install nasm libclang-dev libpipewire-0.3-dev
cargo run --release
```

On a Mac, Xcode brings `libclang` and the Metal compiler GPUI needs;
`brew install nasm` adds the rest.

If `LIBCLANG_PATH` points at a cross-compiling clang (embedded toolchains often
export one), FFmpeg's bindings are generated for the wrong target and the
build fails with a pointer-size assertion. Unset it, or point it at the system
clang, for example `LIBCLANG_PATH=/usr/lib/llvm-21/lib cargo build`.

Before sending a change, all of these must pass with no warnings:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## How it is organized

Every feature is its own crate under `crates/` (`natizap-chats`,
`natizap-messages`, `natizap-contacts`, …), shared code lives in a few small
crates (`natizap-protocol`, `natizap-ui`, `natizap-playback`, …), and the
`natizap` binary only wires them together. [AGENTS.md](AGENTS.md) explains the
architecture and the rules every change follows.

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) before
opening a pull request, and follow the [Code of Conduct](CODE_OF_CONDUCT.md).
Questions, ideas and help with natizap are on
[Discord](https://discord.gg/UQyfh4qqHT), in English and Portuguese.

## License

Copyright (C) 2026-2027 Murillo Deolino

natizap is free software under the
[GNU Affero General Public License v3.0 or later](LICENSE).
Contributions are accepted under the [Contributor License Agreement](CLA.md);
see [CONTRIBUTING.md](CONTRIBUTING.md#contributor-license-agreement).
A fork keeps the copyright and license notices, in [NOTICE](NOTICE) and on the
settings' About page, and says what it changed and when.

It bundles third-party work under its own licenses: FFmpeg (LGPL-2.1-or-later,
built from source and linked statically), and the Figtree, Bricolage Grotesque,
JetBrains Mono and Noto Color Emoji fonts (SIL Open Font License 1.1).
