//! Running more than one drum machine on a machine (P6e): an id per instance, port ids
//! qualified by it, a lock so two instances never write one project, where an instance's sound
//! goes, and a local registry the instances and a headless master find each other through.
//!
//! The registry is a folder of one JSON file per running instance (or master) under the user's
//! runtime folder (`$XDG_RUNTIME_DIR/songnotes/instances`, made owner-only). Only the user's own
//! processes can write there, so a peer listed in it is one of the user's own instances; the
//! transport and the stream services trust exactly those peers (a person's own instances on one
//! identity are allowed by policy).
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use weirdnet_audio_route::{NodeId, PortId};

/// One running instance's id: short, readable, unique on the machine.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct InstanceId(pub String);

impl InstanceId {
    /// A fresh id, `dm-` and eight hex digits from the clock and the process id.
    pub fn fresh() -> Self {
        let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
        let mixed = (n ^ (u64::from(std::process::id()) << 32)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        InstanceId(format!("dm-{:08x}", (mixed >> 32) as u32))
    }

    /// An id chosen by the person (`--instance`), kept to letters, digits, `-` and `_`.
    pub fn named(name: &str) -> Option<Self> {
        let ok = !name.is_empty() && name.len() <= 40 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        ok.then(|| InstanceId(name.to_string()))
    }

    /// The text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The routing node of this instance: `drummachine.<id>`.
    pub fn node(&self) -> NodeId {
        NodeId::new(&format!("drummachine.{}", self.0))
    }

    /// The instance-qualified id of port `name` (for example `dry`, `out`), `drummachine.<id>/<name>`.
    pub fn port(&self, name: &str) -> PortId {
        PortId::of(&self.node(), name)
    }
}

impl std::fmt::Display for InstanceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where an instance's sound goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Output {
    /// To the audio device only (the default, as before).
    #[default]
    Device,
    /// Nowhere local: the engine runs on its own clock and the instance is heard only through
    /// its streams (a headless master records it).
    None,
    /// To the device, and its dry output and device output are streamed from the start.
    Both,
}

impl Output {
    /// From `device`, `none` or `both`.
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "device" => Some(Output::Device),
            "none" => Some(Output::None),
            "both" => Some(Output::Both),
            _ => None,
        }
    }

    /// Whether an audio device is opened.
    pub fn uses_device(self) -> bool {
        self != Output::None
    }

    /// Whether the dry and device-output streams start on their own.
    pub fn streams(self) -> bool {
        self != Output::Device
    }
}

/// The lock file name inside a project folder.
pub const LOCK_FILE: &str = ".drummachine.lock";

/// Who holds a project lock.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockInfo {
    /// The instance.
    pub instance: InstanceId,
    /// Its process.
    pub pid: u32,
    /// When it took the lock, ms since the epoch.
    pub since_ms: u64,
}

/// A held project lock; dropping it removes the file.
#[derive(Debug)]
pub struct ProjectLock {
    path: PathBuf,
    info: LockInfo,
}

/// Why a lock could not be taken.
#[derive(Debug)]
pub enum LockError {
    /// Another live instance holds it.
    Held(LockInfo),
    /// The file could not be read or written.
    Io(io::Error),
}

impl std::fmt::Display for LockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LockError::Held(i) => write!(f, "the project is open in instance {} (process {})", i.instance, i.pid),
            LockError::Io(e) => write!(f, "project lock: {e}"),
        }
    }
}

impl std::error::Error for LockError {}

/// Whether process `pid` is running. On Linux and Android this looks in `/proc`; elsewhere a
/// lock is assumed live (the person removes a stale one).
pub fn process_alive(pid: u32) -> bool {
    let proc = Path::new("/proc");
    if proc.join("self").exists() { proc.join(pid.to_string()).exists() } else { true }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

impl ProjectLock {
    /// Takes the lock on project folder `dir` for `instance`. A lock left by a process that is no
    /// longer running is taken over; one held by a running instance is refused with its holder.
    pub fn acquire(dir: &Path, instance: &InstanceId) -> Result<ProjectLock, LockError> {
        fs::create_dir_all(dir).map_err(LockError::Io)?;
        let path = dir.join(LOCK_FILE);
        let info = LockInfo { instance: instance.clone(), pid: std::process::id(), since_ms: now_ms() };
        let body = serde_json::to_vec_pretty(&info).map_err(|e| LockError::Io(io::Error::other(e)))?;
        for _ in 0..2 {
            match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut f) => {
                    f.write_all(&body).map_err(LockError::Io)?;
                    return Ok(ProjectLock { path, info });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    let held: Option<LockInfo> = fs::read(&path).ok().and_then(|b| serde_json::from_slice(&b).ok());
                    match held {
                        Some(h) if h.pid != std::process::id() && process_alive(h.pid) => return Err(LockError::Held(h)),
                        _ => {
                            let _ = fs::remove_file(&path);
                        }
                    }
                }
                Err(e) => return Err(LockError::Io(e)),
            }
        }
        Err(LockError::Io(io::Error::other("the lock file keeps coming back")))
    }

    /// Who holds it (this instance).
    pub fn info(&self) -> &LockInfo {
        &self.info
    }

    /// The lock file.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ProjectLock {
    fn drop(&mut self) {
        let mine = fs::read(&self.path).ok().and_then(|b| serde_json::from_slice::<LockInfo>(&b).ok()).is_some_and(|h| h == self.info);
        if mine {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// What a registry entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    /// A drum machine window (or a headless one).
    Instance,
    /// A headless master that starts, follows and records instances.
    Master,
}

/// One registry entry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// The instance.
    pub instance: InstanceId,
    /// Instance or master.
    pub role: Role,
    /// Its process.
    pub pid: u32,
    /// Its node's peer id.
    pub peer: String,
    /// Its node's listen addresses.
    pub addrs: Vec<String>,
    /// The project folder it has open, if any.
    pub project: Option<String>,
    /// Where its sound goes.
    pub output: Output,
    /// Its port ids (`drummachine.<id>/dry`, `/out`).
    pub ports: Vec<String>,
    /// Its output latency in frames as the device reports it (0 when unknown or no device).
    pub output_latency: u32,
    /// The sample rate.
    pub sample_rate: u32,
    /// When it started, ms since the epoch.
    pub since_ms: u64,
}

/// The registry folder.
#[derive(Clone, Debug)]
pub struct Registry {
    dir: PathBuf,
}

/// A registry entry that is removed when dropped.
#[derive(Debug)]
pub struct Registered {
    path: PathBuf,
}

impl Drop for Registered {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

impl Registry {
    /// The default folder: `$SONGNOTES_REGISTRY` (shared with the collab app), else
    /// `$DRUMMACHINE_REGISTRY`, else `$XDG_RUNTIME_DIR/songnotes/instances`,
    /// else a per-user folder under the temporary folder.
    pub fn default_dir() -> PathBuf {
        if let Some(d) = std::env::var_os("SONGNOTES_REGISTRY") {
            return PathBuf::from(d);
        }
        if let Some(d) = std::env::var_os("DRUMMACHINE_REGISTRY") {
            return PathBuf::from(d);
        }
        if let Some(d) = std::env::var_os("XDG_RUNTIME_DIR") {
            return PathBuf::from(d).join("songnotes").join("instances");
        }
        let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
        std::env::temp_dir().join(format!("songnotes-{user}")).join("instances")
    }

    /// The registry in `dir`, created owner-only.
    pub fn open(dir: &Path) -> io::Result<Registry> {
        fs::create_dir_all(dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        }
        Ok(Registry { dir: dir.to_path_buf() })
    }

    /// The folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Writes `entry` (atomically) and returns a guard that removes it.
    pub fn register(&self, entry: &Entry) -> io::Result<Registered> {
        let path = self.dir.join(format!("{}.json", entry.instance));
        let tmp = self.dir.join(format!(".{}.tmp", entry.instance));
        fs::write(&tmp, serde_json::to_vec_pretty(entry).map_err(io::Error::other)?)?;
        fs::rename(&tmp, &path)?;
        Ok(Registered { path })
    }

    /// The entries of running processes; entries of processes that ended are removed.
    pub fn list(&self) -> Vec<Entry> {
        let mut out = Vec::new();
        let Ok(rd) = fs::read_dir(&self.dir) else { return out };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_none_or(|x| x != "json") {
                continue;
            }
            match fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Entry>(&b).ok()) {
                Some(entry) if process_alive(entry.pid) => out.push(entry),
                Some(_) => {
                    let _ = fs::remove_file(&p);
                }
                None => {}
            }
        }
        out.sort_by(|a, b| a.since_ms.cmp(&b.since_ms).then(a.instance.0.cmp(&b.instance.0)));
        out
    }

    /// Whether `peer` belongs to one of the user's running instances or masters.
    pub fn trusts(&self, peer: &str) -> bool {
        self.list().iter().any(|e| e.peer == peer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("dm-inst-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn ids_and_ports() {
        let a = InstanceId::fresh();
        assert!(a.as_str().starts_with("dm-") && a.as_str().len() == 11);
        let n = InstanceId::named("left_1").unwrap();
        assert_eq!(n.port("dry").as_str(), "drummachine.left_1/dry");
        assert!(InstanceId::named("a/b").is_none() && InstanceId::named("").is_none());
        assert_eq!(Output::parse("Both"), Some(Output::Both));
        assert!(!Output::None.uses_device() && Output::None.streams() && !Output::Device.streams());
    }

    #[test]
    fn lock_refuses_live_holder_and_takes_stale() {
        let d = tmp("lock");
        let a = InstanceId::named("a").unwrap();
        let l = ProjectLock::acquire(&d, &a).unwrap();
        // A live holder (this process, but another instance written by hand with pid 1).
        drop(l);
        let held = LockInfo { instance: InstanceId::named("b").unwrap(), pid: 1, since_ms: 0 };
        fs::write(d.join(LOCK_FILE), serde_json::to_vec(&held).unwrap()).unwrap();
        match ProjectLock::acquire(&d, &a) {
            Err(LockError::Held(h)) => assert_eq!(h.instance.as_str(), "b"),
            other => panic!("{other:?}"),
        }
        // A stale holder (a pid that cannot exist).
        let stale = LockInfo { pid: u32::MAX - 1, ..held };
        fs::write(d.join(LOCK_FILE), serde_json::to_vec(&stale).unwrap()).unwrap();
        let l = ProjectLock::acquire(&d, &a).unwrap();
        assert_eq!(l.info().instance, a);
        drop(l);
        assert!(!d.join(LOCK_FILE).exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn registry_lists_and_trusts() {
        let d = tmp("reg");
        let r = Registry::open(&d).unwrap();
        let e = Entry {
            instance: InstanceId::named("x").unwrap(),
            role: Role::Instance,
            pid: std::process::id(),
            peer: "12D3KooWpeer".into(),
            addrs: vec![],
            project: None,
            output: Output::None,
            ports: vec![],
            output_latency: 0,
            sample_rate: 48_000,
            since_ms: 1,
        };
        let g = r.register(&e).unwrap();
        let dead = Entry { instance: InstanceId::named("y").unwrap(), pid: u32::MAX - 1, peer: "gone".into(), ..e.clone() };
        let _g2 = r.register(&dead).unwrap();
        assert_eq!(r.list(), vec![e]);
        assert!(r.trusts("12D3KooWpeer") && !r.trusts("gone"));
        drop(g);
        assert!(r.list().is_empty());
        let _ = fs::remove_dir_all(&d);
    }
}
