# Theme

The SongNotes look is bright punk on near-black ink: a vivid jade-teal fading into cobalt blue is the brand, hot magenta is the
accent (recording, danger) and electric yellow is the highlight (lit pads, on steps). m3talsmith picked the palette; these are the
exact tokens.

## One place

The tokens live in `crates/songnotes-theme` (no dependencies): colours as `0xRRGGBB`, plus radii, spacing, outline width and
text sizes. Everything else reads them:

- The desktop window (`drummachine-desktop`) names them for what they do (`PAD_LIT = theme::LIT`), and picks text with
  `theme::text_on(fill)` (ink on jade, magenta and yellow; white elsewhere).
- The phone app reads `app/lib/theme/tokens.dart`, generated from the crate (`kInk`, `kLit`, …), and `app/lib/theme/theme.dart`
  builds the Material theme from them.
- The controller, monitor and collab repos carry an identical copy of the crate in `vendor/songnotes-theme` (and collab its
  generated Dart).

To change a colour: edit the crate, then `scripts/theme/sync.sh ../controller ../monitor ../collab` (from this repo, with the
sibling repos beside it) rewrites this app's Dart, the copies and their Dart. The crate's tests fail in any repo whose Dart is stale.

| Token (Dart; Rust is `INK` for `kInk`) | Value | For |
|---|---|---|
| `kJade` | `#00C8A0` | brand start, playhead, focus |
| `kCobalt` | `#0A5FD0` | brand end, on buttons, selection |
| `kTealBlue` | `#0594B8` | brand gradient middle |
| `kMagenta` | `#FF1070` | accent: recording, danger |
| `kYellow` | `#FFE600` | highlight: lit pads, on steps |
| `kInk` | `#0A0D14` | window background |
| `kBar` | `#111623` | title bar |
| `kPanel` | `#141B2A` | panels and cards |
| `kSurface` | `#1D2638` | buttons, pads, fields at rest |
| `kSurfaceHi` | `#2A3550` | raised or hovered surface |
| `kStepOff` | `#1A2232` | off step |
| `kStepOffAlt` | `#242E44` | off step, every other beat |
| `kGate` | `#0F3A40` | gate pad at rest |
| `kLine` | `#2C3854` | lines and borders |
| `kField` | `#0E1A2C` | an open typed field |
| `kWarnSurface` | `#332C00` | warning strip |
| `kRule` | `#4A5878` | beat lines, field borders |
| `kOkSurface` | `#0B4A3C` | allowed or confirmed surface |
| `kRecSurface` | `#3D0B24` | surface armed for recording |
| `kText` | `#FFFFFF` | text |
| `kTextDim` | `#A8B6CC` | secondary text |
| `kTextOnBright` | `#0A0D14` | text on jade, magenta, yellow |
| `kAccentOn` | `#0A5FD0` | on button, selected |
| `kRec` | `#FF1070` | recording, destructive |
| `kLit` | `#FFE600` | sounding pad, on step |
| `kPlayhead` | `#00C8A0` | playhead, focus ring |
| `kClip` | `#0A5FD0` | arrangement clip |
| `kWarn` | `#FFE600` | warning |

## Contrast

WCAG 2 ratios, checked by the crate's tests: text at least 4.5:1 on everything it sits on, controls (a lit pad against a pad at
rest, an on step against an off step, the playhead, the focus ring, Rec) at least 3:1 against their neighbours. Magenta is used as
text only on the background, bar, panels and fields (4.6:1 and up; on a button surface it is 4.0:1, fine for an icon, not for text).
White on magenta is 3.8:1, so magenta and yellow and jade fills carry ink text. `cargo run -p songnotes-theme --example contrast`:

```
on              TEXT     DIM     INK    JADE MAGENTA  YELLOW
INK            19.43    9.47    1.00    9.04    5.15   15.34
BAR            18.06    8.80    1.08    8.40    4.78   14.25
PANEL          17.21    8.38    1.13    8.01    4.56   13.58
SURFACE        15.15    7.38    1.28    7.05    4.01   11.95
SURFACE_HI     12.18    5.93    1.60    5.67    3.23    9.61
STEP_OFF       15.92    7.76    1.22    7.41    4.22   12.57
GATE           12.36    6.02    1.57    5.75    3.27    9.75
FIELD          17.46    8.50    1.11    8.12    4.62   13.78
COBALT          5.90    2.87    3.30    2.74    1.56    4.65
JADE            2.15    1.05    9.04    1.00    1.76    1.70
MAGENTA         3.78    1.84    5.15    1.76    1.00    2.98
YELLOW          1.27    1.62   15.34    1.70    2.98    1.00
```

## Logo slot

Each SongNotes app has its own `branding/icon.svg`: a near-black ink rounded square, logo F's smooth jade-to-cobalt loop ring with a magenta stripe, and a centre glyph for that app (this one is a 2x2 pad grid in magenta and yellow). `icon-foreground.svg` is the same ring and glyph on a transparent field, scaled into the Android adaptive-icon safe zone, with an ink background layer. The shared brand mark (a note in the ring) is `logo-white.svg` and `logo-black.svg`. The theme sync script does not copy icons. See `branding/README.md`.
