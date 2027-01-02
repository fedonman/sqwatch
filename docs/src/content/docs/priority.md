---
title: Check a pending job
description: Inspect start estimates, priority factors and the cached job details in the popup.
sidebar:
  label: Start estimates
demo:
  name: priority
  frame: 456
  alt: Fair-share contributes 29,623 of 41,823 points. Reopening job 7212 shows an earlier estimated start.
---

1. Highlight a **PENDING** job and press <kbd>Enter</kbd>. Check **Reason**. If it says **Dependency**, [look up the upstream job](../dependency/).
2. Read **Estimated start**. The scheduler can revise it. **No estimate yet** means Slurm hasn’t supplied a time.
3. Compare weighted priority factors for each partition. In the demo, fair-share contributes most of the score.
4. Close with <kbd>Esc</kbd> and reopen to check scheduling again. Queue refreshes skip these lookups.

## Refresh job details

Press <kbd>r</kbd> to refresh the cached `scontrol show job` details. The script and log panels follow any changed paths. If the job is still pending, close and reopen the popup to update the estimate and priority factors.

## Missing results

The estimate comes from `squeue --start`. The breakdown requires `sprio` and Slurm’s multifactor priority plugin. For an array task, sqwatch needs the numeric ID from the start lookup to check priority. A compressed range gets neither lookup.
