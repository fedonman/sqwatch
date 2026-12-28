---
title: Resize the table and panels
description: Adjust the split between the queue and output, then save it with your layout.
sidebar:
  label: Panel width
demo:
  name: resize
  frame: 488
  alt: The script panel widens until a batch directive fits on one line. The new split survives a restart.
---

Make room for long script lines or widen the table to compare more fields.

1. From the table press <kbd>[</kbd> to give the output panels more space. Press <kbd>]</kbd> to widen the table. Each press changes the split by five percentage points.
2. If a highlighted script still wraps, switch to another job and back to reload it at the new width.
3. Press <kbd>Ctrl+W</kbd>, then <kbd>Ctrl+S</kbd> to save the split with your visible panels. Close with <kbd>Esc</kbd>.

## Default layout

Without a saved layout, sqwatch opens **Script** and adds **stdout** when the terminal is at least 120 columns wide. At 80 columns, the table starts with 60 and the script with 20.

To hide a panel or show **stderr**, [change the output layout](../panels/).
