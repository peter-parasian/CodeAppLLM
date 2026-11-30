# AppParsing

**A lightweight, high-performance desktop utility built with Tauri v2, Rust, and TypeScript that aggregates project directories and source files into structured, LLM-ready context on your clipboard.**

![Tauri](https://img.shields.io/badge/Tauri-v2-24C8D8?style=flat-square&logo=tauri&logoColor=white)
![Rust](https://img.shields.io/badge/Rust-2024_Edition-000000?style=flat-square&logo=rust&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-6.0-3178C6?style=flat-square&logo=typescript&logoColor=white)
![Vite](https://img.shields.io/badge/Vite-8.0-646CFF?style=flat-square&logo=vite&logoColor=white)
![License](https://img.shields.io/badge/License-MIT-green?style=flat-square)

<!-- Replace the path below with an actual screenshot or screen recording of AppParsing -->
<!-- ![AppParsing Demo](docs/preview.png) -->

---

## Overview

Sharing multi-file codebases with Large Language Models (ChatGPT, Claude, Gemini) typically involves tedious manual copy-pasting or bloated CLI scripts. **AppParsing** solves this with a fast, native desktop workspace (`Storage/`) where developers can import files or entire project trees, visually inspect and prune unneeded paths, and serialize the complete hierarchy and file contents to the clipboard in a single click—or via `Ctrl + Q`.

### Output Format Example

When copied, AppParsing produces a clean, deterministic prompt payload combining an ASCII directory tree with syntax-highlighted XML file blocks:

```text
<folder_tree>
└── my-project/
    ├── src/
    │   └── main.rs
    └── Cargo.toml
</folder_tree>

<Cargo.toml>

```toml
[package]
name = "my-project"
version = "0.1.0"
```

</Cargo.toml>

<main.rs>

```rust
fn main() {
    println!("Hello, world!");
}
```

</main.rs>
```

---

## Key Features

- **Interactive Virtual Workspace (`Storage/`):** Mix and match individual files and nested folders into a unified staging tree, inspect file sizes and recursive folder counts, and delete unwanted files or directories before exporting.
- **65+ Language & Config Syntax Mapping:** Automatically detects languages from extensions and special filenames (`Dockerfile`, `Makefile`, `CMakeLists.txt`, `.rs`, `.ts`, `.tsx`, `.py`, `.ipynb`, `.go`, `.sql`, `.tf`, `.proto`, etc.) for accurate Markdown fencing.
- **Collision-Proof Markdown Fencing:** Scans every file for existing backtick runs and dynamically scales the outer fence length (`max(3, longest_run + 1)`) so nested code blocks or Markdown files never break formatting.
- **Smart Encoding & Binary Filtering:** Sniffs the first `8 KB` of each file for null bytes to automatically skip binary assets, handles UTF-16 LE/BE and UTF-8 BOM headers, and gracefully falls back to lossy UTF-8 decoding.
- **One-Click Serialize & Auto-Reset (`Ctrl + Q`):** Copies the combined output directly to the OS clipboard and clears the workspace immediately for the next task.
- **Zero-Framework Responsive UI:** Built with pure TypeScript and CSS custom properties featuring automatic Light/Dark mode (`prefers-color-scheme`), `WeakMap`-memoized directory counts, and per-folder pagination (`200` items/page) to keep large repositories fluid.

---

## Architecture & Engineering Highlights

AppParsing separates UI rendering from heavy filesystem I/O by streaming directory scans over Tauri IPC channels and parallelizing file reads in bounded memory batches:

```text
┌──────────────────────────────────────────────────────────────────────┐
│                      Frontend (TypeScript + Vite)                    │
│  • Map-based Virtual Store & Tree Builder                            │
│  • Epoch-guarded async ingestion & 200-item DOM pagination           │
└───────────────┬──────────────────────────────────────▲───────────────┘
                │ Tauri Commands (invoke)              │ IPC Channel<ScanBatch>
                ▼                                      │ & Channel<BuildProgress>
┌──────────────────────────────────────────────────────────────────────┐
│                       Backend (Rust + Tauri v2)                      │
│  • WalkDir recursive scanner with timed/counted batch flushing       │
│  • Bounded Rayon ThreadPool (2–4 workers) for parallel file reads    │
│  • RAII OpGuard + Arc<AtomicBool> for cooperative cancellation       │
└──────────────────────────────────────────────────────────────────────┘
```

### Technical Decisions

1. **Streaming IPC Channels (`scan.rs` & `api.ts`):** Instead of blocking until an entire repository finishes scanning, the Rust backend flushes `ScanBatch` payloads over Tauri v2 `Channel`s every **1,000 files or 150 ms**, keeping the UI responsive during large scans.
2. **Bounded-Memory Parallel I/O (`output.rs` & `state.rs`):** Eligible files are grouped into capped batches (`24 MB` or `128` files per batch) and processed concurrently on a dedicated `rayon::ThreadPool` (`2–4` threads), preventing memory spikes on large codebases.
3. **Cooperative Cancellation & Concurrency Guards (`state.rs`, `commands.rs`, `main.ts`):**
   - An RAII `OpGuard` tracks active operations and guarantees lock release via `Drop`.
   - Worker threads execute inside `tauri::async_runtime::spawn_blocking`, converting unexpected worker panics into structured `AppError` responses rather than crashing the desktop process.
   - Frontend `epoch` counters invalidate in-flight IPC batches immediately if the user resets the workspace mid-scan.
4. **Built-in Safety Ceilings (`config.rs`):** Enforces explicit guardrails (`10 MB` max per file, `64 MB` max combined output, `100,000` max files) with structured error codes (`busy`, `cancelled`, `empty`, `too_large`, `clipboard`, `internal`).

---

## Tech Stack

| Layer | Technologies |
| :--- | :--- |
| **Desktop Framework** | Tauri v2 (`tauri-plugin-dialog`, `tauri-plugin-clipboard-manager`, `tauri-plugin-opener`) |
| **Backend** | Rust (2024 Edition), `rayon`, `tokio`, `walkdir`, `serde` / `serde_json` |
| **Frontend** | TypeScript 6.0, Vanilla DOM APIs, CSS3 (Light/Dark theming) |
| **Build Tooling** | Vite 8.0, Cargo (LTO + `opt-level = 3` + symbol stripping in release builds) |

---

## Project Structure

```text
AppParsing/
├── src/                        # Frontend TypeScript & styles
│   ├── lib/
│   │   ├── api.ts              # Typed Tauri command & IPC channel wrappers
│   │   ├── dom.ts              # Safe DOM element query helper
│   │   ├── format.ts           # Human-readable byte size formatter
│   │   ├── render.ts           # Paginated & collapsible tree UI renderer
│   │   ├── store.ts            # Client-side file store & hierarchy builder
│   │   ├── toast.ts            # Non-blocking toast notification controller
│   │   └── types.ts            # Shared IPC & state TypeScript interfaces
│   ├── main.ts                 # App lifecycle, scan orchestration & shortcuts
│   └── styles.css              # Adaptive Light/Dark theme & layout styles
├── src-tauri/                  # Rust backend & Tauri configuration
│   ├── capabilities/
│   │   └── default.json        # Tauri v2 window security permissions
│   ├── src/
│   │   ├── commands.rs         # Async Tauri IPC command handlers
│   │   ├── config.rs           # Memory, file count & batching thresholds
│   │   ├── error.rs            # Structured serializable AppError enum
│   │   ├── language.rs         # Extension-to-language fence mapper
│   │   ├── lib.rs              # Plugin registration & app builder
│   │   ├── main.rs             # Desktop entry point
│   │   ├── output.rs           # Tree renderer, UTF-16/BOM decoder & parallel builder
│   │   ├── scan.rs             # Recursive directory walker & batch committer
│   │   └── state.rs            # Thread-safe AppState, Rayon pool & RAII OpGuard
│   ├── Cargo.toml              # Rust dependencies & release optimizations
│   └── tauri.conf.json         # Window, bundle & build configuration
├── index.html                  # Application shell
├── package.json                # Frontend dependencies & scripts
├── tsconfig.json               # Strict TypeScript compiler configuration
└── vite.config.ts              # Vite dev server & Tauri watch exclusions
```

---
## Configuration Limits

Default operational thresholds defined in `src-tauri/src/config.rs`:

| Constant | Default | Purpose |
| :--- | :--- | :--- |
| `MAX_FILE_SIZE_BYTES` | `10 MB` | Skips individual files larger than 10 MB |
| `MAX_OUTPUT_BYTES` | `64 MB` | Prevents clipboard memory exhaustion on huge payloads |
| `MAX_FILES` | `100,000` | Maximum number of files staged in a single workspace |
| `SNIFF_BYTES` | `8,192 B` | Prefix byte window inspected for null-byte binary detection |
| `READ_BATCH_BYTES` | `24 MB` | Maximum byte size per parallel Rayon read batch |

---

## Roadmap

- [ ] **UI Output Preview Modal:** Wire the existing `preview_combined` backend command (`256 KB` truncated preview) to an interactive in-app preview drawer.
- [ ] **Configurable Ignore Rules (`SKIP_DIRS`):** Add UI presets and `.gitignore` support to automatically filter out `node_modules`, `.git`, `target`, and `dist` directories.
- [ ] **Token Estimator:** Display an approximate LLM token count alongside the staged file badge before copying.
- [ ] **Drag-and-Drop Support:** Allow dragging folders directly from OS file explorers into the `Storage/` dropzone.
