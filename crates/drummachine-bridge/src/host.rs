//! The control thread. A `Session` is not `Send` (it holds closures and the engine's control side), so it is built and used on one
//! thread; every bridge call sends a closure to it and waits for the answer (microseconds). The thread also polls the session
//! about every 20 ms so the transport, recording and stretch jobs advance even when the UI is not asking.

use crate::audio::{self, Audio};
use drummachine_core::settings::Settings;
use drummachine_core::{ContentStore, MemoryStore, Project, file, starter};
use drummachine_session::session::Session;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// What the control thread owns.
pub struct Host {
    pub session: Session,
    pub audio: String,
    pub files_dir: PathBuf,
    _audio: Audio,
}

type Job = Box<dyn FnOnce(&mut Host) + Send>;

static SENDER: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();

/// Where the project folder lives inside the app's files directory.
pub fn project_dir(files_dir: &std::path::Path) -> PathBuf {
    files_dir.join("project")
}

fn build(files_dir: PathBuf, silent: bool) -> Result<Host, String> {
    let dir = project_dir(&files_dir);
    let (project, store, folder): (Project, Box<dyn ContentStore>, Option<PathBuf>) = if dir.join("project.json").exists() {
        match file::load(&dir) {
            Ok((p, s)) => (p, Box::new(s), Some(dir.clone())),
            Err(e) => return Err(format!("could not open the saved project: {e}")),
        }
    } else {
        let mut store = MemoryStore::new();
        let project = starter::starter_project(&mut store).map_err(|e| e.to_string())?;
        (project, Box::new(store), None)
    };
    let (live, audio) = audio::start(silent, &project, store.as_ref()).map_err(|e| e.to_string())?;
    live.set_gain(0.8);
    let settings_path = files_dir.join("settings.json");
    let (settings, note) = match Settings::load(&settings_path) {
        Ok(s) => (s, None),
        Err(e) => (Settings::default(), Some(format!("Settings not read ({e}); using the defaults"))),
    };
    let mut session = Session::new(live, project, store, false).with_settings(settings, Some(settings_path), folder);
    if let Some(n) = note {
        session.set_message(n);
    }
    let description = format!("{} at {} Hz", audio.description, audio.sample_rate);
    Ok(Host { session, audio: description, files_dir, _audio: audio })
}

fn run(rx: Receiver<Job>, mut host: Host) {
    loop {
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(job) => job(&mut host),
            Err(RecvTimeoutError::Timeout) => {
                host.session.poll();
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Starts the control thread, the engine and the audio output; later calls return the first call's audio description.
pub fn start(files_dir: PathBuf, silent: bool) -> Result<String, String> {
    if SENDER.get().is_some() {
        return call(|h| h.audio.clone());
    }
    let (tx, rx) = channel::<Job>();
    let (ready_tx, ready_rx) = channel::<Result<String, String>>();
    std::thread::Builder::new()
        .name("drummachine-control".into())
        .spawn(move || match build(files_dir, silent) {
            Ok(host) => {
                let _ = ready_tx.send(Ok(host.audio.clone()));
                run(rx, host);
            }
            Err(e) => {
                let _ = ready_tx.send(Err(e));
            }
        })
        .map_err(|e| e.to_string())?;
    let description = ready_rx.recv().map_err(|e| e.to_string())??;
    let _ = SENDER.set(Mutex::new(tx));
    Ok(description)
}

/// Runs `f` on the control thread and returns its result. Fails with a message before `start`.
pub fn call<R: Send + 'static>(f: impl FnOnce(&mut Host) -> R + Send + 'static) -> Result<R, String> {
    let sender = SENDER.get().ok_or("the engine is not started")?;
    let (reply_tx, reply_rx) = channel();
    let job: Job = Box::new(move |h| {
        let _ = reply_tx.send(f(h));
    });
    sender.lock().map_err(|_| "the control thread stopped".to_string())?.send(job).map_err(|_| "the control thread stopped".to_string())?;
    reply_rx.recv().map_err(|_| "the control thread stopped".to_string())
}
