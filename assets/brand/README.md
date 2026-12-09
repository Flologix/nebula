# Nebula brand assets

- `nebula-mark.svg`: the logo, a ringed planet, flat, on no background (the web, the README, Settings › About).
  `app/public/nebula.svg` is a copy.
- `nebula-icon.svg`: the logo on its deep-space tile, the app icon. The icons in `app/src-tauri/icons` are made from
  `nebula-icon-1024.png` (`rsvg-convert -w 1024 -h 1024 nebula-icon.svg -o nebula-icon-1024.png`, then
  `cd app && npx tauri icon ../assets/brand/nebula-icon-1024.png -o src-tauri/icons` and delete the `android/` and
  `ios/` folders it adds).
- `nebula-ascii.py`: the logo in colored ASCII, from `nebula-mark.svg`: `nebula-logo.ans` for a terminal
  (`cat assets/brand/nebula-logo.ans`), `nebula-ascii.svg` for the README, and `nebula-ascii.json`, whose rows are
  pasted into `app/src/lib/brand.ts` for Settings › About.
- `nebula-banner.png`: the README banner, 2560×800, rendered from `nebula-banner.html` in headless Chromium at 2× with
  the Jost and IBM Plex Mono fonts from `app/node_modules/@fontsource` and `nebula-mark.svg` copied beside it.
- Colors: the ring blue `#3b82f6` → violet `#8b5cf6` → magenta `#ec4899`, the planet `#a78bfa` → `#7c3aed`, deep
  space `#0c0a1f`. The app's Nebula theme is `:root[data-theme="nebula"]` in `app/src/styles.css`. Marv, the agent,
  keeps its own yellow and cyan.

The name and logo are FlologixAI's trademarks (see [TRADEMARKS.md](../../TRADEMARKS.md)).
