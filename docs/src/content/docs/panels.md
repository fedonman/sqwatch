---
title: Show stdout and stderr together
description: Choose which output panels are visible and save the layout for future sessions.
sidebar:
  label: Output panels
demo:
  name: panels
  frame: 850
  alt: With stdout and stderr visible, a disk warning appears alongside progress messages. Switching jobs reveals a mesh warning.
---

Use separate panels to watch progress and catch warnings from the same job.

1. Press <kbd>Ctrl+W</kbd> in the table to open **Widget Layout**.
2. Use the arrow keys to reach **stdout** and **stderr**. Enable each with <kbd>Space</kbd> if needed.
3. Press <kbd>Ctrl+S</kbd> to save, then <kbd>Esc</kbd> to close. Both panels follow the highlighted job.
4. Press <kbd>Tab</kbd> to focus a panel and [scroll its log](../logs/). Use <kbd>Shift+Tab</kbd> to go back.

## Panel limit

You can show up to five panels. **Script**, **stdout**, **stderr** and each [custom file](../metrics/) count toward the limit. **Filters** is separate.

If you reach the limit, hide a visible panel before enabling another one. Hiding a custom panel keeps its definition.
