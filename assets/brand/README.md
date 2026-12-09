# Nebula brand assets

- `nebula-mark.svg`: the logo, a ringed core in a cloud. The app icons (`app/src-tauri/icons`) are made from
  `nebula-mark-1024.png` with `cd app && npx tauri icon ../assets/brand/nebula-mark-1024.png -o src-tauri/icons`
  (then delete the `android/` and `ios/` folders it adds); `app/public/nebula.svg` is a copy of the SVG.
- `nebula-banner.png`: the README banner, 2560×800, rendered from `nebula-banner.html` in headless Chromium at 2× with
  the Jost and IBM Plex Mono fonts from `app/node_modules/@fontsource` copied beside it.
- Colors: deep space `#0c0a1f`, violet `#a855f7`, blue `#3b82f6`, magenta `#ec4899`, the core `#e0f2ff`. The app's
  Nebula theme is `:root[data-theme="nebula"]` in `app/src/styles.css`.

The name and logo are FlologixAI's trademarks (see [TRADEMARKS.md](../../TRADEMARKS.md)).
