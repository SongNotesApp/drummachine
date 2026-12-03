//! A plain warning when the default output is muted, at zero volume, or no longer the one this window started with. A silent
//! start once turned out to be a muted output, so the window says so instead of looking broken.
//!
//! It reads the PipeWire default sink with `wpctl` (read only, every few seconds, on its own thread). Without `wpctl`, or with
//! no PipeWire, it says nothing. Only the device outputs are watched (not `DRUMMACHINE_AUDIO=none` or `DRUMMACHINE_OUTPUT=none`).

use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The default sink as `wpctl` reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputState {
    /// `node.name`: stable, used to notice a change.
    pub name: String,
    /// `node.description`: what people see in their sound settings.
    pub description: String,
    pub volume: f32,
    pub muted: bool,
}

/// Reads `Volume: 0.40` or `Volume: 0.40 [MUTED]`.
pub fn parse_volume(text: &str) -> Option<(f32, bool)> {
    let line = text.lines().find_map(|l| l.trim().strip_prefix("Volume:"))?;
    let mut parts = line.split_whitespace();
    let volume = parts.next()?.parse().ok()?;
    Some((volume, parts.any(|p| p == "[MUTED]")))
}

/// Reads `node.name` and `node.description` from `wpctl inspect` (`  * node.name = "x"`).
pub fn parse_inspect(text: &str) -> (Option<String>, Option<String>) {
    let value = |key: &str| {
        text.lines().find_map(|l| {
            let l = l.trim().trim_start_matches('*').trim();
            let rest = l.strip_prefix(key)?.trim_start().strip_prefix('=')?;
            Some(rest.trim().trim_matches('"').to_string())
        })
    };
    (value("node.name"), value("node.description"))
}

/// What to say about `now`, given the output at start (`first`); None when all is well.
pub fn warning(first: &OutputState, now: &OutputState) -> Option<String> {
    let name = if now.description.is_empty() { &now.name } else { &now.description };
    if now.muted {
        return Some(format!("The default output ({name}) is muted, so nothing is heard. Unmute it in your sound settings."));
    }
    if now.volume <= 0.0 {
        return Some(format!("The default output ({name}) is at zero volume, so nothing is heard. Turn it up in your sound settings."));
    }
    if now.name != first.name {
        let was = if first.description.is_empty() { &first.name } else { &first.description };
        return Some(format!("The default output changed from {was} to {name} since this window opened."));
    }
    None
}

fn wpctl(args: &[&str]) -> Option<String> {
    let out = Command::new("wpctl").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The default sink now, or None without `wpctl` or PipeWire.
pub fn read() -> Option<OutputState> {
    let (volume, muted) = parse_volume(&wpctl(&["get-volume", "@DEFAULT_AUDIO_SINK@"])?)?;
    let (name, description) = parse_inspect(&wpctl(&["inspect", "@DEFAULT_AUDIO_SINK@"])?);
    Some(OutputState { name: name?, description: description.unwrap_or_default(), volume, muted })
}

/// Starts the watch: the returned cell holds the current warning (None when all is well), refreshed every `every`.
pub fn watch(every: Duration) -> Arc<Mutex<Option<String>>> {
    let cell = Arc::new(Mutex::new(None));
    let out = cell.clone();
    std::thread::Builder::new()
        .name("output-watch".into())
        .spawn(move || {
            let mut first = None;
            loop {
                if let Some(now) = read() {
                    let start = first.get_or_insert_with(|| now.clone());
                    let w = warning(start, &now);
                    if let Ok(mut c) = out.lock() {
                        *c = w;
                    }
                }
                std::thread::sleep(every);
            }
        })
        .ok();
    cell
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(name: &str, volume: f32, muted: bool) -> OutputState {
        OutputState { name: name.into(), description: format!("{name} speakers"), volume, muted }
    }

    #[test]
    fn the_volume_line_is_read_with_and_without_mute() {
        assert_eq!(parse_volume("Volume: 1.00\n"), Some((1.0, false)));
        assert_eq!(parse_volume("Volume: 0.40 [MUTED]\n"), Some((0.4, true)));
        assert_eq!(parse_volume("nothing here"), None);
    }

    #[test]
    fn the_name_and_description_are_read_from_inspect() {
        let text = "id 15, type PipeWire:Interface:Node\n  * node.description = \"Drum machine private null sink\"\n  * node.name = \"dm-null-sink\"\n    node.nick = \"x\"\n";
        assert_eq!(parse_inspect(text), (Some("dm-null-sink".into()), Some("Drum machine private null sink".into())));
    }

    #[test]
    fn muted_zero_and_changed_outputs_are_warned_about_and_a_good_one_is_not() {
        let first = state("a", 1.0, false);
        assert_eq!(warning(&first, &first), None);
        assert!(warning(&first, &state("a", 1.0, true)).unwrap().contains("(a speakers) is muted"));
        assert!(warning(&first, &state("a", 0.0, false)).unwrap().contains("zero volume"));
        assert_eq!(
            warning(&first, &state("b", 0.5, false)).unwrap(),
            "The default output changed from a speakers to b speakers since this window opened."
        );
        assert!(warning(&first, &state("b", 0.5, true)).unwrap().contains("muted"), "muted says more than changed");
    }
}
