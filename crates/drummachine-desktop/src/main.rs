//! SongNotes drum machine, desktop. `drummachine [--project DIR] [--share | --join LINK] [--instance NAME] [--follow]`; with no project it opens the starter kit. `--share` hosts a live session (members follow read-only) and prints its link; `--join` follows one. `--instance` names this instance (default a fresh `dm-…` id); `--follow` lists it in the local registry and lets a local headless master start, stop and record it. A project open in another running instance opens read only (the lock file `.drummachine.lock`). `--version` and `--help` print and exit.
//!
//! `DRUMMACHINE_OUTPUT` is `device` (default), `none` (no device: the engine runs on its own clock and is heard through its streams) or `both` (the device, and the dry and device-output streams on from the start); `DRUMMACHINE_OUTPUT_LATENCY` overrides the output latency in frames this instance reports (default its device buffer); `DRUMMACHINE_REGISTRY` overrides the registry folder.
//!
//! Environment: `DRUMMACHINE_AUDIO` is `pipewire`, `none` or unset (the default device); `DRUMMACHINE_BUFFER` is a preferred device
//! buffer in frames; `DRUMMACHINE_LOG` (or `DRUMMACHINE_LATENCY_LOG`) prints one press-to-block line per press and each message the window shows; `DRUMMACHINE_EXIT_AFTER_MS` quits (for scripts);
//! `DRUMMACHINE_IDENTITY` is the live-session key file (default `identity.key` next to the settings);
//! `--collab PROJECT` (an id or a `weirdnet-songnotes://collab/…` link) makes this window a stage app of a collab-managed
//! project: the collab app on this machine owns roles, links and grants; this window shows a thin strip, gates edits and
//! streams by the host's answers (or the stored certificate, `DRUMMACHINE_STAGE_STORE`, while the collab app is closed) and
//! opens the collab app at a panel (`DRUMMACHINE_COLLAB` is the collab binary, default `collab` on the PATH);
//! `DRUMMACHINE_DUCK_DB` is how far the music ducks in collab mode while someone talks on talkback (default 6; 0 is off);
//! `DRUMMACHINE_CONFIG` is the settings file (default `$XDG_CONFIG_HOME/songnotes/drummachine/settings.json`).

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod live;
mod x11_chromeless;

use drummachine_core::settings::Settings;
use drummachine_core::{ContentStore, MemoryStore, Project, file, starter};
use drummachine_desktop::audio::{self, Output};
use drummachine_desktop::session::Session;
use drummachine_desktop::window::tiling_detected;
use gpui::{App, Bounds, Focusable, WindowBounds, WindowDecorations, WindowOptions, prelude::*, px, size};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Set by `DRUMMACHINE_EXIT_AFTER_MS`: the window leaves any live session and quits.
pub static EXIT: AtomicBool = AtomicBool::new(false);

/// Master volume at start: a loop and a few pads together stay near full scale (the engine does not limit).
pub(crate) const MASTER_GAIN: f32 = 0.8;

const USAGE: &str =
    "usage: drummachine [--project DIR | DIR | FILE.songnotes] [--share | --join LINK | --collab PROJECT] [--instance NAME] [--follow]";

enum LiveArg {
    None,
    Share,
    Join(String),
}

struct Args {
    live: LiveArg,
    instance: Option<String>,
    follow: bool,
    collab: Option<String>,
    rest: Vec<String>,
}

fn live_args(args: &[String]) -> Result<Args, Box<dyn std::error::Error>> {
    let mut out = Args { live: LiveArg::None, instance: None, follow: false, collab: None, rest: Vec::new() };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--share" => out.live = LiveArg::Share,
            "--join" => out.live = LiveArg::Join(it.next().ok_or(USAGE)?.clone()),
            "--instance" => out.instance = Some(it.next().ok_or(USAGE)?.clone()),
            "--follow" => out.follow = true,
            "--collab" => out.collab = Some(it.next().ok_or(USAGE)?.clone()),
            _ => out.rest.push(a.clone()),
        }
    }
    Ok(out)
}

type Loaded = (Project, Box<dyn ContentStore>, Option<PathBuf>);

fn load(args: &[String]) -> Result<Loaded, Box<dyn std::error::Error>> {
    match args {
        [] => {
            let mut store = MemoryStore::new();
            let project = starter::starter_project(&mut store)?;
            Ok((project, Box::new(store), None))
        }
        [flag, dir] if flag == "--project" => {
            let dir = PathBuf::from(dir);
            let (project, store) = file::load(&dir)?;
            Ok((project, Box::new(store), Some(dir)))
        }
        // A file manager opening a .songnotes file (the desktop entry passes %f), or a project folder.
        [path] if !path.starts_with('-') => {
            let path = PathBuf::from(path);
            let dir = if drummachine_core::bundle::is_bundle(&path) {
                let dir = drummachine_core::bundle::folder_beside(&path);
                drummachine_core::bundle::unpack(&std::fs::read(&path)?, &dir)?;
                println!("opened {} into {}", path.display(), dir.display());
                dir
            } else if path.file_name().is_some_and(|n| n == file::PROJECT_FILE) {
                path.parent().map(PathBuf::from).unwrap_or_default()
            } else {
                path
            };
            let (project, store) = file::load(&dir)?;
            Ok((project, Box::new(store), Some(dir)))
        }
        _ => Err(USAGE.into()),
    }
}

fn settings_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("DRUMMACHINE_CONFIG") {
        return Some(PathBuf::from(p));
    }
    let base =
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("songnotes").join("drummachine").join("settings.json"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag] = args.as_slice() {
        match flag.as_str() {
            "--version" | "-V" => {
                println!("drummachine {}", drummachine_desktop::version::LONG);
                return Ok(());
            }
            "--help" | "-h" => {
                println!(
                    "drummachine {}\n{USAGE}\n  with no project the starter kit opens; --share hosts a live session and prints its link;\n  --join LINK follows a shared session read-only; --version and --help print and exit",
                    drummachine_desktop::version::LONG
                );
                return Ok(());
            }
            _ => {}
        }
    }
    let Args { live: live_arg, instance, follow, collab: collab_project, rest } = live_args(&args)?;
    if collab_project.is_some() && !matches!(live_arg, LiveArg::None) {
        return Err("--collab manages the session through the collab app; leave out --share and --join".into());
    }
    let instance = match instance {
        Some(n) => drummachine_live::instance::InstanceId::named(&n).ok_or("an instance name is letters, digits, - and _ (up to 40)")?,
        None => drummachine_live::instance::InstanceId::fresh(),
    };
    let (project, store, folder) = load(&rest)?;
    // one instance writes a project: another running instance holding the lock makes this one read only
    let (lock, locked_by) = match folder.as_deref().map(|d| drummachine_live::instance::ProjectLock::acquire(d, &instance)) {
        Some(Ok(l)) => (Some(l), None),
        Some(Err(drummachine_live::instance::LockError::Held(h))) => (None, Some(h)),
        Some(Err(e)) => return Err(e.into()),
        None => (None, None),
    };
    let destination = match std::env::var("DRUMMACHINE_OUTPUT") {
        Ok(v) => drummachine_live::instance::Output::parse(&v).ok_or("DRUMMACHINE_OUTPUT is device, none or both")?,
        Err(_) => drummachine_live::instance::Output::Device,
    };
    let output = if destination.uses_device() { Output::parse(std::env::var("DRUMMACHINE_AUDIO").ok().as_deref()) } else { Output::Clocked };
    let buffer = std::env::var("DRUMMACHINE_BUFFER").ok().and_then(|s| s.parse().ok());
    // The muted or changed output warning: device outputs only; DRUMMACHINE_OUTPUT_WATCH=0 turns it off.
    let watch_output = matches!(output, Output::Default | Output::PipeWire) && std::env::var("DRUMMACHINE_OUTPUT_WATCH").as_deref() != Ok("0");
    let latency_log = std::env::var_os("DRUMMACHINE_LATENCY_LOG").is_some() || std::env::var_os("DRUMMACHINE_LOG").is_some();
    let (live, mut audio) = audio::start(output, buffer, &project, store.as_ref())?;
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
            EXIT.store(true, Ordering::Relaxed);
            // the window leaves the session and exits; this is the fallback
            std::thread::sleep(Duration::from_secs(4));
            std::process::exit(0);
        });
    }
    let tiling = tiling_detected(|k| std::env::var(k).ok());
    live.set_gain(MASTER_GAIN);
    let path = settings_path();
    let path_for_key = path.clone();
    let (settings, settings_error) = match path.as_deref().map(Settings::load) {
        Some(Ok(s)) => (s, None),
        Some(Err(e)) => (Settings::default(), Some(format!("Settings not read ({e}); using the defaults"))),
        None => (Settings::default(), None),
    };
    let mut session = Session::new(live, project, store, latency_log).with_settings(settings, path, folder);
    if let Some(e) = settings_error {
        session.set_message(e);
    }
    println!("instance: {instance}");
    if let Some(h) = &locked_by {
        session.set_read_only(Some(format!("open in instance {}", h.instance)));
        session.set_message(format!("This project is open in instance {} (process {}); read only here", h.instance, h.pid));
        println!("project lock: held by {} (process {}); read only", h.instance, h.pid);
    }
    let mut collab = live::Collab::new(live::identity_path(path_for_key.as_deref()), latency_log, audio.bus.take());
    if follow {
        let latency = std::env::var("DRUMMACHINE_OUTPUT_LATENCY").ok().and_then(|s| s.parse().ok()).or(audio.buffer_frames).unwrap_or(0);
        match collab.follow_local(&session, instance.clone(), destination, latency, audio.sample_rate) {
            Ok(()) => println!("follow: instance {instance} waits for a master"),
            Err(e) => session.set_message(format!("Could not follow: {e}")),
        }
    }
    if let Some(p) = &collab_project {
        match collab.collab_mode(p, &mut session) {
            Ok(()) => println!("collab: stage app for project {p}"),
            Err(e) => return Err(format!("--collab: {e}").into()),
        }
    }
    // held until the process ends; dropping removes the lock file
    let _lock = lock;
    match live_arg {
        LiveArg::None => {}
        LiveArg::Share => match collab.share(&session) {
            Ok(link) => println!("live link: {link}"),
            Err(e) => session.set_message(format!("Could not share: {e}")),
        },
        LiveArg::Join(link) => {
            if let Err(e) = collab.join(&link, &mut session) {
                session.set_message(format!("Could not join: {e}"));
            }
        }
    }
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1100.0), px(890.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: window_titlebar(),
            window_decorations: Some(WindowDecorations::Client),
            window_min_size: Some(size(px(760.0), px(520.0))),
            app_id: Some("org.songnotes.drummachine".into()),
            ..Default::default()
        };
        cx.open_window(options, move |window, cx| {
            let view = cx.new(|cx| {
                let mut v = app::DrumMachine::new(session, audio, status, tiling, latency_log, collab, cx);
                v.output_watch = watch_output.then(|| drummachine_desktop::output_watch::watch(Duration::from_secs(2)));
                v
            });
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

/// No system title bar: the app draws its own. On macOS the window keeps its native buttons, so they are moved off screen and the
/// app's buttons (top left, the traditional order) take their place.
fn window_titlebar() -> Option<gpui::TitlebarOptions> {
    #[cfg(target_os = "macos")]
    {
        Some(gpui::TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: Some(gpui::point(gpui::px(-100.0), gpui::px(-100.0))),
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}
