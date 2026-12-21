# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0] - 2026-12-21

### Added

- **Server country** from an offline GeoIP table compiled into the executable (DB-IP IP to
  Country Lite, CC BY 4.0). Shown in the details panel and in `--list` / `--probe` output.
  A monthly workflow opens a pull request with fresh data. ([#10])
- **Country flags** in a new server list column (hover for the country name, click the globe
  header to sort by country), in the details panel, and a **Country** multi-select in
  *Change filters* listing the countries in the current list with server counts. ([#10])

## [0.2.0] - 2026-12-21

### Added

- **Game mode filter** in *Change filters*: a multi-select of 18 modes (Deathmatch, KZ, Surf,
  Bhop, Retakes, Zombie, Jailbreak, …). The mode is inferred from the map prefix, server tags and
  whole words in the server name. A server is shown when it matches any selected mode. The
  selection is saved with the config and listed in the filter summary. ([#8])
- **Classic VGUI layout**: folder tabs joined to the list frame, dense rows, bevelled column
  headers with sort arrows, painted lock and VAC shield icons, and themed scrollbars in the server
  list and details panel. ([#7])
- Tag filter with include/exclude modes and an "Add common tags…" menu. ([#7])
- Latency presets, an Anti-cheat filter, and "Not bots only" / "Answers queries" checkboxes. ([#7])
- **Quick refresh** re-queries the servers already in the list without fetching a new list. ([#7])
- **Refresh all** turns into **Stop refresh** while a refresh is running. ([#7])
- Filter summary in the bottom row and refresh progress in the status bar. ([#7])

### Changed

- Players are shown as `16 / 17`, and the Ping column is renamed to Latency. ([#7])
- The column header stays visible when the list is empty. ([#7])

### Fixed

- Missing glyphs (shown as empty boxes) in server names and on the details panel's close button.
  Box drawing, block and arrow characters now use the bundled Hack font, and system fonts are
  loaded as fallbacks for CJK, Thai, Arabic, Hebrew and dingbats. ([#6])
- A long server name no longer pushes the details panel's close button out of view. ([#6])
- Opening the details panel no longer clips the Map, Latency and Tags columns; the table scrolls
  horizontally when the window is too narrow. ([#6])
- Toasts no longer cover the Refresh and Connect buttons. ([#6])

## [0.1.0] - 2026-12-16

Initial release: a fast, portable CS2 community server browser with real client-side ping.

[Unreleased]: https://github.com/djuricmarko/cs2-browser/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/djuricmarko/cs2-browser/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/djuricmarko/cs2-browser/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/djuricmarko/cs2-browser/releases/tag/v0.1.0
[#6]: https://github.com/djuricmarko/cs2-browser/pull/6
[#7]: https://github.com/djuricmarko/cs2-browser/pull/7
[#8]: https://github.com/djuricmarko/cs2-browser/pull/8
[#10]: https://github.com/djuricmarko/cs2-browser/pull/10
