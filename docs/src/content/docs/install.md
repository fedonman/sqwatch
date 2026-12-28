---
title: Install and run sqwatch
description: Choose a Linux or macOS binary, or install with Cargo. Open your first queue on a Slurm login node.
sidebar:
  label: Installation
---

Run sqwatch on a host that can query your Slurm cluster, usually a login node. Check that the Slurm commands are on your path.

```sh
command -v squeue scontrol sinfo scancel sacctmgr
```

If a command is missing, load your cluster’s Slurm environment first. The [priority breakdown](../priority/) also uses `sprio`. Install [bat](https://github.com/sharkdp/bat) for optional script highlighting.

## Install with Cargo

With Rust 1.90 or later, install the [published crate](https://crates.io/crates/sqwatch).

```sh
cargo install sqwatch
```

## Prebuilt binaries

Run `uname -sm` on the host where you’ll use sqwatch. Download the matching archive and `SHA256SUMS` from the [release page](https://github.com/fedonman/sqwatch/releases/latest) into an empty directory.

| Host | Archive target |
| --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-musl` |
| Linux aarch64 | `aarch64-unknown-linux-musl` |
| Darwin x86_64 | `x86_64-apple-darwin` |
| Darwin arm64 | `aarch64-apple-darwin` |

Verify the archive, then install the binary. On Linux you can substitute `sha256sum -c -` for `shasum -a 256 -c -`.

```sh
archive=$(echo sqwatch-*.tar.gz)
grep -F "  $archive" SHA256SUMS | shasum -a 256 -c - &&
  mkdir -p "$HOME/.local/bin" &&
  tar -xzf "$archive" -C "$HOME/.local/bin" sqwatch
export PATH="$HOME/.local/bin:$PATH"
```

## Open your first queue

```sh
sqwatch --version
sqwatch
```

Move with <kbd>↑</kbd> and <kbd>↓</kbd>. Press <kbd>Enter</kbd> for job details and <kbd>Esc</kbd> to return to the table. Press <kbd>?</kbd> for help. **Press <kbd>Esc</kbd> on the table to quit.**

The CLI accepts `--help` and `--version`. Set [filters](../filters/) inside the dashboard.

## Try unreleased features

These guides cover the [main branch](https://github.com/fedonman/sqwatch). Sections marked **Unreleased** describe features added after v0.4.0. To try them with Cargo, install from source.

```sh
cargo install --git https://github.com/fedonman/sqwatch.git --branch main sqwatch
```
