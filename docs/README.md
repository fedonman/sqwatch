# sqwatch documentation

Start with the [82-second tour](public/demos/overview.gif) or browse the [feature demos](public/demos/).

| Topic | Guides |
| --- | --- |
| Getting started | [Installation](src/content/docs/install.md) · [Live queue](src/content/docs/queue.md) · [Keyboard shortcuts](src/content/docs/shortcuts.md) |
| Managing jobs | [Filters](src/content/docs/filters.md) · [Columns and sorting](src/content/docs/sort.md) · [Arrays](src/content/docs/arrays.md) · [Cancellation](src/content/docs/cancel.md) |
| Scheduling | [Start estimates](src/content/docs/priority.md) · [Dependencies](src/content/docs/dependency.md) · [GPU requests](src/content/docs/gpu.md) · [Time remaining](src/content/docs/time.md) |
| Output | [Scripts](src/content/docs/scripts.md) · [Live logs](src/content/docs/logs.md) · [Custom files](src/content/docs/metrics.md) |
| Preferences | [Panels](src/content/docs/panels.md) · [Panel width](src/content/docs/resize.md) · [Settings and clipboard](src/content/docs/settings.md) |

## Run the site

Use Node.js 24 and npm. From this directory, run the following commands.

```sh
npm ci
npm run dev
```

Open the local address printed by Astro, including `/sqwatch/`. To test the full site with Pagefind search, run a production build.

```sh
npm run check
npm run build
npm run preview
```

## Edit a guide

Edit Markdown in [src/content/docs](src/content/docs/) and list new pages in [astro.config.mjs](astro.config.mjs). Each illustrated guide has a `demo` in its frontmatter. Set `name` to the GIF filename without its extension, `frame` to a zero-based preview frame and `alt` to a short description of the task and result.

The original GIFs from `announcements/general-v2/media/` are in `public/demos/`. The build reads their durations and generates still previews. The site only loads an animation when a reader starts it.

## Publish

The [Documentation workflow](../.github/workflows/docs.yml) checks and builds changes on pull requests. To publish at [fedonman.github.io/sqwatch](https://fedonman.github.io/sqwatch/), select **GitHub Actions** under **Settings → Pages → Build and deployment**. Run **Documentation** on `main` for the first deployment. Subsequent documentation changes on `main` deploy automatically.
