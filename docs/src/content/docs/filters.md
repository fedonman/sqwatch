---
title: Filter the queue
description: Save a view by user, job name, state, partition, QoS or node. Filter by account and job ID on main.
sidebar:
  label: Job filters
demo:
  name: filters
  frame: 580
  alt: A name pattern narrows 15 jobs to four. Selecting RUNNING leaves two, and saving restores those two on restart.
---

To track running training jobs, combine a name pattern with a state.

1. Press <kbd>Ctrl+W</kbd>, enable **Filters** with <kbd>Enter</kbd>, then press <kbd>Esc</kbd>. From the table, press <kbd>Shift+Tab</kbd> to focus the sidebar.
2. Move to **Job Name**, press <kbd>Enter</kbd>, type `^train` and press <kbd>Enter</kbd> again.
3. Check **RUNNING** with <kbd>Space</kbd>. Press <kbd>Ctrl+S</kbd> to restore this view on the next launch.

## Change the scope

To see everyone’s jobs, edit **Username**, clear it with <kbd>Ctrl+U</kbd> and press <kbd>Enter</kbd>. Plain names match exactly. For a literal dot, use a pattern like `^a\.smith$`.

You can combine states, partitions, QoS and nodes. Outside a text field, <kbd>Ctrl+R</kbd> clears all filters. Save again to keep the change.

**Unreleased** · **Account** matches one exact allocation. **Job ID** accepts a regular expression. Use `^12345$` for a job or `^12345_` for all rows of an [array](../arrays/), including compressed ranges.
