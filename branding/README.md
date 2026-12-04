# Logo slot

`icon.svg` is this app's launcher and title-bar icon: a near-black ink rounded square, logo F's smooth jade-to-cobalt
(`#00C8A0` to `#0A5FD0`) loop ring with a magenta (`#FF1070`) stripe, and a 2x2 pad grid in magenta and yellow (`#FFE600`)
in the centre. Replace it and run `scripts/branding/apply-icon.sh`.

- Desktop: the title bar draws `icon.svg` (embedded at build time) before the window title.
- Linux packaging: `scripts/dist-linux.sh` installs `icon.svg` as the scalable app icon and renders the 48, 128 and 256 px PNGs from it.
- Android: `scripts/branding/apply-icon.sh` renders the legacy launcher plates (`mipmap-*/ic_launcher.png`) from `icon.svg`, and
  the adaptive-icon foreground (`mipmap-*/ic_launcher_foreground.png`) from `icon-foreground.svg` (ring and glyph on a transparent
  field, scaled into the safe zone). The background layer is ink (`#0A0D14`).

The shared SongNotes logo (a loop ring with a note) lives beside the app icon and is not used as this app's launcher:
`logo-white.svg` (black note on white) and `logo-black.svg` (white note on ink). The colours are the theme tokens in
`crates/songnotes-theme`. The theme sync script does not copy icons: each SongNotes app keeps its own `branding/icon.svg`.
