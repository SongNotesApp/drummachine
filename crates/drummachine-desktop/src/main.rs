//! SongNotes drum machine, desktop. `drummachine [--project DIR]`; with no project it opens the starter kit.
//!
//! Environment: `DRUMMACHINE_AUDIO` is `pipewire`, `none` or unset (the default device); `DRUMMACHINE_BUFFER` is a preferred device
//! buffer in frames; `DRUMMACHINE_LATENCY_LOG` prints one press-to-block line per press; `DRUMMACHINE_EXIT_AFTER_MS` quits (for scripts).

mod app;

use drummachine_core::{ContentStore, MemoryStore, Project, file, starter};
use drummachine_desktop::audio::{self, Output};
use drummachine_desktop::session::Session;
use drummachine_desktop::window::tiling_detected;
use gpui::{App, Bounds, Focusable, WindowBounds, WindowDecorations, WindowOptions, prelude::*, px, size};
use std::path::PathBuf;
use std::time::Duration;

/// Master volume at start: a loop and a few pads together stay near full scale (the engine does not limit).
const MASTER_GAIN: f32 = 0.8;

fn load(args: &[String]) -> Result<(Project, Box<dyn ContentStore>), Box<dyn std::error::Error>> {
    match args {
        [] => {
            let mut store = MemoryStore::new();
            let project = starter::starter_project(&mut store)?;
            Ok((project, Box::new(store)))
        }
        [flag, dir] if flag == "--project" => {
            let (project, store) = file::load(&PathBuf::from(dir))?;
            Ok((project, Box::new(store)))
        }
        _ => Err("usage: drummachine [--project DIR]".into()),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (project, store) = load(&args)?;
    let output = Output::parse(std::env::var("DRUMMACHINE_AUDIO").ok().as_deref());
    let buffer = std::env::var("DRUMMACHINE_BUFFER").ok().and_then(|s| s.parse().ok());
    let latency_log = std::env::var_os("DRUMMACHINE_LATENCY_LOG").is_some();
    let (live, audio) = audio::start(output, buffer, &project, store.as_ref())?;
    let status = format!(
        "{} at {} Hz{}",
        audio.description,
        audio.sample_rate,
        audio.buffer_frames.map(|b| format!(", buffer {b} frames")).unwrap_or_default()
    );
    println!("audio: {status}");
    if let Some(ms) = std::env::var("DRUMMACHINE_EXIT_AFTER_MS").ok().and_then(|s| s.parse::<u64>().ok()) {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(ms));
            println!("exit after {ms} ms");
            std::process::exit(0);
        });
    }
    let tiling = tiling_detected(|k| std::env::var(k).ok());
    live.set_gain(MASTER_GAIN);
    let session = Session::new(live, project, latency_log);
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(640.0), px(400.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            window_decorations: Some(WindowDecorations::Client),
            window_min_size: Some(size(px(360.0), px(240.0))),
            app_id: Some("org.songnotes.drummachine".into()),
            ..Default::default()
        };
        cx.open_window(options, move |window, cx| {
            let view = cx.new(|cx| app::DrumMachine::new(session, audio, status, tiling, latency_log, cx));
            window.set_window_title("SongNotes drum machine");
            window.focus(&view.focus_handle(cx), cx);
            view.update(cx, |v, cx| v.start(window, cx));
            view
        })
        .expect("open window");
        cx.activate(true);
        println!("window opened");
    });
    Ok(())
}
