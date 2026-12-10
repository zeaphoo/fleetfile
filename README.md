<div align="center">

<img src="app/icons/128x128.png" width="96" alt="FleetFile logo" />

# FleetFile

**A local-first file manager that keeps up with your disk.**
Rust core · React UI · Tauri desktop shell · one binary, no external tools.

[English](README.md) | [中文](README.zh-CN.md)

![License](https://img.shields.io/badge/license-MIT-blue.svg)
![Version](https://img.shields.io/badge/version-0.1.0-orange.svg)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Web-informational)
![Mobile](https://img.shields.io/badge/mobile-planned-lightgrey)
![Core](https://img.shields.io/badge/core-Rust-dea584?logo=rust&logoColor=white)
![UI](https://img.shields.io/badge/UI-React%2019-61dafb?logo=react&logoColor=white)

</div>

---

FleetFile is an open-source file manager built around three ideas:

| | |
|---|---|
| **Cross-platform by architecture** | One Rust server + one web UI. The same code runs in a native desktop window today and in any browser; mobile targets are on the roadmap. |
| **Fast on big folders** | All filesystem work happens in Rust — chunked streaming I/O, background task pools, progress pushed over WebSocket instead of polled. No Electron, no Node in the hot path. |
| **Multi-functional by default** | Browse, preview, edit, compress, extract, hash, compare, dedupe and a terminal ship in the same app, with zero plugins and zero external binaries. |

## Why it feels fast

* **Rust does the work.** `fleetfile-core` performs directory listing, copy/move, compression, hashing and thumbnailing in-process; the axum server only routes and streams.
* **Nothing blocks the UI.** Every blocking filesystem call runs on a `spawn_blocking` worker, so large copies, archive extraction and recursive searches never freeze a window.
* **Streaming, not buffering.** Copies move 1 MiB chunks, hashes and archive entries stream entry-by-entry — memory stays flat whether the file is 1 MB or 100 GB.
* **Progress without polling.** Operations emit progress over a single WebSocket event stream, cancelable mid-flight (`Cancel { op }`) and resumable per batch.
* **No subprocess tax.** zip, tar, gz/xz, 7z and rar are handled by pure-Rust codecs. You don't need `7z`, `unrar` or `tar` installed, and there is no process spawn per archive.
* **Cheap previews.** Thumbnails are generated in the server with a dimension guard (pathological images are rejected before decode), syntax highlighting loads lazily in the UI, and Office/PDF text is extracted instead of rendering a full document engine.
* **Large directory handling.** Server-side recursive search with a depth cap and result limit, instant client-side filtering, and per-directory view state — 100k entries stay navigable.

## Features

### Browse

- Seven view modes: **grid, list (grouped by date), gallery, column, details, tree, content**
- **Tabs** and **split panes**, session persisted across launches
- Editable path bar with breadcrumbs, keyboard navigation, type-ahead filter
- **Command palette** (`Ctrl/Cmd + K`)
- Favorites, recent locations, mounted drives and user directories
- Live refresh through filesystem watchers (`notify`) with change highlighting
- Select-all / invert / pattern-based **advanced selection**

### Preview

- Images, video and audio players inline
- Text and **code preview with syntax highlighting** (highlight.js, lazy-loaded)
- **PDF** preview and **Office** text extraction (`.docx`, `.odt`, `.xlsx`, `.ods`)
- **Quick Look** style overlay on `Space`
- Thumbnail caching for the grid, gallery and details views

### Create & edit

- New file / new folder from **user-defined templates**
- Text write API with read-only-safe guards — create, patch and save text files without leaving the app
- Bulk operations with conflict resolution dialogs (skip / overwrite / rename)
- Undo / redo for file operations

### Operate

- Copy, move, rename, delete to **trash**, restore and purge from the built-in trash page
- Drag & drop, OS clipboard interop (files work with Finder/Explorer/Nautilus)
- **Bulk rename** with patterns and preview
- **Hash** files (SHA-256 / SHA-1 / MD5, streamed) and verify copies
- **Duplicate finder** and **folder comparison** (content-based, not timestamp-based)
- Properties dialog, permissions and size summaries

### Compress & extract

- Create and extract **zip, tar, tar.gz, tar.xz, tar.bz2, 7z and rar** entirely in-process
- Live progress bar with cancel, archive-info inspection before extraction
- Selective extraction and conflict handling for existing files

### Developer tools

- **Built-in terminal** (real PTY over WebSocket) in a dockable panel
- Syntax-aware previews for 40+ languages
- Web UI doubles as a local API client: every action is a documented HTTP endpoint

### System

- Light / dark themes, `en` and `zh` locales
- Settings page, per-directory view preferences, folder color tags
- Single instance, and closing the window quits — with a native confirmation when a terminal session or a file operation is still running
- **Watchdog** that reloads the window if the renderer stalls, and a health check before the window ever loads
- Zero telemetry, no account, fully offline — local-first and self-contained

## Roadmap

| Item | Status |
|---|---|
| **Sharing** — share links, LAN/QR hand-off to other devices, expiring tickets | 🔜 planned |
| **Mobile** — Android / iOS builds from the same server + UI (Tauri 2 mobile targets) | 🔜 planned |
| In-app code editor with save/format | 🔜 planned |
| Git integration (status, diff, stage) | 🔜 planned |
| Extension system and themes SDK | 🔜 planned |
| Cloud drives and remote browsing (SFTP, S3) | 💡 exploring |

The architecture is deliberately mobile-ready: the UI talks to a plain HTTP/WebSocket API, so a mobile shell only needs to ship the same `fleetfile` binary.

## Install

Prebuilt installers are published on the [Releases](https://github.com/zeaphoo/fleetfile/releases) page. Each package bundles the shell, the `fleetfile` server and the web UI — no Rust, Node.js or build step needed.

| Platform | Package |
|---|---|
| Windows | NSIS `.exe`, `.msi` |
| macOS | `.dmg` (signed and notarized when secrets are configured) |
| Linux | `.deb`, `.rpm`, `.AppImage` |
| Anywhere | Run the server and open the UI in any browser |

> **Security model.** The server binds `127.0.0.1` by default and expects you to be the only user. Do not expose the port to an untrusted network.

## Run from source

Requirements: Rust (stable), Node.js 20+, pnpm, and the usual Tauri 2 system dependencies.

```bash
# 1. server only, serving a prebuilt UI: http://127.0.0.1:3380
cargo run -p fleetfile

# 2. UI hot reload: http://127.0.0.1:3381 (proxies /api to 3380)
cd web && pnpm install && pnpm dev

# 3. desktop shell (build the UI first)
pnpm build:web
cd app && cargo tauri dev
```

Root `package.json` scripts:

```bash
pnpm dev:server     # cargo run -p fleetfile
pnpm dev:web        # vite dev server
pnpm dev:app        # tauri dev
pnpm build:web      # web/dist
pnpm build:server   # target/release/fleetfile
pnpm package        # current-platform installer
pnpm package:linux  # deb + rpm + AppImage
pnpm package:mac    # .app + dmg (+ notarization)
pnpm package:windows # NSIS + MSI
pnpm check:version  # version consistency across crates/shell/UI
```

### Server CLI

```text
fleetfile [--hostname 127.0.0.1] [--port 3380] [--web-dir web/dist]
          [--data-dir ~/.fleetfile] [--exit-on-stdin-eof] [-h] [-V]
```

Lines on stdout prefixed with `fleetfile: ` are lifecycle events consumed by the desktop shell; everything else goes to the log. `/api/health` reports `{"name":"fleetfile",...}` and `/api/desktop/alive` is the renderer heartbeat.

## Architecture

```text
crates/core/     pure filesystem logic: ops, compress, extract (zip/tar/7z/rar),
                 hash, thumbnails, compare, duplicates, trash, office text
crates/server/   fleetfile: axum HTTP API + WebSocket events + static UI + PTY
web/             React 19 + Vite + Tailwind 4 + shadcn/radix UI, i18n (en/zh)
app/             Tauri 2 desktop shell: spawns, supervises and restarts fleetfile
xapp/            legacy Electron shell, kept for reference only
scripts/         version checks and per-platform packaging
packaging/       artifact manifest, environment variables, signing notes
```

The desktop shell holds **no filesystem privileges**: it starts the server, waits for `/api/health` to confirm the port belongs to FleetFile, then loads `http://127.0.0.1:<port>/` in the system webview. Restarts use backoff, child process trees are cleaned up on quit, and logs rotate at 5 MB.

It is a foreground app: closing the main window quits. Before quitting it asks `/api/desktop/running` and, when a terminal session or a file operation (copy/move/compress/extract/hash/compare/duplicates) is still in flight, shows a native confirmation whose language follows the one picked in the UI. The watchdog rebuilds the window with `destroy()`, so a stalled renderer is never mistaken for a user quit.

## Development

```bash
cargo fmt --all --check
cargo test --workspace
cd web && pnpm build
./scripts/check-desktop-version.sh
```

CI (`.github/workflows/ci.yml`) runs formatting, workspace builds, unit tests, the UI build and script/version checks on every push. `.github/workflows/release.yml` builds the three-platform matrix and publishes a GitHub Release on `v*` tags.

## Contributing

Issues and pull requests are welcome. Please keep commits scoped, run the checks above, and follow the `Conventional Commits` style used in the history (`feat:`, `fix:`, `style:`, `docs:`). Feature proposals that fit the roadmap pillars — speed, cross-platform, built-in tools — are especially welcome.

## License

MIT — see [LICENSE](LICENSE).
