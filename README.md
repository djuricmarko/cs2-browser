<div align="center">

# CS2 Browser

**A fast, portable Counter-Strike 2 community server browser with real client-side ping.**

Written in Rust. One executable. Nothing to install.

[![CI](https://github.com/djuricmarko/cs2-browser/actions/workflows/ci.yml/badge.svg)](https://github.com/djuricmarko/cs2-browser/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/djuricmarko/cs2-browser?include_prereleases&sort=semver)](https://github.com/djuricmarko/cs2-browser/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Rust](https://img.shields.io/badge/rust-1.92%2B-orange.svg)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-lightgrey.svg)

[Features](#features) •
[Download](#download) •
[Getting started](#getting-started) •
[Building](#building-from-source) •
[How it works](#how-it-works) •
[FAQ](#faq)

</div>

<p align="center">
  <img src="docs/screenshot.png" alt="CS2 Browser showing the server list with live ping" width="900">
</p>

---

Website-based server lists can't measure *your* ping: browsers cannot send the UDP
packets game servers answer to. CS2 Browser runs on your machine and queries every
server directly, so the latency you see is the latency you get. The interface is a
tribute to the classic Steam-era server browser: olive panels, dense lists, and
**Refresh all / Connect** at the bottom.

## Features

- 🌍 **Every CS2 community server** from the Steam master list (Valve matchmaking servers are hidden, since they can't be joined by IP).
- 📶 **Real ping** measured from your PC with the Source A2S protocol, hundreds of servers in parallel.
- 🔎 **Filters**: map, game mode (detected from map, tags and server name), country, tags, max ping, not full, has players, no bots-only, no password, VAC, hide unresponsive.
- ↕️ **Sortable columns** and a virtualized table that stays smooth with 10,000+ rows.
- 🏳️ **Country flags** from an offline GeoIP table built into the executable (no lookups over the network), with a sortable column and a country filter.
- 👥 **Server details**: live player list (score, time played) and server rules.
- ⭐ **Favorites and history**, kept locally.
- 🔔 **Slot alerts**: watch a full server and get a desktop notification the moment a slot opens.
- 🔄 **Auto refresh** of visible servers and favorites.
- 🚀 **One-click connect** through `steam://connect`, with password prompt and a console-command fallback.
- 📦 **Portable**: a single executable for Windows and Linux; settings live next to it.

## Download

Grab the latest build from the [**Releases**](https://github.com/djuricmarko/cs2-browser/releases) page:

| Platform | File |
|---|---|
| Windows 10/11 (x64) | `cs2-browser-windows-x86_64.zip` |
| Linux (x64) | `cs2-browser-linux-x86_64.tar.gz` |

Unpack it anywhere and run `cs2-browser` (`cs2-browser.exe` on Windows). There is no installer.

## Getting started

The server list comes from the Steam Web API, which needs a free personal key.

1. Open <https://steamcommunity.com/dev/apikey> and sign in.
2. Enter any domain name (for example `localhost`) and copy the key.
3. Start CS2 Browser, paste the key and click **Check and save**.

The list loads and pings start filling in right away. Double-click a server, or select it and
press **Connect**, to join through Steam.

> [!NOTE]
> Your key never leaves your computer except in requests to `api.steampowered.com`.
> It is stored as plain text in `config.toml`.

### Tips

- **Right-click** a server to favorite it, copy its address, or watch it for a free slot.
- **Change filters** opens the filter area under the list.
- Watched servers show 🔔 in the list. Set *Minimum free slots* in the details panel if the server keeps reserved slots.

## Building from source

You need [Rust](https://rustup.rs) 1.92 or newer.

```sh
git clone https://github.com/djuricmarko/cs2-browser.git
cd cs2-browser
cargo run --release
```

The release binary ends up in `target/release/`. TLS uses rustls, so it does not depend on OpenSSL.

### Command line

There are also a few commands for debugging, without the GUI:

```sh
# Number of servers and the first 20 (key from config.toml or CS2B_API_KEY)
CS2B_API_KEY=your_key cs2-browser --list

# A2S info, players and rules of a single server
cs2-browser --probe 203.0.113.10:27015
```

## Configuration

Data is stored next to the executable when that folder is writable, otherwise in the user config
folder (`~/.config/cs2-browser` on Linux, `%APPDATA%\cs2-browser` on Windows).
Set `CS2B_DATA_DIR` to use any other folder.

| File | Contents |
|---|---|
| `config.toml` | API key, refresh intervals, query settings, filters and sorting |
| `favorites.json` | Favorite servers and slot-alert settings |
| `history.json` | The last 200 servers you connected to |

All settings can be changed from **Settings** in the app:

| Setting | Default | Description |
|---|---|---|
| `auto_refresh` | `true` | Periodically re-query visible servers and favorites |
| `refresh_secs` | `30` | Auto-refresh interval |
| `watch_secs` | `10` | How often watched servers are checked for a free slot |
| `concurrency` | `200` | Parallel UDP queries; lower it if your router drops packets |
| `timeout_ms` | `1500` | Time to wait for a server's answer (one retry) |
| `desktop_notifications` | `true` | Show OS notifications for slot alerts |

## How it works

```mermaid
flowchart LR
    UI["UI thread<br/>(egui)"] -- Command --> W["Worker<br/>(tokio runtime)"]
    W -- UiEvent --> UI
    W -- HTTPS --> API["Steam Web API<br/>GetServerList"]
    W -- "UDP A2S_INFO / PLAYER / RULES" --> GS[("Game servers")]
```

1. **Server list**: `IGameServersService/GetServerList` with `\appid\730\dedicated\1`. If Steam
   caps the answer, the list is fetched again per region and merged.
2. **Queries**: a small async A2S implementation, including the challenge handshake and split
   packets, runs up to `concurrency` queries at once. Rows on screen and favorites go first.
   Ping is the round-trip time of the final `A2S_INFO` request.
3. **UI**: an immediate-mode [egui](https://github.com/emilk/egui) interface on its own thread.
   Network work never blocks it.

```
src/
├── a2s/          # A2S protocol: packet encoding/parsing (pure) and UDP transport
├── steam/api.rs  # Steam Web API client
├── scheduler.rs  # Bounded-concurrency query batches with cancellation
├── watcher.rs    # Full → free slot detection with cooldown
├── worker.rs     # Background runtime: commands in, events out
├── filters.rs    # Filtering and sorting
├── geoip/        # Offline IPv4 → country lookup (embedded DB-IP table)
├── storage.rs    # Portable config, favorites and history (atomic writes)
├── app.rs        # Application state
└── ui/           # Classic-style theme, table, details, filters, dialogs
```

## FAQ

<details>
<summary><b>Why do I need my own Steam API key?</b></summary>

Steam only serves the server list through the Web API, and a key embedded in a public app would
be extracted and abused. A personal key is free and takes a minute to create.
</details>

<details>
<summary><b>Some servers show "—" instead of a ping.</b></summary>

They didn't answer the A2S query in time. The server may be offline, behind a firewall that drops
queries, or your network may be dropping packets. Lower **Parallel queries** or raise **Query timeout** in Settings.
</details>

<details>
<summary><b>Where are Valve's official servers?</b></summary>

They are hidden on purpose. Valve's matchmaking servers are reached through Steam Datagram Relay and
cannot be joined by IP.
</details>

<details>
<summary><b>No desktop notification on Linux?</b></summary>

Desktop notifications need a notification daemon (standard on KDE and GNOME). The in-app alert with
a **Connect** button is always shown.
</details>

<details>
<summary><b>"Rules" is empty for most servers.</b></summary>

Many CS2 servers don't answer `A2S_RULES` at all. That's normal.
</details>

## Roadmap

- [x] Country flags (offline GeoIP)
- [ ] Application icon
- [ ] macOS build
- [ ] Server-side filters (map, tags) to shrink the initial download

## Contributing

Contributions are welcome! Please read the [contributing guide](CONTRIBUTING.md) and the
[code of conduct](CODE_OF_CONDUCT.md) before opening an issue or a pull request.
Security issues should be reported privately, as described in [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE)

The embedded country data is
[IP geolocation by DB-IP](https://db-ip.com) (IP to Country Lite), licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). It is regenerated monthly with
`tools/geoip-gen`. Flag images come from [flag-icons](https://github.com/lipis/flag-icons)
(MIT), rasterized with `tools/flags-gen`.

---

<sub>CS2 Browser is not affiliated with or endorsed by Valve Corporation. Counter-Strike and Steam are trademarks of Valve Corporation.</sub>
