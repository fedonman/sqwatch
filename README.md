![sqwatch, Slurm Queue Watcher](https://raw.githubusercontent.com/fedonman/sqwatch/v0.4.0/assets/banner.png)

# sqwatch

[![crates.io](https://img.shields.io/crates/v/sqwatch.svg)](https://crates.io/crates/sqwatch)
[![CI](https://github.com/fedonman/sqwatch/actions/workflows/ci.yml/badge.svg)](https://github.com/fedonman/sqwatch/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/crates/msrv/sqwatch.svg)](https://github.com/fedonman/sqwatch#quick-start)
[![License](https://img.shields.io/crates/l/sqwatch.svg)](https://github.com/fedonman/sqwatch/blob/main/LICENSE)
[![Built With Ratatui](https://ratatui.rs/built-with-ratatui/badge.svg)](https://ratatui.rs/)

Watch and manage Slurm jobs from your terminal. Filter the queue, check why a job is pending, track arrays, and follow live logs alongside your batch script.

[Documentation](https://github.com/fedonman/sqwatch/tree/main/docs) · [82-second tour](https://github.com/fedonman/sqwatch/blob/main/docs/public/demos/overview.gif) · [Releases](https://github.com/fedonman/sqwatch/releases/latest)

## Quick start

Run sqwatch on a cluster login node with `squeue`, `scontrol`, `sinfo`, `scancel`, and `sacctmgr` on your `PATH`.
Use a [prebuilt binary for Linux or macOS](https://github.com/fedonman/sqwatch/blob/main/docs/src/content/docs/install.md#prebuilt-binaries) or install with Rust 1.90+.

```sh
cargo install sqwatch
sqwatch
```

Use `Up` and `Down` to choose a job, `Enter` to inspect it, and `?` for help. Press `Esc` to return to the table and **`Esc` on the table to quit**.

<details>
<summary>Dashboard preview</summary>

![Job table, live stdout and batch script in sqwatch](https://raw.githubusercontent.com/fedonman/sqwatch/v0.4.0/sqwatch-demo.png)

</details>

<details>
<summary>Keyboard shortcuts</summary>

| Where | Keys |
| --- | --- |
| Dashboard | `Tab` / `Shift+Tab` switch panels. `Ctrl+W` chooses panels. `[` / `]` resize the table. `-` / `+` adjust the refresh interval. |
| Job table | `Ctrl+C` configures columns and sorting. `g` groups or expands arrays. `i` copies job IDs on the main branch. |
| Selection | `Space` marks a row. `Ctrl+A` toggles all rows. `Ctrl+X` opens the cancellation prompt. |
| Filters | `Enter` edits or applies a field. `Left` / `Right` move the cursor. `Ctrl+U` clears the field. `Ctrl+S` saves filters. |
| Scripts and logs | `PageUp` / `PageDown` or `Ctrl+U` / `Ctrl+D` scroll. `Shift+Up` / `Shift+Down` change jobs. `Ctrl+C` copies text. |
| Logs and custom files | `f` toggles follow mode. `Home` stops at the top. `End` resumes at the latest line. |

**Cancelling a grouped array cancels every task, including those hidden by filters.** Expand it with `g` to select individual tasks.

</details>

[Contributing](https://github.com/fedonman/sqwatch/blob/main/CONTRIBUTING.md) · [Changelog](https://github.com/fedonman/sqwatch/blob/main/CHANGELOG.md) · [Apache 2.0 license](https://github.com/fedonman/sqwatch/blob/main/LICENSE)
