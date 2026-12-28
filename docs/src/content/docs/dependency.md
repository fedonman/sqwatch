---
title: Trace a job dependency
description: Find the job blocking a pending run and watch for its completion.
sidebar:
  label: Dependencies
demo:
  name: dependency
  frame: 445
  alt: The report depends on afterok:7210. Job 7210 completes successfully, then the report starts on cpu09.
---

When a report is waiting for a training run, use the job details to find out which run it needs.

1. Highlight the pending report and press <kbd>Enter</kbd>. Check **Reason** and **Dependency**. Scroll with the arrow keys if needed.
2. Read the condition and ID. In the demo, `afterok:7210` means job `7210` must finish successfully before the report can start.
3. Press <kbd>Esc</kbd> and locate `7210` in the table. If it’s missing, check your [filters](../filters/), including the selected states.
4. Watch the queue refresh. Once the upstream job succeeds, the report can run when Slurm allocates resources.

If the job still waits, check the [start estimate](../priority/). On **unreleased** builds, press <kbd>r</kbd> in the popup to update the cached reason and dependency.
