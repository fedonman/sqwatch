# Contributing to sqwatch

1. Fork the repository and create a feature branch from `main`.
2. Make your changes. Every PR must include an entry in `CHANGELOG.md` following the [Keep a Changelog](https://keepachangelog.com/) format.
3. Run the [local checks](#running-checks) and make sure CI passes.
4. Open a pull request against `main`. All merges use squash merge.

## Changelog format

Add one bullet under **Unreleased** in the appropriate section (`Added`, `Changed`, `Fixed`, or `Removed`). End it with a link to the PR.

```markdown
- Description of the change. [PR #N](https://github.com/fedonman/sqwatch/pull/N)
```

## Prerequisites

- Rust 1.90+ (the minimum supported Rust version)
- Stable Rust's `rustfmt` and `clippy` components for formatting and linting
- `cargo-deny` for the license and advisory audit

Automated tests run without SLURM. To test the dashboard manually against a live cluster, run `cargo run` with the [Slurm client utilities](README.md#quick-start) on your `PATH`.

## Building

```sh
cargo build
```

## Running checks

For documentation changes, follow the [site build and preview instructions](docs/README.md#run-the-site).

```sh
cargo +stable fmt --all --check             # Formatting
cargo clippy --all-targets -- -D warnings   # Linting
cargo test --locked                         # Full test suite
cargo deny check                            # License and advisory audit
```

## Fake SLURM tests

The crates.io package omits `tests/slurm/`, so its test suite is smaller. To run just the fake SLURM tests on Unix, run this command from the root of a source checkout.

```sh
cargo test --locked --test slurm
```

Each test runs in a child process with a temporary directory for `HOME` and `XDG_CONFIG_HOME`.
Its `PATH` contains only `tests/slurm/bin`, where `squeue` reads queue fixtures and `scancel` records calls without cancelling jobs.

To add a case in `tests/slurm/main.rs`, pass a scenario to `with_slurm` from `tests/slurm/support.rs`.
Use `ok` for the default queue, `arrays` for job arrays, or `fail-all` to make every command fail.
Use `fail-<program>` to fail one command on every call or `fail-first-<program>` to fail only its first call.

## Project conventions

- **Edition 2024.** Uses let-chains and other recent Rust features.
- **No `unsafe`.** The codebase is entirely safe Rust.
- **Keep the UI loop synchronous.** Submit queue refreshes and job detail requests to the workers and poll for results without blocking.
- **`color-eyre`** for error handling. A `Result<()>` flows from `main()` down through the dashboard.

## Architecture

```
src/
├── main.rs                # Terminal setup and teardown
├── dashboard.rs           # Synchronous UI loop and multithreaded Tokio runtime
├── backend/
│   ├── mod.rs             # Job and JobState data types
│   ├── commands.rs        # Async and synchronous SLURM command runners
│   ├── pending.rs         # Start estimates and weighted priority factors
│   └── query.rs           # squeue format and row parsing with FIELD_SEP
├── core/
│   ├── mod.rs
│   ├── input.rs           # Input thread sending events via std::sync::mpsc
│   ├── config.rs          # Filter, column, and layout persistence (JSON, XDG paths)
│   ├── job_fetcher.rs     # squeue refresh thread with its own Tokio runtime
│   ├── job_detail.rs      # Synchronous scontrol worker, cache and pending job lookups
│   └── live_file.rs       # File watcher for live log tailing (notify crate)
└── views/
    ├── mod.rs
    ├── chrome.rs           # Titlebar, statusbar, and layout framing
    ├── job_detail.rs       # Scrollable job details and scheduling information
    ├── job_table.rs        # Job list table with selection and sorting
    ├── filter_tree.rs      # Persistent filter sidebar with text fields and checkbox lists
    ├── fields.rs           # Column and sort configuration dialog
    ├── script_widget.rs    # Job script viewer with optional bat highlighting
    ├── output_widget.rs    # Live log viewer (stdout/stderr)
    ├── custom_widget.rs    # User-defined file-watching panels
    ├── widget_selector.rs  # Panel visibility toggle popup
    └── theme.rs            # Dashboard palette and NO_COLOR detection
```

**Dashboard** owns the views and query parameters. Its main loop draws a frame, then processes input.
The dashboard uses its multithreaded Tokio runtime for startup probes, the initial queue fetch, cancellations and pending job lookups (`squeue --start` and `sprio`).

**Backend** runs asynchronous SLURM commands with `async-process`. The `squeue --version` check and `scontrol show job` run synchronously with `std::process::Command`.

For queue fetches, `query.rs` joins the `squeue --format` codes with `FIELD_SEP` (ASCII unit separator, `\x1f`) and splits each output row on the same character.
Use `FIELD_SEP` in decoder tests. The test shim in `tests/slurm/bin/squeue` reads queue fixtures separated by `|` and emits the requested fields in order, separated by `FIELD_SEP`.

**Core** handles input and queue updates on separate threads.

- `InputLoop` sends keyboard, mouse, resize and timer events to the dashboard over `std::sync::mpsc`.
- `JobFetcher` runs subsequent `squeue` refreshes on its own thread with a current-thread Tokio runtime.
- `JobDetailResolver` runs `scontrol show job` synchronously on another thread and caches the results.

Both query workers use `crossbeam` channels for requests and results. On timer ticks, `Dashboard::on_timer` polls both workers and any pending job lookups.
The config module manages JSON persistence for filters, columns, and layout. The live file watcher uses `notify` to detect log file changes for real-time tailing.

**Views** are pure rendering components. Each one receives a `Frame` and `Rect` from ratatui and draws itself. The filter sidebar is a persistent side panel, while overlays (column config, widget selector) are rendered on top of the main layout via popup regions.
