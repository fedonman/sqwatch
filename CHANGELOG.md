# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.0] - 2027-01-02

You can now filter jobs by account or job ID, copy IDs with `i` and refresh open job details with `r`. The [new guide](https://fedonman.github.io/sqwatch/) includes 15 animated demos.

### Rust API compatibility

If you construct `QueryParams` or `SavedFilters` with a struct literal, add `account` and `job_id_pattern` or use `..Default::default()`. Both fields default to `None`, so existing saved filters still load. Update exhaustive matches on `JobState` to handle `Configuring`, `StageOut`, `Deadline` and `Requeued`.

### Added

- The filter sidebar can restrict jobs to a Slurm account and save the selection. [PR #139](https://github.com/fedonman/sqwatch/pull/139)
- The job detail popup can refresh the selected job’s cached snapshot on demand. [PR #141](https://github.com/fedonman/sqwatch/pull/141)
- Press `i` in the job table to copy full IDs for marked jobs or the focused row. [PR #143](https://github.com/fedonman/sqwatch/pull/143)
- The filter sidebar accepts a job ID pattern that runs before array grouping. [PR #145](https://github.com/fedonman/sqwatch/pull/145)
- The table and state filter recognize CONFIGURING, STAGE_OUT, DEADLINE and REQUEUED jobs. [PR #147](https://github.com/fedonman/sqwatch/pull/147)
- The Slurm test fixture applies state, partition and QoS filters to queue rows. [PR #149](https://github.com/fedonman/sqwatch/pull/149)
- A searchable documentation site pairs step-by-step guides with an overview and 14 feature demos. [PR #170](https://github.com/fedonman/sqwatch/pull/170)

### Changed

- The filter guide lists the available fields and shows how to match a dotted username exactly. [PR #151](https://github.com/fedonman/sqwatch/pull/151)
- The `fetch_jobs` API reference explains which filters callers must apply locally. [PR #153](https://github.com/fedonman/sqwatch/pull/153)
- The contributor guide describes the queue separator, input channel and background workers. [PR #155](https://github.com/fedonman/sqwatch/pull/155)
- The pending-job guide explains when array priority depends on the start lookup. [PR #157](https://github.com/fedonman/sqwatch/pull/157)
- The script guide explains when sqwatch reads the command path and what happens if the file is unavailable. [PR #159](https://github.com/fedonman/sqwatch/pull/159)
- The layout guide shows how to enable a hidden widget when five panels are already visible. [PR #161](https://github.com/fedonman/sqwatch/pull/161)
- The clipboard guide explains terminal and tmux requirements and what a copy notice confirms. [PR #163](https://github.com/fedonman/sqwatch/pull/163)
- The contributor guide shows how to run formatting and fake Slurm checks on stable Rust. [PR #165](https://github.com/fedonman/sqwatch/pull/165)
- The packaged README links to the project banner and dashboard demo. [PR #167](https://github.com/fedonman/sqwatch/pull/167)

### Fixed

- Switching jobs or clearing a log pane stops waiting for the old file, even if it appears later. [PR #99](https://github.com/fedonman/sqwatch/pull/99)
- Log panes reload the new file after a rotation on Linux and macOS, even if it is as large as the old one. [PR #101](https://github.com/fedonman/sqwatch/pull/101)
- The job table preserves array task suffixes and marks shortened IDs so a clipped value cannot look like a different complete ID. [PR #103](https://github.com/fedonman/sqwatch/pull/103)
- Jobs named `N/A` keep their names in the table and in job name filters. [PR #105](https://github.com/fedonman/sqwatch/pull/105)
- Removing a custom widget keeps each remaining pane connected to its own file. [PR #107](https://github.com/fedonman/sqwatch/pull/107)
- Custom widgets keep the existing log when switching between jobs that use the same file. [PR #109](https://github.com/fedonman/sqwatch/pull/109)
- Scrolling a script reaches the last wrapped line and stops before the pane goes blank, including after a resize. [PR #111](https://github.com/fedonman/sqwatch/pull/111)
- Removing a sorted column and immediately reordering the sort list no longer crashes the column dialog. [PR #113](https://github.com/fedonman/sqwatch/pull/113)
- QoS, Account, WorkDir and Reason remain visible columns without sending unsupported sort keys to `squeue`. Saved layouts skip those keys too. [PR #115](https://github.com/fedonman/sqwatch/pull/115)
- The QoS filter keeps full names even when they share a long prefix. [PR #117](https://github.com/fedonman/sqwatch/pull/117)
- Startup warnings remain visible when a saved pattern filters the first queue results. [PR #119](https://github.com/fedonman/sqwatch/pull/119)
- Startup reports invalid saved user and job name patterns and unknown states while keeping valid filters active. [PR #121](https://github.com/fedonman/sqwatch/pull/121)
- The dashboard exits with an input error if its terminal worker stops. [PR #123](https://github.com/fedonman/sqwatch/pull/123)
- Empty or relative `XDG_CONFIG_HOME` values now fall back to `$HOME/.config`. [PR #125](https://github.com/fedonman/sqwatch/pull/125)
- On Unix, saving configuration limits access to the owner and preserves stricter owner permissions. [PR #127](https://github.com/fedonman/sqwatch/pull/127)
- The changelog check compares Unreleased bullets against the pull request base and allows dated release promotions. [PR #129](https://github.com/fedonman/sqwatch/pull/129)
- Release validation now rejects missing or empty notes before publishing to crates.io. [PR #131](https://github.com/fedonman/sqwatch/pull/131)
- Keyboard help scrolls on short terminals and keeps the close shortcut visible. [PR #133](https://github.com/fedonman/sqwatch/pull/133)
- Help and version flags reject extra arguments with exit status 2. [PR #135](https://github.com/fedonman/sqwatch/pull/135)
- Concurrent fake Slurm commands now fail exactly once per program in `fail-first` scenarios. [PR #137](https://github.com/fedonman/sqwatch/pull/137)
- Clearing a log resets the cached wrapped row count and scroll window. [PR #169](https://github.com/fedonman/sqwatch/pull/169)
- Switching to a different file discards queued updates from the previous job, even when the new file does not exist yet. [PR #171](https://github.com/fedonman/sqwatch/pull/171)
- Refreshing job details updates the script, stdout and stderr panels when their paths change. [PR #171](https://github.com/fedonman/sqwatch/pull/171)
- Long filter choices wrap in the sidebar so you can distinguish QoS names that share a prefix. [PR #171](https://github.com/fedonman/sqwatch/pull/171)

## [0.4.0] - 2026-12-28

### Added

- Integration tests run sqwatch against fake SLURM commands and check the arguments and call counts without a cluster. [PR #69](https://github.com/fedonman/sqwatch/pull/69)
- Choose `GPU` in the `Ctrl+C` column picker to see per-node resources such as `gres:gpu:a100:2`. [PR #75](https://github.com/fedonman/sqwatch/pull/75)
- Add `Limit` and `Left` with `Ctrl+C` to see each job's time limit and time remaining. [PR #76](https://github.com/fedonman/sqwatch/pull/76)
- Add `Array` and `Task` columns with `Ctrl+C` or press `g` to group tasks by parent and see counts by state. `Ctrl+X` on a group asks before cancelling the whole array. [PR #80](https://github.com/fedonman/sqwatch/pull/80)
- Press `Enter` on a job to see its dependencies, time limit and all other cached `scontrol` fields in a scrollable popup. [PR #81](https://github.com/fedonman/sqwatch/pull/81)
- Press `Enter` on a pending job to see the scheduler's estimated start time and a breakdown of its priority by factor. [PR #82](https://github.com/fedonman/sqwatch/pull/82)
- Test keyboard shortcuts for filters, columns, widgets and output panes, and check where the cursor lands when a job disappears. [PR #83](https://github.com/fedonman/sqwatch/pull/83)
- Add keywords, categories and a homepage for crates.io. `cargo-deny` checks dependencies daily, and Dependabot checks for Cargo and GitHub Actions updates weekly. [PR #84](https://github.com/fedonman/sqwatch/pull/84)
- Install sqwatch without Rust using prebuilt Linux and macOS binaries for x86_64 and ARM64. GitHub Releases include SHA-256 checksums for all four archives. [PR #92](https://github.com/fedonman/sqwatch/pull/92)

### Changed

- Without saved filters, sqwatch shows your jobs in all states. Exact usernames go to `squeue --user`. Clear and save **Username** in the filter sidebar to see all users. [PR #79](https://github.com/fedonman/sqwatch/pull/79)

### Fixed

- Selecting all jobs with `Ctrl+A` no longer makes the dashboard pause on every refresh and redraw of a large queue. [PR #70](https://github.com/fedonman/sqwatch/pull/70)
- `Ctrl+X` previews the first few job IDs and sends every batch to `scancel` even if one fails. The result shows how many cancellations were confirmed and any errors. [PR #71](https://github.com/fedonman/sqwatch/pull/71)
- The job table shows out-of-memory jobs in red like failures, preempted jobs in yellow like cancellations, and suspended jobs in purple. Only unknown states use grey. [PR #72](https://github.com/fedonman/sqwatch/pull/72)
- You can edit username and job name filters anywhere in the pattern. The cursor stays visible in long patterns and lines up with Unicode text. `Ctrl+U` clears the field and `Ctrl+W` deletes the previous word. [PR #73](https://github.com/fedonman/sqwatch/pull/73)
- `Ctrl+S` applies and saves the username or job name you are editing. An invalid pattern stays open for correction and leaves the saved filters untouched. [PR #74](https://github.com/fedonman/sqwatch/pull/74)
- The default table shows job IDs, names, states, elapsed times and users on an 80-column terminal. Use `[` and `]` to adjust the split between the table and panels. [PR #77](https://github.com/fedonman/sqwatch/pull/77)
- The script grid fits the panel and uses your `bat` theme. A nonempty `NO_COLOR` disables colors across the dashboard and scripts. [PR #78](https://github.com/fedonman/sqwatch/pull/78)
- A late fake SLURM command can no longer interrupt test cleanup by writing a log file. [PR #93](https://github.com/fedonman/sqwatch/pull/93)

## [0.3.0] - 2026-10-01

### Added

- A logo, a README banner and a social preview image, kept as SVG and PNG under `assets/`. The crate's docs.rs pages show the logo in the sidebar and use it as the favicon.
- The titlebar shows the mascot's head next to the name, drawn in half blocks in the logo's colours so it works in any truecolor terminal, over SSH and inside tmux.

### Fixed

- Config files are written through a temp file and a rename, so an interrupted save leaves the previous file whole instead of truncated in place.
- A config file that is present but cannot be read or parsed is reported at startup instead of being treated as a first run and silently replaced with defaults.
- `columns.json` stores each column by a fixed name rather than the heading shown in the table, so rewording a heading no longer drops that column and its sort key from saved layouts. Existing files still load, and a saved column that matches nothing is reported at startup instead of vanishing.
- Log panes now catch up with a file that has been truncated or rewritten shorter — a requeue or a rotation — instead of showing the content from before the truncation indefinitely.
- The username and job-name filters now work whether or not their column is on screen. Hiding a column stopped its field being fetched, so the regex ran against an empty value and emptied the table while reporting success.
- `scontrol` values containing a space are no longer cut at the space, so a job whose working directory, script or log path has a space in it now opens the right file instead of waiting forever on a path that does not exist.
- A failing `sinfo`, `sacctmgr` or `squeue` is reported instead of being read as a cluster that has no partitions, nodes or QoS. Startup now stops with the message `squeue` printed, and a probe that fails once the app is up says so in the flash bar rather than leaving the sidebar quietly empty.
- The `Reason` column asks `squeue` for `%r` rather than the dual-purpose `%R`, which returns the allocated nodes for anything that is not pending or failed. It now says why a job is in its current state instead of repeating the `Node` column on every running row, sorting by it sorts by the reason, and a job with no reason shows the usual `-` instead of `None`.
- Jobs in `COMPLETING` are shown as `COMPLETING` rather than `COMPLETED` and have their own state filter, so filtering for `COMPLETED` no longer hides rows the table had just labelled `COMPLETED`.
- `--help` and `--version` print usage and the version instead of opening the UI, and any other argument is rejected with exit code 2 instead of being silently ignored.
- A byte that is not valid UTF-8 in a log now shows as a `U+FFFD` replacement character instead of turning the pane into a read error for the rest of the session, and a character split across two reads is no longer mangled.
- The published crate includes the test fixtures, so `cargo test` compiles and passes on it and not only in a git checkout. CI now runs the tests on the packaged crate too.
- Log panes draw only the lines on screen instead of word-wrapping the whole log twice on every frame, so scrolling and typing no longer slow down as a log grows. The full wrap runs once when a log is opened or the pane is resized, and only new lines are wrapped as the log grows. Follow mode also no longer leaves two blank rows under the last line.
- A job whose `scontrol show job` lookup fails is no longer looked up again on every frame, which forked an `scontrol` process per redraw for as long as the cursor stayed on it. The failure is remembered and the job is tried again after 10 seconds, so a passing controller hiccup still clears up.
- Hiding a log pane stops its file watch. The watch kept running and sent a copy of the whole log into a queue every second that nothing read while the pane was hidden, so memory grew by the size of the log every second.
- The startup SLURM queries, including the first `squeue`, run before sqwatch takes over the terminal. A slow `sinfo`, `sacctmgr` or `squeue` used to leave a blank alternate screen where Ctrl+C did nothing; now it leaves the normal terminal, where Ctrl+C works and a failure can be read.
- A log pane no longer copies the whole log across from its reader every second. The reader sends only what was appended since the last read and nothing when the file has not changed, and it no longer keeps its own copy of the log.
- A failing `squeue` is retried at the refresh interval instead of on every input tick, which ran it several times a second against a controller that was already not answering and rewrote the error in the flash bar too fast to read.
- The README keybinding tables match the keys that ship. They listed `w`, `c`, `a`, `x` and `r` for bindings that moved behind `Ctrl` in 0.1.1 and said `Ctrl+C` quits, which it does not. The help, refresh interval, follow mode, filter reset and custom widget keys are now listed, and the configuration table includes `settings.json`.
- The script pane stops scrolling at the 65,535th row instead of wrapping back to near the top of a very long script.

## [0.2.0] - 2026-08-28

### Added

- Follow/tail mode for the stdout, stderr, and custom file widgets: the view snaps to the bottom as new content arrives, with `f`, `End`, and `Home` to control following and a `[follow]` indicator in the panel title.
- Configurable auto-refresh interval, adjustable at runtime with `+`/`-` (1–60s, default 3s) and persisted to `settings.json`.
- In-app help overlay listing all global and per-focus keybindings, opened with `?`.
- A library target and an initial test suite covering `squeue` argument building, job-state parsing, regex filtering, and fixture-based output decoding, including a round-trip guard that every displayable column is actually decoded.

### Changed

- The `squeue --format` field separator changed from `|` to an ASCII control character so job names containing `|` no longer corrupt column parsing.
- The regex filter pipeline and focus cycling were consolidated, saved filter patterns are validated once on load, and `Shift+Tab` is now accepted regardless of the reported modifier.
- Dependencies were refreshed to their latest compatible versions (including `ratatui` 0.30.2, `tokio` 1.53, and `regex` 1.13), and `base64` was upgraded to 0.23.

### Fixed

- The terminal is restored on panic via an RAII guard and a chained panic hook, so a crash no longer leaves the shell stuck in raw mode on the alternate screen.
- The live file watcher no longer panics on inotify limits or channel errors; failures are reported through the widget instead of taking down the app.
- Background worker failures (the input thread and the job fetcher) are surfaced instead of silently freezing the UI.
- `squeue` failures — a non-zero exit, an unreachable controller, or a bad sort key — are shown in the flash bar instead of being rendered as a normal empty table.
- The `Reason` (`%R`) column is now decoded and populated.
- The hardcoded `normal`/`huge` QoS fallback was removed so the QoS filter reflects the actual cluster.
- Clipboard copies report real success or failure, a debug-build width underflow in the filter sidebar was fixed, and the job-detail cache now evicts least-recently-used entries instead of clearing wholesale.

## [0.1.1] - 2026-03-26

### Added

- Three operations that previously blocked the main thread and froze the UI — `scontrol show job` lookups, periodic `squeue` refreshes, and script file loading with optional `bat` highlighting — were moved into dedicated background threads. A new `JobDetailResolver` runs a single `scontrol` call per job and caches up to 64 results, replacing the duplicate per-widget calls that each blocked for 100–500 ms; widgets now show a "Loading…" placeholder until the detail arrives, and the resolver deduplicates rapid requests by draining the channel and keeping only the latest job ID. A new `JobFetcher` runs `squeue` in its own lightweight tokio runtime so the 1-second auto-refresh and filter-apply no longer stall rendering; the old synchronous `reload_jobs` was split into `reload_jobs_sync` (used once at startup) and a non-blocking `submit_reload` path whose results are picked up on the next timer tick. The script widget's `load_content` was similarly offloaded to a background thread so that file reads and `bat` invocations never touch the render path, with a new `poll_updates` method that mirrors the pattern already used by the output and custom widgets. The input processing loop now drains all pending signals on each iteration and collapses consecutive `Timer` events into a single tick, which eliminates the multi-second freeze that occurred when switching back to the terminal after the window had been unfocused and hundreds of stale timers had piled up in the channel. `Ctrl+C` while any content widget (script, stdout, stderr, or custom) is focused now copies the widget's content to the system clipboard via the OSC 52 escape sequence and flashes a confirmation in the titlebar; the binding works over SSH and inside tmux without requiring X11 or Wayland, and `Esc` remains the key for returning focus to the table. The script widget gained `PageUp`/`PageDown` and `Ctrl+U`/`Ctrl+D` scrolling to match the other widgets, and all four content widget types now show `PgUp/Dn Scroll` and `Ctrl+C Copy` hints in the statusbar. [PR #5](https://github.com/fedonman/sqwatch/pull/5)

- Added CI/CD infrastructure so that every pull request and push to main is automatically checked for formatting, linting, test correctness, minimum supported Rust version compatibility (1.90), and dependency license and vulnerability audits via `cargo-deny`. Pull requests now require a changelog entry before merging. A separate manually-triggered release workflow handles version validation, publishing to crates.io, and creating GitHub Releases with the relevant changelog section as release notes. [PR #1](https://github.com/fedonman/sqwatch/pull/1)

### Changed

- Refreshed the visual theme and tightened keybindings ahead of the first release. Every widget now has its own accent color when focused — cyan for the script viewer, green for stdout, red for stderr, purple for custom panels, and orange for the filter sidebar — and focused borders switched from rounded to double so the active panel is immediately obvious. Marked job rows use an inverted style (dark text on a colored background) instead of the old underline, the cursor symbol changed from a filled circle to a triangle, and the base palette was nudged darker overall. Several single-key shortcuts that conflicted with text input were moved behind `Ctrl`: widget selector is now `Ctrl+W`, column config is `Ctrl+C`, select-all is `Ctrl+A`, cancel is `Ctrl+X`, and reset is `Ctrl+R` in both the field and filter dialogs; the same treatment was applied to the add (`Ctrl+A`) and delete (`Ctrl+D`) actions in the widget selector. The layout engine was reworked so the right column holds up to three widgets and any overflow spills into the left column below the table on an aligned grid, replacing the earlier scheme that squeezed up to four panels on the right and tacked extras onto a half-height bottom strip; the total visible panel cap is now five (2×3−1) to guarantee the table always keeps at least one grid row. Widget titles were simplified by dropping the job ID suffix, and the "Execution Script" label was shortened to "Script". The README was rewritten with a full keybinding reference split by context, an updated architecture tree, and expanded feature descriptions. [PR #6](https://github.com/fedonman/sqwatch/pull/6)

- Reworked the filter pane and titlebar to give each piece of information its own space. The titlebar now has four clear sections for the brand, logged-in user, active filters, and a flash notification area that fills whatever room is left. Filters and column settings are saved to `~/.config/sqwatch/` so they survive restarts. User filtering switched from exact match to regex, and the node filter became a selectable list pulled live from `sinfo` instead of a free-text field. The squeue query now always passes `--all` and `--states=all` so every job state shows up, including the newly recognized `SUSPENDED` and `OUT_OF_MEMORY`. Cancelling jobs through `scancel` now actually checks exit status and surfaces errors in the flash bar rather than swallowing them. Your cursor position and any selected jobs are preserved across the 1-second auto-refresh by tracking job IDs. The statusbar was cleaned up with keybinding hints on the left and job count statistics on the right, and a handful of bindings changed: script viewing moved from `Enter` to `s`, the `q` shortcut was dropped from overlays in favor of `Esc`, and `PageUp`/`PageDown`/`Ctrl+U`/`Ctrl+D` were removed from the script pane. Sort indicators in column headers no longer change color. [PR #2](https://github.com/fedonman/sqwatch/pull/2)

- Replaced the overlay-based layout with a configurable split-pane design. The old `output_pane`, which crammed stdout and stderr into one tabbed view, and the `search` popup dialog for filters are both gone. Instead, stdout and stderr now live as independent widgets stacked vertically in the right panel, filters moved into a persistent sidebar with regex-validated text fields and checkbox lists for states, nodes, partitions, and QoS, and a new widget selector (press `w`) lets you toggle each panel on or off. The script viewer was renamed from `script_pane` to `script_widget` since it is now a proper layout citizen rather than a floating overlay. Which panels are visible is saved to `~/.config/sqwatch/layout.json` so your preferred arrangement sticks between sessions. The titlebar was streamlined down to just the brand, a flash message area, and your username, while the statusbar shows context-aware keybinding hints that change depending on which widget has focus. Tab and Shift+Tab cycle only through panels that are actually visible, and Shift+Up/Down lets you flip through the job list from any right-side widget without losing your place. The license was changed from MIT to Apache-2.0 and the README was rewritten with a proper architecture overview, developer setup guide, and updated keybinding table. On the code quality side, a thorough pass was made to bring everything in line with Rust 2024 edition best practices. The ANSI escape regex for `bat` highlighting is now compiled once at startup using `LazyLock` instead of being rebuilt every frame, `color_eyre::install()` is called so that panics and errors actually produce useful reports, and the `Ordering` enum was renamed to `SortDirection` to stop shadowing `std::cmp::Ordering`. The `HashMap` that held squeue sort fields was swapped for a `Vec` so the sort order sent to SLURM is deterministic, all string truncation now works on character boundaries instead of raw bytes to avoid panics on multi-byte UTF-8, and `everything_marked()` was fixed to correctly return `false` on an empty job list. A good amount of duplicated code was cleaned up along the way: the identical `scontrol show job` calls and key-value parsers that lived separately in the output and script widgets were pulled into a shared `scontrol_show_job()` function with a proper `JobDetail` return type, the nearly identical user and name regex filter blocks were combined into one `apply_regex_filter()` helper, the three copy-pasted Shift+Up/Down handlers collapsed into a single `on_widget_key()` method, the XDG config path logic that was repeated three times became one `sqwatch_config_dir()` call, and color constants scattered across four files were gathered into a `views/theme.rs` module. All dead code was removed, including several unused `_`-prefixed functions that had been lingering since early development, and the retained-for-lifetime fields on `InputLoop` were given proper `_tx`/`_worker` names with documentation explaining why they exist. [PR #3](https://github.com/fedonman/sqwatch/pull/3)

## [0.1.0] - 2026-03-11

- Initial implementation of `sqwatch`, a terminal UI for watching and managing SLURM job queues. Not published to crates.io.
