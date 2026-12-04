# Spikes 5 and 6: GPUI hotkeys and a chromeless window on the build machine

Date: 2 Dec 2026 (first runs), updated 2 Dec 2026 after m3talsmith's decisions. Code: [spikes/gpui-window](../../spikes/gpui-window). Data: [data/gpui-window](data/gpui-window).

**GPUI source (decided): the Zed git revision `703b5ac3f4ffe1e87a073123ae56e22f72f095c4`**, the same one Morph, Bragi and Cortex pin
(`gpui` and `gpui_platform` with features `font-kit`, `wayland`, `x11`). m3talsmith's call: "Pin to Zed, they're the main drivers." The crates.io 0.2.2
build and its `libc`/`mio` pins are gone. The spike's `Cargo.lock` started from Bragi's lock so the versions match. Bump the revision
on purpose, together with the other apps, and change it here and in the workspace `Cargo.toml` when the app crate lands. Two API differences
from 0.2.2: the application comes from `gpui_platform::application()`, and `Window::focus` takes `cx` as a second argument.
Morph also carries a patched `gpui_linux` (hardware keycodes for its web views) and a patched `libp2p-swarm`. The drum machine does not
need the first; the second is needed only once `weirdnet-net` is linked into the desktop crate (`third_party/README.md` in Bragi says why).

The first runs (section "Spike 5 details" and the first table of "Spike 6 details") used `gpui` 0.2.2 from crates.io; the second round (section
"Follow-up runs after the decisions") used the Zed pin. All runs were in a virtual display (Xvfb with openbox or xfwm4, or a
private headless weston or labwc), with `env -i`, a private runtime directory and no inherited `DISPLAY` or `WAYLAND_DISPLAY`. I checked the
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
  I did not retry, because a misconfigured second Hyprland near the live seat is a risk to m3talsmith's desktop, and I removed the script. m3talsmith
  needs to check chromeless on Hyprland himself, or say how a headless Hyprland is to be run.

## Build finding (superseded by the Zed pin)

With `gpui` 0.2.2 from crates.io, `xattr` 0.2.3 used `libc::ENOATTR`, which libc 0.2.190 removed, and `mio` 1.2.5 needs libc 0.2.190, so a fresh lock failed
and the spike pinned `libc` 0.2.189 and `mio` 1.2.4. That is no longer needed since the spike moved to the Zed pin, whose lock builds as is.

## Follow-up runs after the decisions (Zed pin, compositor, software Vulkan)

Installed on the build machine with m3talsmith's approval ("You can install what you need to test"): `picom`, `vulkan-swrast` (lavapipe), `xfwm4` and `xfconf`,
`labwc`, `meson` (to build `wlrctl`, which turned out not to be needed) and `wlrctl` (built in `$TOOLS`, unused by the final scripts). Still virtual displays only.

| Check | Result |
| --- | --- |
| X11 with picom and openbox | **no change**: `decorations=server`. picom is running, but openbox 3.6.1 does not advertise `_GTK_FRAME_EXTENTS` in `_NET_SUPPORTED`, which GPUI also needs ([xfwm4 log](data/gpui-window/xvfb-xfwm4-compositor.log) has the working case). GPUI's compositor test (`check_compositor_present`) is also satisfied by any window manager, so the real condition is the window manager hint. |
| **X11 with xfwm4 (its own compositor)** | **PASS**: `decorations=client` from the start, the window is at 0,0 with no system frame, and the app-drawn bar, drag (moved by 110 x 75), right and bottom edge resize (640 x 360 to 740 x 420), maximize and restore, double-click maximize and restore, minimize and re-activate, and close all work ([log](data/gpui-window/xvfb-xfwm4-compositor.log)). Maximized reports `tiling(t1 l1 r1 b1)`. |
| **Wayland with labwc (headless, floating)** | **PASS** with GPUI on lavapipe: `decorations=client`; drag (moved 120 x 80), right and bottom edge resize (to 740 x 420), maximize (1280 x 720) and restore, double-click maximize and restore, minimize (compositor reports the minimized state) and focus again, and close ([log](data/gpui-window/wayland-labwc-lavapipe.log)). |
| **Wayland keyboard path** (wtype into labwc's virtual keyboard) | **PASS**: key-down and key-up for taps, chords and modifiers. A key held 1.2 s produced **15 repeats with `is_held = true`**: Wayland repeats are generated by GPUI and carry the flag, unlike X11, so the press-set rule is still the safe one for both ([log](data/gpui-window/wayland-labwc-lavapipe.log)). |
| Software Vulkan on a GPU-less runner | `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json` makes the Zed GPUI render in labwc (pixman). So CI can run the window checks with `vulkan-swrast`. |
| Hyprland | **Still not tested.** A private headless Hyprland failed earlier, and I did not retry it near the live seat. m3talsmith needs to check it on the live session, or accept labwc and xfwm4 as the stand-in. Hyprland is a tiling compositor: the close-only bar is the path that runs there, and it was checked by environment detection on X11 and by `tiling` flags (maximized shows `t1 l1 r1 b1` on both X11 and Wayland). |

The latency numbers above are from the crates.io build and were not re-measured on the Zed pin (the input path is the same code).
Scripts: `scripts/run-xvfb.sh` (`WM=xfwm4` or `COMPOSITOR=picom`), `scripts/run-labwc.sh` and `scripts/build-vptr.sh`.
`tools/vptr.c` drives one virtual pointer and refuses to run unless `XDG_RUNTIME_DIR` is a private `/tmp/dm-wl.*` directory (see the incident note below).

**Incident (disclosed):** the first run of `run-labwc.sh` called `vptr` without the private compositor's environment, so it inherited the live session's
`WAYLAND_DISPLAY` and sent a drag, several clicks and double clicks to the live Hyprland session for about 20 seconds (no keyboard input, no screenshots).
I found it when no events arrived in the test compositor. The script now unsets those variables and gives `vptr` an explicit environment, and `vptr`
refuses anything but a `/tmp/dm-wl.*` runtime directory. If something on the live desktop moved or was clicked between about 2:10 and 2:20 PM ET on 2 Dec, that was this.

## Needs a decision

1. Hyprland chromeless check: m3talsmith on the live session (the app is the spike, `scripts/` shows how it runs), or accept labwc and xfwm4 as enough for P2.
