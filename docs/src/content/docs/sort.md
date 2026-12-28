---
title: Choose columns and sort jobs
description: Show additional Slurm fields, put the longest run first and use job ID to break ties.
sidebar:
  label: Columns and sorting
demo:
  name: sort
  frame: 604
  alt: Time becomes the first sort key in descending order. Job ID breaks a tie between two runs.
---

Press <kbd>Ctrl+C</kbd> in the job table. Use <kbd>←</kbd> and <kbd>→</kbd> to switch lists, then <kbd>↑</kbd> and <kbd>↓</kbd> to choose a field.

1. In **Available Columns**, press <kbd>Enter</kbd> on a field such as **Node** to add it. Reorder **Selected Columns** with <kbd>Shift+↑</kbd> or <kbd>Shift+↓</kbd>.
2. To show the longest run first, add **Time** to **Sort Order** by pressing <kbd>Enter</kbd> in **Selected Columns**.
3. In **Sort Order**, move **Time** above **ID** and press <kbd>Enter</kbd> if needed to point the arrow down. **ID** breaks ties.
4. Save with <kbd>Ctrl+S</kbd> and close with <kbd>Esc</kbd>.

Use <kbd>Del</kbd> to remove a field or <kbd>Ctrl+R</kbd> to reset the lists. **GPU**, **QoS**, **Account**, **WorkDir** and **Reason** can be displayed but cannot be used as sort keys.
