---
title: Settings and clipboard
description: Find saved filters and layouts, adjust colors and troubleshoot copying over SSH or tmux.
tableOfContents: true
---

## Saved settings

sqwatch saves configuration under `~/.config/sqwatch/`. An absolute `XDG_CONFIG_HOME` moves it to `$XDG_CONFIG_HOME/sqwatch/`.

| File | How to save |
| --- | --- |
| `filters.json` | Apply each edit with <kbd>Enter</kbd>, then press <kbd>Ctrl+S</kbd> in [Filters](../filters/) |
| `columns.json` | Press <kbd>Ctrl+S</kbd> in the [column dialog](../sort/) to save fields and sorting |
| `layout.json` | Press <kbd>Ctrl+S</kbd> in [Widget Layout](../panels/) to save visibility, custom files and the table width |
| `settings.json` | Change the refresh interval with <kbd>+</kbd> or <kbd>−</kbd>. It saves immediately |

**Unexpected queue on startup?** A saved filter set overrides `$USER`. Clear filters with <kbd>Ctrl+R</kbd> in the sidebar, enter your username to restrict the queue to your jobs, then save.

## Colors

Set `NO_COLOR` to any nonempty value to disable colors. Marked jobs appear in reverse video. Set `BAT_THEME` to choose a theme for [highlighted scripts](../scripts/) when `bat` is installed.

```sh
NO_COLOR=1 sqwatch
```

## Clipboard over SSH

Press <kbd>i</kbd> in the job table to copy job IDs or <kbd>Ctrl+C</kbd> in a script, log or custom panel to copy its contents. sqwatch sends an OSC 52 request to your local terminal. A copy notice confirms the request was sent. The terminal decides whether to update the clipboard.

If pasting still returns old text, check whether your local terminal allows OSC 52 clipboard writes. Inside tmux, run these checks.

```sh
tmux show-options -s set-clipboard
tmux info | grep Ms:
```

- With `external`, tmux ignores clipboard requests from applications inside a pane. With `on`, any program writing to a pane can replace your clipboard. Only use it with programs you trust.
- If `Ms` is missing, see the [tmux clipboard guide](https://github.com/tmux/tmux/wiki/Clipboard).
