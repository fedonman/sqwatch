---
title: Follow a live log
description: Tail a job’s stdout or stderr, review earlier lines and return to the latest output.
sidebar:
  label: Live logs
demo:
  name: logs
  frame: 488
  alt: Home reveals the model settings at the top of stdout. End resumes following as more training epochs finish.
---

Select a job and press <kbd>Tab</kbd> until **stdout** has focus. If it’s hidden, [enable the output panel](../panels/).

1. Press <kbd>Home</kbd> to stop following and read from the beginning. In the demo, the first lines identify the model and GPUs.
2. Scroll one line with <kbd>↑</kbd> or <kbd>↓</kbd>, or ten with <kbd>PageUp</kbd> or <kbd>PageDown</kbd>.
3. Press <kbd>End</kbd> to jump to the latest output and keep following. Press <kbd>f</kbd> to toggle follow mode.

Use <kbd>Shift+↑</kbd> or <kbd>Shift+↓</kbd> to compare jobs from the same panel. The same controls work in **stderr** and [custom file panels](../metrics/).

If output is missing, check that the job has written to the file and that the host running sqwatch can read it.
