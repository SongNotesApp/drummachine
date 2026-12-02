# Spikes 5 and 6: GPUI hotkeys and a chromeless window

Throwaway. Results: [docs/spikes/gpui-window.md](../../docs/spikes/gpui-window.md).

GUI runs happen only in a virtual display (never on the live desktop):

```sh
export CARGO_TARGET_DIR=/path/to/scratch
cargo build --release                         # gpui from Zed git, rev 703b5ac (the same as Morph, Bragi, Cortex; see the doc)
scripts/run-xvfb.sh OUT_DIR                   # Xvfb + openbox + private PipeWire, xdotool-driven checks and screenshots
DRIVE_MODE=tiling FAKE_DESKTOP=Hyprland scripts/run-xvfb.sh OUT_DIR   # close-only check
WM=xfwm4 scripts/run-xvfb.sh OUT_DIR          # xfwm4 (own compositor, _GTK_FRAME_EXTENTS): the chromeless case on X11
scripts/build-vptr.sh && scripts/run-labwc.sh OUT_DIR   # private headless labwc + lavapipe: keys (wtype) and pointer (tools/vptr)
scripts/run-weston.sh OUT_DIR 6               # native Wayland in a private headless weston (opens the window; no input)
```

The binary refuses to start if WAYLAND_DISPLAY is set (unless it equals the private weston's socket) or DISPLAY is `:0`, `:1` or unset.
