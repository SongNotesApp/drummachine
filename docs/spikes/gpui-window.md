# Spikes 5 and 6: GPUI hotkeys and a chromeless window on alien-blue

Date: 2 Dec 2026. Code: [spikes/gpui-window](../../spikes/gpui-window). Data: [data/gpui-window](data/gpui-window).
GPUI is `gpui` 0.2.2 from crates.io (the plan's rule: no git dependency). All runs were in a virtual display (Xvfb with openbox, or a
private headless weston), with `env -i`, a private runtime directory and no inherited `DISPLAY` or `WAYLAND_DISPLAY`. I checked the
app's `/proc/<pid>/environ` in each run (see the `## app pid` blocks in the logs). Nothing opened on the live desktop.

## Verdicts

| Spike | Result |
| --- | --- |
| 5. Hotkey input path | **PASS with two things the app must handle.** Key-down and key-up arrive, chords work, modifiers arrive, and key-to-sound measured 5.5 to 10.5 ms at a 256-frame buffer and 1.4 to 2.5 ms at 64 frames (private PipeWire, no real device). But **on X11 the held-repeat flag is always false**, and **a key-up can name a different key than its key-down when a modifier changes in between** (a stuck key). |
| 6. Chromeless window | **PARTLY VERIFIED, needs-decision on how to finish.** The app-drawn bar, resize edges, move, resize, maximize and restore, double-click maximize, minimize and close all work on X11 under openbox. Close-only under a tiling window manager works (detected from the environment). But **on X11 GPUI only drops the system frame when a compositor is present**, and **on Wayland I could open the window but not drive it** (no compositor I can run here injects input). Hyprland itself was not tested. |

## Spike 5 details (X11, Xvfb, driven by xdotool)

Events: every key-down, key-up and modifier change prints one line ([log](data/gpui-window/xvfb-openbox-buffer256.log)).

- **Key-down and key-up delivery:** both arrive for each tap, with `key` (for example `"a"`, `";"`, `"space"`) and `key_char`.
  Modifiers arrive as separate events (`ctrl`, `shift`, `alt`). With ctrl held `key_char` is empty.
- **Several keys at once:** a, s, d and f held together gave four key-downs and four key-ups in any release order. Pads lit
  together (screenshot [xvfb-02-chord.png](data/gpui-window/xvfb-02-chord.png)).
- **Held repeat:** a key held for 1.2 s produced 14 more key-downs (X's autorepeat, about 40 ms apart after 660 ms), **all with
  `is_held = false`**. GPUI's X11 backend sets it to false in every case (`platform/linux/x11/client.rs:1049`). Its Wayland backend
  generates repeats itself and sets `is_held = true` (`wayland/client.rs:1365`; read from the source, not run, see below). So the app
  must not trust the flag. The spike keeps a set of pressed keys and treats a key-down for a key already in the set as a repeat: that suppressed
  all 14 repeats and sounded the pad once.
- **A modifier changing between down and up breaks the key name.** Under a Czech layout, pressing the digit-row key gave
  `key-down key="4"` (shift was down) and then `key-up key="ccaron"` (shift already released). The pressed set kept `"4"` forever
  (a stuck pad). GPUI exposes no physical scan code, so the app has to guard against it: release everything on focus loss, and on a
  key-up whose key is not in the set, also release any key whose down came with a different modifier state. Plain keys with no
  modifier were fine, which is why the plan's "plain keys only" binding rule is right and the stuck-key guard is still needed.
  This also confirms the plan's remark that layouts need presets, not scan codes.
- **Key-to-sound latency** (key-down handler in GPUI to the first sample in the audio callback, plus the output latency cpal reports,
  to a null sink in a private PipeWire; there was no real sound device and no real-time scheduling, so a real device adds its own latency):

  | Buffer | Handler to callback mean / p95 / max | Device after callback | Total mean / min / p95 / max |
  | --- | --- | --- | --- |
  | 256 frames (5.33 ms) | 2.86 / 4.76 / 5.12 ms | 5.33 ms | 8.19 / 5.45 / 10.09 / 10.45 ms (n=46) |
  | 64 frames (1.33 ms) | 0.49 / 1.06 / 1.20 ms | 1.33 ms | 1.82 / 1.37 / 2.40 / 2.53 ms (n=46) |

  The handler-to-callback time is spread evenly over one buffer, as expected: the input path itself adds well under a millisecond.
  From `xdotool` being invoked to GPUI's handler took 2.1 to 10.3 ms (mean 4.5), but that includes spawning the xdotool process, so it is
  an upper bound for the X server and GPUI event path.
- **Not tested:** the Wayland keyboard path (there is no way to inject keys into the compositors I can run: weston refuses
  `wtype`, "Compositor does not support the virtual keyboard protocol"), a real keyboard's rollover and ghosting, and key-to-sound on real hardware.

## Spike 6 details

The window is `titlebar: None` with `WindowDecorations::Client`. It draws its own 32 px bar (the drag region), minimize, maximize and
close controls, and eight resize edges. On X11 under openbox every call below worked ([log](data/gpui-window/xvfb-openbox-buffer256.log)):

| Check | Result |
| --- | --- |
| Drag region (press, then move) | moved the window by 110 x 75 px; `start_window_move` |
| Right edge and bottom edge resize | 640 x 360 became 740 x 360, then 740 x 420; `start_window_resize` |
| Maximize button, then again | 1280 x 781 with both `_NET_WM_STATE_MAXIMIZED` flags, then back to 740 x 420 at the old position; `zoom_window` toggles |
| Double click on the bar | maximizes, and again restores |
| Minimize button | `_NET_WM_STATE_HIDDEN`, WM state Iconic; reactivating restored it |
| Close button | the process exited |
| Tiling window manager detected | with `XDG_CURRENT_DESKTOP=Hyprland` only the close button was drawn, and clicks where minimize and maximize sit started no control ([log](data/gpui-window/xvfb-tiling-detected.log), [screenshot](data/gpui-window/xvfb-05-tiling.png)) |

Things the real app must do, learned on the way:

1. **Start the move on the first drag motion, not on press.** The window-manager move grabs the pointer, so a press that starts it
   swallows the second press of a double click (the first version never saw a double click). Put the motion listener on the root
   element, not the bar: a quick drag leaves the 32 px bar before the first motion event.
2. **The control buttons must stop propagation**, or their press also reaches the bar and starts a move.
3. **GPUI does not tell you "tiled" on X11 or from the desktop name.** I detect it from `XDG_CURRENT_DESKTOP`, `HYPRLAND_INSTANCE_SIGNATURE`, `SWAYSOCK`,
   `I3SOCK` and `NIRI_SOCKET`, as the shared rules say. `Decorations::Client { tiling }` also reports tiled edges on Wayland, which is a
   second signal (not exercised here).
4. `window.window_decorations()` and `is_maximized()` work as state to show in the bar.

What is not fully verified:

- **Chromeless on X11 needs a compositor.** In Xvfb with openbox and no compositor, GPUI reported `decorations=server` and openbox drew its
  title bar above the app's own bar ([screenshot](data/gpui-window/xvfb-01-start.png)). GPUI's X11 backend only lets a window go
  client-side when a compositor is present and the window manager supports `_GTK_FRAME_EXTENTS` (`x11/client.rs:355`). No compositor
  (picom, xcompmgr) is installed here, and the rules say to ask before installing, so I did not. The controls above ran with the
  window manager's frame also showing.
- **Wayland:** the window opens and reports `decorations=client` with no tiled edges in a private headless weston
  ([log](data/gpui-window/weston-wayland.log)). That needed weston's GL renderer on the NVIDIA GPU (offscreen, nothing visible); weston's pixman renderer
  failed with GPUI's `Failed to create surface: PlatformNotSupported`, and with no seat GPUI panics. There is no software Vulkan driver (lavapipe) installed, so a GPU-less CI runner
  would need one. I could not drive move, resize, maximize, minimize or close on Wayland, because no compositor here accepts injected input.
- **Hyprland:** not tested. It is the plan's main target. Hyprland 0.56.2 is installed, and the live session runs it. I tried a second, private instance
  (`env -i`, a private runtime directory, `AQ_BACKENDS=headless`). It did not take the headless backend: it tried DRM through libseat first (logind answered
  "Device or resource busy", so it could not take the live seat) and then aborted with "no allocator available". Nothing changed in the live session (its Hyprland process kept running).
  I did not retry, because a misconfigured second Hyprland near the live seat is a risk to Michael's desktop, and I removed the script. Michael
  needs to check chromeless on Hyprland himself, or say how a headless Hyprland is to be run.

## Build finding: the crates.io build breaks on a new lockfile

`gpui` 0.2.2 pulls `xattr` 0.2.3, which uses `libc::ENOATTR`. libc 0.2.190 and later removed it on Linux, and `mio` 1.2.5 needs
libc 0.2.190 or later, so a fresh `cargo build` fails in `xattr`. The spike's Cargo.lock pins `libc` 0.2.189 and `mio` 1.2.4 and builds.
`weirdnet-chart` has libc 0.2.189 locked, which is why it still builds. The real app needs the same two pins (or a newer gpui) until `xattr` is fixed.
Also, Morph, Bragi and Cortex use GPUI from a pinned Zed git revision, which conflicts with the plan's "crates.io, no git dependency" rule
(taken from weirdnet-chart's AGENTS.md). That is a needs-decision for Michael: crates.io 0.2.2 (older, limited Linux window API, pins needed) or the
Zed commit the other apps use (newer, wgpu, but a git dependency and not publishable).

## Needs a decision

1. GPUI source for the drum machine: crates.io 0.2.2 with the two pins, or the pinned Zed revision the other WeirdBrains apps use.
2. May I install a compositor (`picom` or `xcompmgr`) and a software Vulkan driver (`vulkan-swrast`, lavapipe) to finish the X11 and Wayland checks
   in a virtual display? Or should Michael check chromeless on Hyprland himself?
3. The stuck-key rule from the Czech case (release on focus loss and on a changed modifier state), to put into the engine's hotkey module.
