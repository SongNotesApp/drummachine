//! Throwaway spike for P0 spikes 5 and 6: hotkeys and a chromeless window in GPUI (crates.io 0.2.2).
//!
//! Spike 5: key-down and key-up delivery, the held-repeat flag, several keys at once, and key-to-sound latency
//! (handler to audio callback, plus the device latency cpal reports). Every event prints one line.
//! Spike 6: a client-decorated window with its own drag region, resize edges, minimize, maximize and restore and
//! close, and close-only when a tiling window manager is detected.
//!
//! Only run it in a virtual display (see scripts/run-xvfb.sh). It refuses to start unless DISPLAY is a virtual one.

use gpui::{
    App, Application, Bounds, Context, CursorStyle, Decorations, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    KeyUpEvent, ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Render, ResizeEdge, SharedString,
    Styled, Window, WindowBounds, WindowDecorations, WindowOptions, div, prelude::*, px, rgb, size,
};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static START: OnceLock<Instant> = OnceLock::new();
fn mono_ns() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_nanos() as u64 + 1
}
fn wall_ns() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos())
}

const PADS: [&str; 8] = ["a", "s", "d", "f", "j", "k", "l", ";"];

/// Shared with the audio callback. The callback only reads and writes atomics.
#[derive(Default)]
struct Latency {
    trigger_seq: AtomicU64,
    trigger_ns: AtomicU64,
    heard_seq: AtomicU64,
    heard_ns: AtomicU64,
    device_ns: AtomicU64,
}

fn start_audio(lat: Arc<Latency>) -> anyhow::Result<cpal::Stream> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{BufferSize, HostId, StreamConfig};
    let host = cpal::host_from_id(HostId::PipeWire)?;
    let id = "pipewire:dm-null-sink".parse().map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let dev = host.device_by_id(&id).ok_or_else(|| anyhow::anyhow!("no null sink"))?;
    let buffer: u32 = std::env::var("SPIKE_BUFFER").ok().and_then(|s| s.parse().ok()).unwrap_or(256);
    let cfg = StreamConfig { channels: 2, sample_rate: 48_000, buffer_size: BufferSize::Fixed(buffer) };
    let mut seen = 0u64;
    let mut left = 0usize;
    let mut phase = 0f32;
    let stream = dev.build_output_stream(
        cfg,
        move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
            let now = mono_ns();
            let seq = lat.trigger_seq.load(Relaxed);
            if seq != seen {
                seen = seq;
                left = 480; // 10 ms click
                let ts = info.timestamp();
                let dev_ns = ts.playback.duration_since(ts.callback).as_nanos() as u64;
                lat.device_ns.store(dev_ns, Relaxed);
                lat.heard_ns.store(now, Relaxed);
                lat.heard_seq.store(seq, Relaxed);
            }
            for f in data.chunks_mut(2) {
                let v = if left > 0 {
                    left -= 1;
                    phase += 1000.0 / 48_000.0;
                    (phase * std::f32::consts::TAU).sin() * 0.5
                } else {
                    0.0
                };
                f.fill(v);
            }
        },
        |e| eprintln!("audio error: {e}"),
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

fn tiling_wm_detected() -> bool {
    if std::env::var("SPIKE_FORCE_TILING").is_ok() {
        return true;
    }
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
    let tiling = ["hyprland", "sway", "i3", "bspwm", "niri", "river", "awesome", "dwm", "qtile", "xmonad", "herbstluftwm"];
    tiling.iter().any(|t| desktop.split(':').any(|d| d == *t))
        || std::env::var("HYPRLAND_INSTANCE_SIGNATURE").is_ok()
        || std::env::var("SWAYSOCK").is_ok()
        || std::env::var("I3SOCK").is_ok()
        || std::env::var("NIRI_SOCKET").is_ok()
}

struct Spike {
    focus: FocusHandle,
    held: BTreeSet<String>,
    tiling_wm: bool,
    lat: Arc<Latency>,
    last_status: String,
    bar_pressed: bool,
}

impl Focusable for Spike {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

const BAR: f32 = 32.0;
const EDGE: f32 = 6.0;

impl Spike {
    fn key_down(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        println!(
            "key-down wall_ns={} key={:?} key_char={:?} held={} ctrl={} shift={} alt={} platform={}",
            wall_ns(),
            k.key,
            k.key_char,
            ev.is_held,
            k.modifiers.control,
            k.modifiers.shift,
            k.modifiers.alt,
            k.modifiers.platform
        );
        // X11 never sets is_held (autorepeat arrives as more key-downs), so repeats are told apart by the pressed set.
        let fresh = self.held.insert(k.key.clone());
        println!("  pressed-set after down: {:?} fresh={}", self.held, fresh);
        if fresh {
            self.lat.trigger_ns.store(mono_ns(), Relaxed);
            self.lat.trigger_seq.fetch_add(1, Relaxed);
        }
        cx.notify();
    }
    fn key_up(&mut self, ev: &KeyUpEvent, cx: &mut Context<Self>) {
        println!("key-up   wall_ns={} key={:?} key_char={:?}", wall_ns(), ev.keystroke.key, ev.keystroke.key_char);
        let had = self.held.remove(&ev.keystroke.key);
        println!("  pressed-set after up: {:?} (key was in set: {})", self.held, had);
        cx.notify();
    }
    fn control(&self, label: &'static str, cx: &mut Context<Self>, act: fn(&mut Window, &mut App)) -> impl IntoElement {
        div()
            .id(label)
            .w(px(40.0))
            .h(px(BAR))
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(0xffffff))
            .hover(|s| s.bg(rgb(0x3a3f4b)))
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, cx.listener(move |_, _: &MouseDownEvent, window, cx| {
                println!("control {label}");
                cx.stop_propagation();
                act(window, cx);
            }))
            .child(label)
    }
    fn edge(&self, e: ResizeEdge, cx: &mut Context<Self>) -> impl IntoElement {
        let (cursor, base) = match e {
            ResizeEdge::Top | ResizeEdge::Bottom => (CursorStyle::ResizeUpDown, div().w_full().h(px(EDGE))),
            ResizeEdge::Left | ResizeEdge::Right => (CursorStyle::ResizeLeftRight, div().h_full().w(px(EDGE))),
            ResizeEdge::TopLeft | ResizeEdge::BottomRight => (CursorStyle::ResizeUpLeftDownRight, div().w(px(12.0)).h(px(12.0))),
            ResizeEdge::TopRight | ResizeEdge::BottomLeft => (CursorStyle::ResizeUpRightDownLeft, div().w(px(12.0)).h(px(12.0))),
        };
        let placed = match e {
            ResizeEdge::Top => base.top_0().left_0(),
            ResizeEdge::Bottom => base.bottom_0().left_0(),
            ResizeEdge::Left => base.left_0().top_0(),
            ResizeEdge::Right => base.right_0().top_0(),
            ResizeEdge::TopLeft => base.top_0().left_0(),
            ResizeEdge::TopRight => base.top_0().right_0(),
            ResizeEdge::BottomLeft => base.bottom_0().left_0(),
            ResizeEdge::BottomRight => base.bottom_0().right_0(),
        };
        placed
            .absolute()
            .cursor(cursor)
            .on_mouse_down(MouseButton::Left, cx.listener(move |_, _: &MouseDownEvent, window, _| {
                println!("resize-start {e:?}");
                window.start_window_resize(e);
            }))
    }
}

impl Render for Spike {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let decorations = match window.window_decorations() {
            Decorations::Server => "server".to_string(),
            Decorations::Client { tiling } => format!(
                "client tiling(t{} l{} r{} b{})",
                tiling.top as u8, tiling.left as u8, tiling.right as u8, tiling.bottom as u8
            ),
        };
        let status: SharedString = format!(
            "maximized={} bounds={:?} decorations={} tiling_wm={}",
            window.is_maximized(),
            window.bounds().size,
            decorations,
            self.tiling_wm
        )
        .into();
        if status != self.last_status {
            println!("window-state {status}");
            self.last_status = status.to_string();
        }
        let mut bar = div()
            .id("bar")
            .w_full()
            .h(px(BAR))
            .flex()
            .flex_row()
            .items_center()
            .bg(rgb(0x20232a))
            // A press on the bar must not start the window-manager move at once: on X11 the move grabs the pointer and
            // the second press of a double click never reaches the app. So the move starts on the first drag motion.
            .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, window, _| {
                println!("bar mouse-down click_count={}", ev.click_count);
                if ev.click_count == 2 {
                    println!("drag-region double-click: zoom");
                    this.bar_pressed = false;
                    window.zoom_window();
                } else {
                    this.bar_pressed = true;
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, _| this.bar_pressed = false))
            .child(div().flex_1().pl(px(12.0)).text_color(rgb(0x9aa3b2)).child("drummachine spike (chromeless)"));
        if !self.tiling_wm {
            bar = bar
                .child(self.control("min", cx, |w, _| w.minimize_window()))
                .child(self.control("max", cx, |w, _| w.zoom_window()));
        }
        bar = bar.child(self.control("close", cx, |_, cx| cx.quit()));

        let mut pads = div().flex().flex_row().gap_2().p_4();
        for p in PADS {
            let on = self.held.contains(p);
            pads = pads.child(
                div()
                    .w(px(64.0))
                    .h(px(64.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .bg(rgb(if on { 0xe0a030 } else { 0x2b303b }))
                    .text_color(rgb(0xffffff))
                    .child(p),
            );
        }
        let edges = [
            ResizeEdge::Top, ResizeEdge::Bottom, ResizeEdge::Left, ResizeEdge::Right,
            ResizeEdge::TopLeft, ResizeEdge::TopRight, ResizeEdge::BottomLeft, ResizeEdge::BottomRight,
        ];
        let mut root = div()
            .id("root")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.key_down(ev, cx)))
            .on_key_up(cx.listener(|this, ev: &KeyUpEvent, _, cx| this.key_up(ev, cx)))
            // On the root, not the bar: a fast drag leaves the bar before the first motion event arrives.
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, _| {
                if this.bar_pressed && ev.pressed_button == Some(MouseButton::Left) {
                    this.bar_pressed = false;
                    println!("drag-region start-move");
                    window.start_window_move();
                }
            }))
            .on_modifiers_changed(cx.listener(|_, ev: &ModifiersChangedEvent, _, _| {
                println!(
                    "modifiers wall_ns={} ctrl={} shift={} alt={}",
                    wall_ns(),
                    ev.modifiers.control,
                    ev.modifiers.shift,
                    ev.modifiers.alt
                )
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(0x16181d))
            .child(bar)
            .child(pads)
            .child(div().p_4().text_color(rgb(0x9aa3b2)).child(status));
        if !window.is_maximized() {
            for e in edges {
                root = root.child(self.edge(e, cx));
            }
        }
        root
    }
}

fn main() -> anyhow::Result<()> {
    let display = std::env::var("DISPLAY").unwrap_or_default();
    if let Ok(w) = std::env::var("WAYLAND_DISPLAY")
        && std::env::var("SPIKE_ALLOW_WAYLAND").ok().as_deref() != Some(w.as_str())
    {
        anyhow::bail!("refusing to run: WAYLAND_DISPLAY is set. Use scripts/run-xvfb.sh");
    }
    if std::env::var("WAYLAND_DISPLAY").is_err() && matches!(display.as_str(), "" | ":0" | ":1") {
        anyhow::bail!("refusing to run: DISPLAY={display:?} is not a virtual server. Use scripts/run-xvfb.sh");
    }
    START.get_or_init(Instant::now);
    let lat = Arc::new(Latency::default());
    let _stream = match std::env::var("PIPEWIRE_RUNTIME_DIR").map(|d| d.starts_with("/tmp/dm-pw.")) {
        Ok(true) => match start_audio(lat.clone()) {
            Ok(s) => {
                println!("audio: cpal PipeWire private null sink");
                Some(s)
            }
            Err(e) => {
                println!("audio: unavailable ({e})");
                None
            }
        },
        _ => {
            println!("audio: off (no private PipeWire)");
            None
        }
    };
    {
        let lat = lat.clone();
        std::thread::spawn(move || {
            let mut printed = 0;
            loop {
                std::thread::sleep(Duration::from_micros(500));
                let h = lat.heard_seq.load(Relaxed);
                if h != printed {
                    printed = h;
                    let (t, hd, dv) = (lat.trigger_ns.load(Relaxed), lat.heard_ns.load(Relaxed), lat.device_ns.load(Relaxed));
                    println!(
                        "key-to-sound seq={h} handler_to_callback_ms={:.2} device_after_callback_ms={:.2} total_ms={:.2}",
                        hd.saturating_sub(t) as f64 / 1e6,
                        dv as f64 / 1e6,
                        (hd.saturating_sub(t) + dv) as f64 / 1e6
                    );
                }
            }
        });
    }
    if let Some(ms) = std::env::var("SPIKE_EXIT_AFTER_MS").ok().and_then(|s| s.parse::<u64>().ok()) {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            println!("exit after {ms} ms");
            std::process::exit(0);
        });
    }
    let tiling = tiling_wm_detected();
    println!("tiling window manager detected: {tiling}");
    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(640.0), px(360.0)), cx);
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            window_decorations: Some(WindowDecorations::Client),
            window_min_size: Some(size(px(320.0), px(200.0))),
            app_id: Some("org.songnotes.drummachine.spike".into()),
            ..Default::default()
        };
        cx.open_window(opts, |window, cx| {
            let view = cx.new(|cx| Spike {
                focus: cx.focus_handle(),
                held: BTreeSet::new(),
                tiling_wm: tiling,
                lat,
                last_status: String::new(),
                bar_pressed: false,
            });
            window.focus(&view.focus_handle(cx));
            window.set_window_title("drummachine spike");
            view
        })
        .expect("open window");
        cx.activate(true);
        println!("window opened");
    });
    Ok(())
}
