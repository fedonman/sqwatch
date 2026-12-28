---
title: Find jobs close to their limit
description: Display elapsed time, the time limit and time remaining. Sort by the least time left.
sidebar:
  label: Time remaining
demo:
  name: time
  frame: 970
  alt: Sorting by Left puts the simulation with 33 minutes and 48 seconds remaining above the training job.
---

**Time** shows how long a job has run. Add **Limit** for its time budget and **Left** for the remaining time.

1. [Filter](../filters/) to **RUNNING** jobs. Return to the table and press <kbd>Ctrl+C</kbd>.
2. Move left to **Available Columns**. Press <kbd>Enter</kbd> on **Limit**, then on **Left**.
3. In **Selected Columns**, press <kbd>Enter</kbd> on **Left** to add it to **Sort Order**.
4. Move right, highlight **Left** and move it to the top with <kbd>Shift+↑</kbd>. Use <kbd>Enter</kbd> to set ascending order. Save with <kbd>Ctrl+S</kbd> and close with <kbd>Esc</kbd>.

A dash in **Limit** or **Left** means a value is missing, unlimited or invalid. It doesn’t mean the job has run out of time.
