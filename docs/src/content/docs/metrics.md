---
title: Watch a custom output file
description: Add a metrics.json panel that follows the highlighted job and formats JSON for reading.
sidebar:
  label: Custom files
demo:
  name: metrics
  frame: 875
  alt: A Metrics panel shows training accuracy from metrics.json, then the solver residual when another job is selected.
---

If each run writes `metrics.json` in its working directory, one panel can show the metrics for whichever job you highlight.

1. From the table, press <kbd>Ctrl+W</kbd> and then <kbd>Ctrl+A</kbd> to add a custom widget.
2. Enter `Metrics` as the title and press <kbd>Enter</kbd>. Type `metrics.json` for the file name and press <kbd>Enter</kbd> again.
3. Check that the widget is visible. If [five panels](../panels/#panel-limit) are already open, hide one and enable **Metrics**.
4. Save with <kbd>Ctrl+S</kbd>, close with <kbd>Esc</kbd> and switch jobs.

sqwatch watches the file for changes and formats JSON automatically. For plain text, try a file such as `progress.log`.

To remove the widget, highlight it in **Widget Layout**, press <kbd>Del</kbd> and save.
