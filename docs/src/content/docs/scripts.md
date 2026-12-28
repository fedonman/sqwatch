---
title: Inspect a batch script
description: Read the current command file and compare launch instructions across jobs.
sidebar:
  label: Batch scripts
demo:
  name: scripts
  frame: 435
  alt: The script panel scrolls to the checkpoint command, then switches from a GPU training run to a CPU simulation.
---

1. Highlight a job. If **Script** is hidden, press <kbd>Ctrl+W</kbd>, enable it with <kbd>Enter</kbd> and close with <kbd>Esc</kbd>.
2. Press <kbd>Tab</kbd> until **Script** has focus. Scroll with the arrows or <kbd>PageDown</kbd> to find the launch command.
3. Use <kbd>Shift+↑</kbd> or <kbd>Shift+↓</kbd> to switch jobs without leaving the panel. Press <kbd>Ctrl+C</kbd> to [copy the script](../settings/#clipboard-over-ssh).

## Which script is this?

sqwatch reads the **current file** at the `Command` path from `scontrol show job`. Edits after submission may appear here. Switch jobs and back to reload the file.

The file must be readable from the host running sqwatch. A job submitted with `sbatch --wrap` may have no script path. Install `bat` for syntax highlighting.
