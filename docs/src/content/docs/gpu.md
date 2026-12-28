---
title: Compare GPU requests
description: Show the GPU column and interpret the per-node resource request reported by Slurm.
sidebar:
  label: GPU requests
demo:
  name: gpu
  frame: 890
  alt: The GPU column shows that train_a requests two A100 GPUs per node and train_b requests four.
---

Use the **GPU** column to check how many GPUs each job requested per node.

1. From the table press <kbd>Ctrl+C</kbd>, then <kbd>←</kbd> to reach **Available Columns**.
2. Select **GPU** and press <kbd>Enter</kbd>. Move right to **Selected Columns**.
3. Use <kbd>Shift+↑</kbd> to move **GPU** next to **Name**. Press <kbd>Ctrl+S</kbd> to save, then <kbd>Esc</kbd> to close.

## Read the request

`gres:gpu:a100:2` means two A100 GPUs **per node**. The column shows the raw resource request from `squeue -o %b`. A dash means the field is empty.

To check where the request came from, [inspect the batch script](../scripts/) for GPU directives. To group similar jobs, [filter by partition](../filters/).
