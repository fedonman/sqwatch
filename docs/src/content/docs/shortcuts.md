---
title: Keyboard shortcuts
description: Look up shortcuts by the panel that has focus, including navigation, filtering, copying and cancellation.
tableOfContents: true
---

Press <kbd>?</kbd> in sqwatch for help. **Focus matters.** For example, <kbd>Ctrl+C</kbd> opens the column dialog in the table and copies text in a file panel.

## Navigation

| Key | Action |
| --- | --- |
| <kbd>Tab</kbd> / <kbd>Shift+Tab</kbd> | Focus the next or previous visible panel |
| <kbd>Esc</kbd> | Leave the current panel or dialog. **Quit** from the job table |
| <kbd>Ctrl+W</kbd> | Choose [visible panels](../panels/) outside a text edit |
| <kbd>[</kbd> / <kbd>]</kbd> | Narrow or widen the table |
| <kbd>−</kbd> / <kbd>+</kbd> | Shorten or lengthen the refresh interval |

## Job table

| Key | Action |
| --- | --- |
| <kbd>↑</kbd> / <kbd>↓</kbd> | Move between jobs |
| <kbd>Enter</kbd> | Open [job details](../priority/). Press again or use Esc to close |
| <kbd>g</kbd> | Group or expand [job arrays](../arrays/) |
| <kbd>Ctrl+C</kbd> | Choose columns and sort order |
| <kbd>Space</kbd> / <kbd>Ctrl+A</kbd> | Toggle marks on the current row or all rows |
| <kbd>Ctrl+X</kbd> | Review [cancellation targets](../cancel/) before confirming |

**Unreleased** · Press <kbd>i</kbd> to copy marked IDs in order, separated by commas, or the focused ID if nothing is marked. Groups contribute parent IDs. In the details popup, press <kbd>r</kbd> to refresh the job snapshot.

## Filters

| Key | Action |
| --- | --- |
| <kbd>Enter</kbd> | Start or apply a text edit, or toggle a checkbox |
| <kbd>Space</kbd> | Toggle a checkbox |
| <kbd>Ctrl+U</kbd> / <kbd>Ctrl+W</kbd> | Clear a field or delete the previous word while editing |
| <kbd>Esc</kbd> | Discard the current text edit |
| <kbd>Ctrl+R</kbd> | Clear filters outside an edit |
| <kbd>Ctrl+S</kbd> | Save filters. On main this also applies the active edit |

## Columns and widgets

| Key | Action |
| --- | --- |
| <kbd>←</kbd> / <kbd>→</kbd> | Switch column lists |
| <kbd>Enter</kbd> | Add a column or sort key, reverse a sort, or toggle a widget |
| <kbd>Shift+↑</kbd> / <kbd>Shift+↓</kbd> | Reorder columns or sort priorities |
| <kbd>Del</kbd> | Remove a column, sort key or custom widget |
| <kbd>Ctrl+R</kbd> | Reset columns and sorting |
| <kbd>Ctrl+A</kbd> | Add a custom widget in the layout dialog |
| <kbd>Ctrl+S</kbd> | Save the current dialog’s settings |

## Script, log and custom panels

| Key | Action |
| --- | --- |
| <kbd>↑</kbd> / <kbd>↓</kbd> | Scroll by one line |
| <kbd>PageUp</kbd> / <kbd>PageDown</kbd> | Scroll ten lines. You can also use Ctrl+U or Ctrl+D |
| <kbd>Shift+↑</kbd> / <kbd>Shift+↓</kbd> | Switch jobs without leaving the panel |
| <kbd>Ctrl+C</kbd> | [Copy the panel’s contents](../settings/#clipboard-over-ssh) |
| <kbd>f</kbd> | Toggle follow mode in a log or custom panel |
| <kbd>Home</kbd> / <kbd>End</kbd> | In a log or custom panel, stop at the top or follow the end |
