![sqwatch, SLURM Queue Watcher: a rat peering through binoculars over a terminal window of jobs](https://raw.githubusercontent.com/fedonman/sqwatch/v0.4.0/assets/banner.png)

# sqwatch - SLURM Queue Watcher

[![crates.io](https://img.shields.io/crates/v/sqwatch.svg)](https://crates.io/crates/sqwatch)
[![CI](https://github.com/fedonman/sqwatch/actions/workflows/ci.yml/badge.svg)](https://github.com/fedonman/sqwatch/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/crates/msrv/sqwatch.svg)](https://github.com/fedonman/sqwatch#build-from-source)
[![License](https://img.shields.io/crates/l/sqwatch.svg)](LICENSE)
[![Built With Ratatui](https://ratatui.rs/built-with-ratatui/badge.svg)](https://ratatui.rs/)

A lightweight terminal UI for watching and managing SLURM job queues in real time.

[Watch the overview](https://github.com/fedonman/sqwatch/blob/main/docs/public/demos/overview.gif) · [Documentation and feature demos](https://github.com/fedonman/sqwatch/tree/main/docs) · [Keyboard shortcuts](#keybindings)

`sqwatch` gives you a live, interactive dashboard for your SLURM cluster right in the terminal. You can browse jobs, read their scripts and logs, and cancel jobs without leaving the command line.
Use the [filter sidebar](#filter-sidebar) to narrow the queue by username, job name, account, job ID, state, node, partition, or QoS.

<p align="center">
  <img src="https://raw.githubusercontent.com/fedonman/sqwatch/v0.4.0/sqwatch-demo.png" alt="sqwatch dashboard: job table, a following stdout tail, and the submission script" width="900">
</p>

<p align="center"><sub>Live dashboard with a sample queue: color-coded job table, a following stdout tail, and the submission script pane.</sub></p>

## Features

- **Live queue view.** An auto-refreshing job table with color-coded states (pending, running, failed, completed, suspended, out of memory, and so on). Your selection and cursor position survive each refresh, and jobs are fetched on a background thread so the UI never stalls.
- **Filtering.** A persistent sidebar filters by user (exact or regex), job name or ID (regex), account (exact), state, partition, QoS, or node. Partitions, QoS values, and nodes are read from the cluster automatically. Filter settings are saved to disk and restored the next time you launch.
- **Column configuration.** Choose which `squeue` fields to show, reorder them, and set multi-level sort priorities. Column settings are saved too.
- **Script inspector.** View the current script file with syntax highlighting through [`bat`](https://github.com/sharkdp/bat) when it is installed, or plain text with line numbers when it isn't. Scripts load on a background thread.
- **Log viewer.** Tail stdout and stderr logs in real time. Changes to the files are picked up automatically with the `notify` crate.
- **Custom output widgets.** Add your own file-watching panels for any job output files. JSON is pretty-printed for you. See the [five-panel limit](#widget-selector).
- **Widget layout.** Toggle individual panels on and off (filters, script, stdout, stderr, custom widgets) and save the layout you prefer.
- **Clipboard support.** Copy job IDs or a widget's contents to your local clipboard when your terminal and any multiplexer [allow OSC 52 writes](#clipboard).
- **Bulk actions.** Select jobs and press `Ctrl+X` to check the count and first few job IDs before cancelling. If a batch fails, sqwatch still sends the remaining batches to `scancel` and shows the errors. The confirmed count includes only jobs in successful batches.

## Requirements

- **SLURM client utilities.** `squeue`, `scontrol`, `sinfo`, `scancel`, and `sacctmgr` must be on your `PATH`.
- **Optional:** [`bat`](https://github.com/sharkdp/bat) for syntax-highlighted script viewing.

## Installation

### Prebuilt binaries

Choose a [GitHub Release](https://github.com/fedonman/sqwatch/releases) with a `SHA256SUMS` file.
Releases through v0.3.0 have no prebuilt binaries. The Linux binaries use static musl and work on login nodes with older glibc.

Run `uname -sm` on the machine where you'll run sqwatch to choose the target.

| `uname -sm` | Target |
|---|---|
| `Linux x86_64` | `x86_64-unknown-linux-musl` |
| `Linux aarch64` | `aarch64-unknown-linux-musl` |
| `Darwin x86_64` | `x86_64-apple-darwin` |
| `Darwin arm64` | `aarch64-apple-darwin` |

In an empty directory, replace `X.Y.Z` with the release version without the leading `v` and set `target` from the table.

```sh
version=X.Y.Z
target=x86_64-unknown-linux-musl
base="https://github.com/fedonman/sqwatch/releases/download/v$version"
archive="sqwatch-$version-$target.tar.gz"
curl -fL --fail-early --remote-name-all "$base/$archive" "$base/SHA256SUMS" &&
  grep -F "  $archive" SHA256SUMS | shasum -a 256 -c - &&
  mkdir -p "$HOME/.local/bin" &&
  tar -xzf "$archive" -C "$HOME/.local/bin" sqwatch
```

If your system lacks `shasum`, use `sha256sum -c -` in place of `shasum -a 256 -c -`.
Add `$HOME/.local/bin` to your `PATH` and run `sqwatch --version` to check the installation.

### Build from source

Building requires **Rust 1.90 or newer**. To install from [crates.io](https://crates.io/crates/sqwatch), run

```sh
cargo install sqwatch
```

To build the latest code from GitHub, run

```sh
git clone https://github.com/fedonman/sqwatch.git
cd sqwatch
cargo install --path .
```

## Usage

```sh
sqwatch
```

Without saved filters, sqwatch shows your jobs in all states. If `$USER` is missing or empty, it shows all users.
To see the whole queue from the job table, press `Ctrl+W`, enable **Filters**, close the dialog with `Esc` and use `Shift+Tab` to focus the sidebar.
Press `Enter` on **Username**, then `Ctrl+U` to clear it and `Ctrl+S` to save.

The table starts with **ID**, **Name**, **State**, **Time** and **User**. Press `Ctrl+C` to add columns such as **Node** or **WorkDir**.
Without a saved layout, sqwatch opens the script panel and adds stdout on terminals at least 120 columns wide.
At 80 columns, the table gets 60 and the script gets 20. Resizing keeps your chosen columns and panels.

When the script panel loads a job, it reads the file at the `Command` path reported by `scontrol show job`.
sqwatch doesn't fetch the copy submitted to Slurm, so you may see edits made after submission.
Switch to another job and back to reload the file.
If the file is missing or unreadable on the host running sqwatch, the panel shows a read error.
Jobs submitted with `sbatch --wrap` may have no script path to read.

The script panel uses `bat`'s default theme or the one you set with `BAT_THEME`.
After resizing, switch jobs to fit the script grid to the new panel width.
Set `NO_COLOR` to any nonempty value to turn off colors throughout sqwatch, including in scripts. Marked jobs appear in reverse video.

`sqwatch --help` prints usage and `sqwatch --version` prints the version, both without starting the UI. Any other argument is rejected.

### Clipboard

Press `i` in the job table to copy job IDs or `Ctrl+C` in a script, log or custom panel to copy its contents.
A message like **Script contents copied** means sqwatch wrote the OSC 52 request to standard output and flushed it.
sqwatch can't tell whether your clipboard changed.

If pasting still gives you the old text, check that your local terminal supports OSC 52 and allows clipboard writes.
This also applies over SSH, where sqwatch needs no X11 or Wayland connection.

Inside tmux, run these checks from a shell in the session.

- `tmux show-options -s set-clipboard` shows who can write. With `external`, tmux can use the clipboard in copy mode but ignores requests from sqwatch. With `on`, any program that can write to a pane can replace your clipboard. Enable this only if you trust those programs.
- `tmux info | grep Ms:` checks whether tmux knows how to send clipboard writes to the outer terminal. If `Ms` is `[missing]`, follow the [tmux clipboard guide](https://github.com/tmux/tmux/wiki/Clipboard).

### Configuration

Settings are stored in `~/.config/sqwatch/` (or `$XDG_CONFIG_HOME/sqwatch/`):

| File | Contents |
|------|----------|
| `filters.json` | The saved filter set (user, name pattern, account, job ID pattern, states, partitions, QoS, nodes) |
| `columns.json` | Visible columns and sort order |
| `layout.json` | Widget visibility, custom widget definitions and the table's share of the width (`table_percent`) |
| `settings.json` | Auto-refresh interval in seconds (`refresh_secs`) |

Press `Ctrl+S` inside the filter sidebar, column dialog, or widget selector to persist the current configuration. The refresh interval is saved as soon as you change it.

A saved `filters.json` takes precedence over `$USER`. Omit `user` or set it to `""` to show all users.

## Keybindings

Press `?` for help. Scroll with `Up` / `Down` or `PageUp` / `PageDown`, and jump to the top or bottom with `Home` / `End`. Any other key, including `Esc` or `?`, closes help.

Press `Esc` on the job table to quit. Neither `q` nor `Ctrl+C` quits the app.

### Global

| Key | Action |
|-----|--------|
| `Tab` | Cycle focus to next visible widget |
| `Shift+Tab` | Cycle focus to previous visible widget |
| `Ctrl+W` | Open widget selector unless editing a filter |
| `[` / `]` | Narrow or widen the job table by five percentage points. Press `Ctrl+W`, then `Ctrl+S` to save the split. |
| `+` / `-` | Lengthen or shorten the auto-refresh interval by one second (1 to 60 s) |
| `?` | Open or close keybinding help |
| `Esc` | Return focus to table, or quit if already on table |

### Job Table

| Key | Action |
|-----|--------|
| `Up` / `Down` | Navigate job list |
| `Enter` | Show job details and, for pending jobs, the start estimate and priority factors |
| `g` | Group tasks by array or return to individual queue rows |
| `Space` | Toggle selection on focused job |
| `Ctrl+A` | Select / deselect all |
| `i` | [Copy](#clipboard) full marked IDs in order, separated by commas, or the focused ID if nothing is marked. Array groups contribute their parent IDs. |
| `Ctrl+X` | Cancel marked rows or, with no marks, the focused array group (`y` confirms, `n` or `Esc` backs out) |
| `Ctrl+C` | Open column / sort configuration (also from the filter sidebar) |

### Job Details

Press `Enter` on a job to see its state, reason, dependency, time limit and other common fields first, followed by the remaining fields alphabetically.
On an array group, press `g` to expand it and choose a task first.

Press `r` in the popup to run `scontrol show job` again for that job. Reopening the popup and refreshing the queue reuse the cached snapshot.
If the refresh fails, the popup labels the last successful snapshot as cached. Press `r` to retry immediately.

For pending jobs, opening the popup also asks `squeue --start` for a start estimate and `sprio` for weighted priority factors in each partition.
The priority breakdown requires SLURM's multifactor priority plugin.

- For an ordinary job, the two commands run independently. If one fails, you can still see the other result.
- For an array task like `12345_7`, sqwatch needs the task's numeric job ID from `squeue --start` to run `sprio`.
  If the start time is `Unknown`, the popup shows **No estimate yet** and sqwatch still uses the ID to check priority.
  If the lookup fails or returns no matching row with a valid ID, sqwatch skips `sprio` and both results are unavailable.
- A compressed range like `12345_[8-5000]` doesn't identify a single task, so sqwatch skips both lookups.

Reopen the popup to check scheduling again. Both `r` and regular queue refreshes skip these lookups.

Long values wrap. Scroll with `Up` / `Down` or `PageUp` / `PageDown`, jump with `Home` / `End`, and close with `Esc` or `Enter`.

### Job Arrays

Press `g` to see one row per array, with its parent ID, task count and counts by state.
The totals cover only tasks matching your filters. Grouping uses the current queue without another `squeue` call.
For example, `12345_7` and `12345_[8-5000]` count as 4,994 tasks. A truncated or unfamiliar range shows `?` for any count it affects.
Narrow tables use short state codes such as `R` and `PD`. Press `g` again to inspect a task's script and logs.

**Cancelling a group cancels the entire array, including tasks hidden by filters.**
The confirmation shows how many whole arrays you selected. Each sends one parent ID to `scancel`.
To cancel individual tasks, keep the array expanded and mark those rows. Unmark tasks or groups before switching views.

### Script / Log / Custom Widgets

| Key | Action |
|-----|--------|
| `Up` / `Down` | Scroll content |
| `PageUp` / `PageDown` | Scroll ten lines |
| `Ctrl+U` / `Ctrl+D` | Scroll ten lines (vim-style) |
| `Shift+Up` / `Shift+Down` | Switch to previous/next job in the table |
| `Ctrl+C` | Copy the widget's contents to the [clipboard](#clipboard) |
| `f` | Toggle follow mode, which keeps the view on the end of the file (log and custom widgets) |
| `End` / `Home` | Jump to the end and follow, or to the top and stop following (log and custom widgets) |

### Filter Sidebar

Enter a plain name such as `alice` in **Username** for an exact match via `squeue --user alice`.
If the input contains a regex metacharacter (including `.`), a comma, or whitespace, sqwatch fetches jobs for all users and applies the regex locally.
Use `^ali` for a prefix or `.*ali.*` for a substring.

The pattern `a.smith` also matches `axsmith` because `.` matches any character. To match only `a.smith`, enter `^a\.smith$`.
Here `\.` matches a literal dot, and `^` and `$` anchor the match to the whole username.

Enter one exact Slurm account in **Account** to restrict the queue to that allocation. For example, `lab.2026` adds `--account lab.2026` to the query even when the Account column is hidden. You can combine this with **Username** or leave **Account** blank to include all accounts.

**Job ID** matches a regex against each ID returned by `squeue` (`%i`), even when the ID column is hidden. sqwatch applies it locally before grouping arrays.
Use `^12345$` for a single job, `^12345_7$` for task 7, or the prefix `^12345_` for all rows of that array.
Slurm can report several tasks as one row, such as `12345_[8-5000%10]`. The prefix matches that row. Searching for `^12345_8$` only matches if Slurm lists task 8 separately.

**States (all)** includes completed and failed jobs. Check one or more states to restrict the query, or clear the last check to restore `--states all`.

| Key | Action |
|-----|--------|
| `Up` / `Down` | Navigate between fields and filter sections |
| `Enter` | Edit text field or toggle checkbox |
| `Space` | Toggle checkbox item |
| `Left` / `Right` (while editing) | Move the cursor one character |
| `Home` / `End` (while editing) | Jump to the start or end of the field |
| `Backspace` / `Delete` (while editing) | Remove the character before or under the cursor |
| `Ctrl+U` / `Ctrl+W` (while editing) | Clear the field or delete the previous word |
| `Enter` / `Esc` (while editing) | Apply the field or discard the edit |
| `Ctrl+R` (outside editing) | Clear all filters |
| `Ctrl+S` | Apply the current edit and save all filters to disk. An invalid field stays open for correction and nothing is saved. |

### Column / Sort Configuration

Choose **Array** (`%F`) and **Task** (`%K`) to show the parent ID and task index or range.
Ordinary jobs show their own ID and a dash. Both columns are display-only.

To show GPU requests, press `Ctrl+C`, move left to **Available Columns**, and press `Enter` on **GPU**.
The column shows the raw per-node resources from `squeue -o %b`, such as `gres:gpu:a100:2`, or `-` when unset.
`squeue` does not support sorting by **GPU**, **QoS**, **Account**, **WorkDir** or **Reason**.

**Time** shows elapsed time. To see the time limit (`%l`) and time remaining (`%L`), add **Limit** and **Left** from **Available Columns**.
Both are optional so the default table stays the same width.
Each shows `-` when the value is missing, unlimited or invalid.

| Key | Action |
|-----|--------|
| `Up` / `Down` | Navigate within a list |
| `Left` / `Right` | Switch between pool, active, and sort lists |
| `Enter` | Add field to selected / sort, or toggle sort order |
| `Del` | Remove field from list |
| `Shift+Up` / `Shift+Down` | Reorder items |
| `Tab` | Cycle between lists |
| `Ctrl+R` | Reset to defaults |
| `Ctrl+S` | Save column settings to disk |
| `Esc` | Close |

### Widget Selector

You can show up to five panels at once. **Script**, **stdout**, **stderr** and each custom widget count toward the limit. The filter sidebar doesn't count.

If five panels are already visible, new custom widgets start hidden. Hidden widgets stay in the selector (`Ctrl+W`).
Press `Enter` on a visible panel to hide it, then `Enter` on the hidden widget to show it. Press `Ctrl+S` to save the layout.

| Key | Action |
|-----|--------|
| `Up` / `Down` | Navigate widget list |
| `Enter` / `Space` | Toggle widget visibility |
| `Ctrl+A` | Add a custom widget: enter a title, then a file name in the job's working directory (`Esc` cancels) |
| `Ctrl+D` / `Del` | Delete the selected custom widget |
| `Ctrl+S` | Save layout to disk |
| `Esc` | Close |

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

## Developers

### Prerequisites

- Rust 1.90+ (the minimum supported Rust version)
- Stable Rust's `rustfmt` and `clippy` components for formatting and linting
- `cargo-deny` for the license and advisory audit

Automated tests run without SLURM. To test the dashboard manually against a live cluster, run `cargo run` with the [SLURM client utilities](#requirements) on your `PATH`.

### Building

```sh
cargo build
```

### Running checks

```sh
cargo +stable fmt --all --check             # Formatting
cargo clippy --all-targets -- -D warnings   # Linting
cargo test --locked                         # Full test suite
cargo deny check                            # License and advisory audit
```

### Fake SLURM tests

The crates.io package omits `tests/slurm/`, so its test suite is smaller. To run just the fake SLURM tests on Unix, run this command from the root of a source checkout.

```sh
cargo test --locked --test slurm
```

Each test runs in a child process with a temporary directory for `HOME` and `XDG_CONFIG_HOME`.
Its `PATH` contains only `tests/slurm/bin`, where `squeue` reads queue fixtures and `scancel` records calls without cancelling jobs.

To add a case in `tests/slurm/main.rs`, pass a scenario to `with_slurm` from `tests/slurm/support.rs`.
Use `ok` for the default queue, `arrays` for job arrays, or `fail-all` to make every command fail.
Use `fail-<program>` to fail one command on every call or `fail-first-<program>` to fail only its first call.

### Project conventions

- **Edition 2024.** Uses let-chains and other recent Rust features.
- **No `unsafe`.** The codebase is entirely safe Rust.
- **Keep the UI loop synchronous.** Submit queue refreshes and job detail requests to the workers and poll for results without blocking.
- **`color-eyre`** for error handling. A `Result<()>` flows from `main()` down through the dashboard.

## Contributing

1. Fork the repository and create a feature branch from `main`.
2. Make your changes. Every PR must include an entry in `CHANGELOG.md` following the [Keep a Changelog](https://keepachangelog.com/) format.
3. Ensure all CI checks pass: formatting, clippy, tests, MSRV build, and `cargo-deny`.
4. Open a pull request against `main`. All merges use squash merge.

### Changelog format

Each PR gets a single bullet point under the appropriate section (`Added`, `Changed`, `Fixed`, `Removed`). End the entry with a link to the PR:

```markdown
- Description of the change. [PR #N](https://github.com/fedonman/sqwatch/pull/N)
```

## License

Apache-2.0
