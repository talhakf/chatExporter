# Chat Exporter

A plugin for [Sunbird](https://github.com/sunbird-tools/sunbird) that saves Discord chats as a web page that looks exactly like Discord. It also writes plain text, JSON and CSV.

It runs on Windows, Linux and macOS, and needs Sunbird 0.8.7 or newer.

## What ends up in the file

- Servers' channels, forums and voice channel chats, direct messages and groups
- Threads, open and archived, each in its own panel beside the chat
- Pictures, videos, sound, voice messages and files, with players that work offline
- Text formatting, code with colours, spoilers, mentions, custom emoji, stickers
- Replies, forwards, reactions, polls, invites, embeds, bot messages with buttons and menus
- Role colours and icons, server tags, name fonts, avatar decorations
- Names and ids: click a name for the person's @handle and user ID, or the info button at the top for the server's and channel's

The page follows Discord's Light, Ash, Dark and Onyx themes, has a search field, and needs no connection once it's saved.

## Install

1. Download `chat-exporter.wasm` from the [latest release](https://github.com/talhakf/chatExporter/releases/latest).
2. In Discord, go to Settings → Sunbird and install it from the file.

## Use

Any of these opens the export window:

- the download button at the top of a chat, or the one next to the message box (the chat in a voice channel only has that one)
- **Export Chat** in a channel's right-click menu
- **Export From Here** in a message's menu, to start at that message
- `/export`

Pick a format and which messages you want, then press **Export**. You can close the window, the export goes on.

A page with its files next to it goes into a new folder in `exports` in Sunbird's folder, and **Show in Folder** takes you there. For everything else you pick the place yourself. A cancelled export leaves what it had written so far, since plugins can't delete files.

### Choices

| | |
|---|---|
| Format | HTML that looks like Discord, text, JSON with Discord's own data, or CSV for spreadsheets |
| Messages | All, the last day, week or month, the newest N, between two dates, or from one message on |
| Pictures, videos and files | Next to the page in a new folder, inside the page as one file, or only linked. Discord's links stop working after about a day. |
| Theme | Light, Ash, Dark or Onyx. The page can switch later. |
| Threads | With or without them |

Settings → Sunbird → Chat Exporter has the rest: the largest file to keep, 12 or 24 hour clock, language (English or German), and hiding either button.

## Good to know

An export holds other people's messages. Ask before you pass one on.

It reads only what your account can see, through Discord's own connection, and nothing leaves your computer.

## Build

You need Rust, `wasm-opt` from [binaryen](https://github.com/WebAssembly/binaryen), and `plugin-pack`:

```sh
cargo install --locked --git https://github.com/sunbird-tools/sunbird --rev 8e0c24c295da665348d41b80b45263229f375b1c plugin-pack
plugin-pack chat-exporter --out dist
```

| Folder | What |
|---|---|
| `chat-exporter/` | The plugin: its window, settings, and reading from Discord |
| `crates/transcript/` | Turns messages into HTML, text, JSON and CSV. No Discord needed. |

`cargo test -p transcript` runs the tests. `cargo run -p transcript --example showcase -- page.html dark en` writes a page with made-up messages of every kind.

A tag such as `v1.0.0` builds everything and puts it on a release.

## License

[GPL-3.0-or-later](LICENSE)
