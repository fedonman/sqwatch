---
title: Watch the live queue
description: Change the refresh interval and keep track of a job as its state changes.
sidebar:
  label: Live queue
demo:
  name: queue
  frame: 424
  alt: Job 7212 stays highlighted as it starts on gpu07 and another job finishes.
---

On first launch, sqwatch shows your jobs in all states. If `$USER` is missing or empty, it shows all users. [Saved filters](../filters/) take precedence on later launches.

1. Move to a job with <kbd>↑</kbd> or <kbd>↓</kbd>. The cursor stays on that job across refreshes while it remains in the queue.
2. Press <kbd>-</kbd> to shorten the refresh interval by one second or <kbd>+</kbd> to lengthen it. The interval stays between 1 and 60 seconds and saves immediately.
3. Press <kbd>Enter</kbd> to see the job’s state, reason, time limit and other details. Press <kbd>Esc</kbd> to close the popup.

## When a job starts

In the demo, job `7212` changes from **PENDING** to **RUNNING** and gains a node, `gpu07`. Add **Node** in the [column dialog](../sort/) to see the same field.

If the job stays pending, [check its start estimate](../priority/).
