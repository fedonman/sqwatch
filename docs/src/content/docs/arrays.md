---
title: Track a job array
description: Group tasks by array, read counts by state and expand a group to inspect one task.
sidebar:
  label: Job arrays
demo:
  name: arrays
  frame: 488
  alt: Grouping 512 tasks shows 480 completed, 30 running and two pending. Expanding reveals task 12345_3.
---

Press <kbd>g</kbd> in the table to collapse each array into a single row. The row shows the parent ID, total tasks and counts by state.

In the demo, only two of 512 tasks are pending. Press <kbd>g</kbd> again, move to a task such as `12345_3` and press <kbd>Enter</kbd> to [check why it’s waiting](../priority/). Clear any marks before switching views.

## Read the counts

- Totals include only tasks matching the current filters.
- Slurm may combine many tasks in one row. For example, `12345_[8-10]` counts as three tasks. A `?` means sqwatch couldn’t count the range reliably.
- Add **Array** and **Task** in the [column dialog](../sort/) to see parent IDs and task indices side by side.

:::caution[Whole arrays]
[Cancelling a group](../cancel/) cancels the entire array, including tasks hidden by filters. Expand it first to target individual rows.
:::
