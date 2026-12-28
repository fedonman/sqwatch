---
title: Cancel selected jobs
description: Mark rows, review job IDs before confirmation and avoid cancelling an entire array by mistake.
sidebar:
  label: Bulk cancellation
demo:
  name: cancel
  frame: 658
  alt: Three jobs are marked, then 7212 is unmarked. The confirmation lists only 7210 and 7211.
---

:::caution[Check array targets first]
A grouped row targets the **entire array**, even tasks hidden by filters. With no marks, <kbd>Ctrl+X</kbd> on a group targets that whole array. Press <kbd>g</kbd> to expand it before marking individual tasks.
:::

1. Press <kbd>Space</kbd> on each row to mark it. Press again to unmark it. <kbd>Ctrl+A</kbd> toggles all rows.
2. Press <kbd>Ctrl+X</kbd>. Check the count, the first few job IDs and the number of whole arrays. In the demo, removing `7212` leaves only `7210` and `7211`.
3. Press <kbd>n</kbd> or <kbd>Esc</kbd> to back out. Press <kbd>y</kbd> to send the request to `scancel`.

If a batch fails, sqwatch still tries the remaining batches. The confirmation count includes only jobs in successful batches. Check the errors and the updated queue before retrying.
