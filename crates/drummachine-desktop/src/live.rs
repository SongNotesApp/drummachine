//! The window's side of a live session: start the network on first use, share or join, follow the host's project read-only,
//! publish ours while hosting, and say what is going on in one status string.

use drummachine_desktop::session::Session;
use drummachine_live::{Incoming, LiveNet, NetConfig, identity, sounds_of};
use std::path::PathBuf;
use weirdnet_songnotes::live::LiveEvent;

/// Where the identity key lives: `DRUMMACHINE_IDENTITY`, else `identity.key` next to the settings file.
pub fn identity_path(settings: Option<&std::path::Path>) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("DRUMMACHINE_IDENTITY") {
        return Some(PathBuf::from(p));
    }
    Some(settings?.parent()?.join("identity.key"))
}

#[derive(Default)]
pub struct Collab {
    key: Option<PathBuf>,
    net: Option<LiveNet>,
    /// The last project state published or followed, to publish only changes.
    last: Vec<u8>,
    link: Option<String>,
    log: bool,
    /// The last status and event, to redraw and log on change only.
    shown: (Option<String>, usize),
    said: String,
    /// The output's listen-along ends, handed to the node when it starts.
    bus: Option<drummachine_live::bus::Ends>,
    /// The bus switches and clock, kept to post the transport after the node took the ends.
    shared: Option<std::sync::Arc<drummachine_live::bus::Shared>>,
    /// Whether each play-along slot plays a take (else live).
    slot_is_take: [bool; drummachine_live::bus::SLOTS],
    /// The engine's transport frame wraps at the loop end; (last seen, loops added) make it absolute since play.
    unwrap: std::cell::Cell<(u64, u64)>,
    ticks: u32,
}

fn short(id: &str) -> &str {
    &id[id.len().saturating_sub(6)..]
}

impl Collab {
    pub fn new(key: Option<PathBuf>, log: bool, bus: Option<drummachine_live::bus::Ends>) -> Collab {
        let shared = bus.as_ref().map(|b| b.shared.clone());
        Collab { key, log, bus, shared, ..Default::default() }
    }

    fn say(&self, s: &str) {
        if self.log {
            println!("live: {s}");
        }
    }

    fn net(&mut self) -> Result<&LiveNet, String> {
        if self.net.is_none() {
            let key = match &self.key {
                Some(p) => identity::load_or_create(p)?,
                None => weirdnet_net_key(),
            };
            let mut net = LiveNet::start(key, &NetConfig::default())?;
            if let Some(b) = self.bus.take() {
                net.set_bus(b);
            }
            self.say(&format!("node {}", net.me()));
            self.net = Some(net);
        }
        Ok(self.net.as_ref().expect("started"))
    }

    /// Whether a session is on.
    pub fn active(&self) -> bool {
        self.net.as_ref().is_some_and(|n| n.with(|l| l.active()))
    }

    /// Host a session for the open project; returns the link to share.
    pub fn share(&mut self, session: &Session) -> Result<String, String> {
        if let Some(l) = &self.link
            && self.net.as_ref().is_some_and(LiveNet::is_host)
        {
            return Ok(l.clone());
        }
        let project = session.project().clone();
        let sounds = sounds_of(&project).iter().filter_map(|r| session.sound(r)).collect();
        let name = project.name.clone();
        let net = self.net()?;
        // wait briefly for the first listen addresses so the link carries them
        for _ in 0..50 {
            if !net.addrs().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let link = net.host(&name, &project, sounds, true)?;
        self.last = drummachine_live::encode(&project);
        self.say(&format!("hosting; link {link}"));
        self.link = Some(link.clone());
        Ok(link)
    }

    /// Join with a link; the project arrives once the host lets us in.
    pub fn join(&mut self, link: &str, session: &mut Session) -> Result<(), String> {
        self.net()?.join(link.trim())?;
        session.set_read_only(Some("waiting for the host".into()));
        self.say("joining");
        Ok(())
    }

    /// As host: let in everyone waiting.
    pub fn let_in(&mut self) -> usize {
        let Some(net) = &self.net else { return 0 };
        let waiting = net.with(|l| l.pending());
        let n = waiting.iter().filter(|u| net.approve(u).is_ok()).count();
        if n > 0 {
            self.say(&format!("let in {n}"));
        }
        n
    }

    /// Leave the session (a host hands over first).
    pub fn leave(&mut self) {
        if let Some(net) = &self.net
            && net.with(|l| l.active())
        {
            net.leave();
            self.say("left");
        }
    }

    /// The status strip text, or `None` without a session.
    pub fn status(&self) -> Option<String> {
        let net = self.net.as_ref()?;
        net.with(|l| {
            if let Some(why) = l.ended() {
                return Some(format!("Session ended: {why}"));
            }
            if !l.active() {
                return None;
            }
            let people = l.people(weirdnet_songnotes::live::service::now_ms());
            let online = people.iter().filter(|p| p.online).count();
            let waiting = l.pending().len();
            Some(if l.is_host() {
                format!("Hosting · {online} online{}", if waiting > 0 { format!(" · {waiting} waiting") } else { String::new() })
            } else if l.role().is_none() {
                "Waiting for the host to let you in".to_string()
            } else {
                let host = l.host_id().map(|h| short(h.as_str()).to_string()).unwrap_or_default();
                format!("Following …{host} · read only · {online} online")
            })
        })
    }

    /// Whether anyone is waiting to be let in.
    pub fn waiting(&self) -> usize {
        self.net.as_ref().map_or(0, |n| n.with(|l| if l.is_host() { l.pending().len() } else { 0 }))
    }

    /// Take in what arrived and publish our changes while hosting. Returns whether the window should redraw.
    pub fn tick(&mut self, session: &mut Session) -> bool {
        let Some(net) = self.net.as_mut() else { return false };
        let mut changed = false;
        self.ticks = self.ticks.wrapping_add(1);
        let mut lines = Vec::new();
        // every 2 s while listening: what arrived and how late
        if net.listening() && self.ticks.is_multiple_of(20) {
            lines.push(format!("listen {}", net.listen_stats().line()));
        }
        let along_lines = if self.ticks.is_multiple_of(20) { self.along_lines() } else { vec![] };
        let net = self.net.as_mut().expect("checked above");
        lines.extend(along_lines);
        if net.streaming() && self.ticks.is_multiple_of(20) {
            let l = net.listeners();
            lines.push(format!(
                "stream listeners={} dropped={} queued_max={}",
                l.len(),
                l.iter().map(|x| x.dropped).sum::<u64>(),
                l.iter().map(|x| x.queued).max().unwrap_or(0)
            ));
        }
        for i in net.poll() {
            changed = true;
            match i {
                Incoming::Event(e) => {
                    let line = format!("{e:?}");
                    if line != self.said {
                        self.said = line.clone();
                        lines.push(line);
                    }
                    match e {
                        LiveEvent::BecameHost => {
                            net.listen_off();
                            session.set_read_only(None);
                            session.set_message("You host the session now");
                        }
                        LiveEvent::Ended(why) => {
                            session.set_read_only(None);
                            session.set_message(format!("Session ended: {why}"));
                        }
                        LiveEvent::Waiting => session.set_message("Waiting for the host to let you in"),
                        LiveEvent::HostMoved(to) => session.set_message(format!("The host is now …{}", short(to.as_str()))),
                        _ => {}
                    }
                }
                Incoming::Project(p, sounds) => {
                    for b in &sounds {
                        let _ = session.put_sound(b);
                    }
                    session.set_read_only(Some("following the host".into()));
                    self.last = drummachine_live::encode(&p);
                    match session.follow(*p) {
                        Ok(()) => lines.push(format!("following; {} sounds", sounds.len())),
                        Err(e) => lines.push(format!("could not follow: {e}")),
                    }
                }
                Incoming::Note(n) => lines.push(n.trim_start_matches("live: ").to_string()),
            }
        }
        if net.is_host() {
            let now = drummachine_live::encode(session.project());
            if now != self.last {
                if let Some(rev) = net.publish(session.project(), |r| session.sound(r)) {
                    lines.push(format!("published rev {rev}"));
                }
                self.last = now;
            }
        }
        for l in lines {
            self.say(&l);
        }
        // people arrive and leave through requests to us, not answers; redraw when the strip would change
        let shown = (self.status(), self.waiting());
        if shown != self.shown {
            self.shown = shown;
            changed = true;
        }
        changed
    }
}

fn weirdnet_net_key() -> weirdnet_songnotes::Keypair {
    weirdnet_songnotes::Keypair::generate_ed25519()
}

/// Listen-along.
impl Collab {
    /// As host: start or stop streaming the master out.
    pub fn toggle_stream(&mut self) -> Result<String, String> {
        let net = self.net.as_mut().ok_or("share first")?;
        if net.streaming() {
            net.stream_off();
            self.say("stream off");
            return Ok("Stopped streaming; the take stays for listeners to play back".into());
        }
        let info = net.stream_on()?;
        self.say(&format!("stream on {} Hz {} ch", info.param("sample_rate").unwrap_or("?"), info.param("channels").unwrap_or("?")));
        Ok("Streaming the master out to the session".into())
    }

    /// As member: start or stop hearing the host's master out.
    pub fn toggle_listen(&mut self) -> Result<String, String> {
        let net = self.net.as_mut().ok_or("join first")?;
        if net.listening() {
            net.listen_off();
            self.say("listen off");
            return Ok("Stopped listening".into());
        }
        net.listen_on(drummachine_live::listen::MASTER, weirdnet_audio_stream::Start::Live)?;
        self.say("listen on");
        Ok("Listening to the host".into())
    }

    /// (hosting, streaming, listening)
    pub fn audio_state(&self) -> (bool, bool, bool) {
        self.net.as_ref().map_or((false, false, false), |n| (n.is_host(), n.streaming(), n.listening()))
    }
}

/// Record-along.
impl Collab {
    /// Post the engine's transport to the audio side (cheap; call on every poll).
    pub fn post_transport(&self, session: &Session) {
        let Some(s) = &self.shared else { return };
        let live = session.live();
        let t = live.timing();
        let (loop_frames, loop_ticks) = live.loop_size();
        let beats = (loop_ticks / u64::from(drummachine_core::time::TICKS_PER_BEAT)).max(1);
        let bars = (beats / 4).max(1);
        let (last, mut base) = self.unwrap.get();
        if !t.playing {
            base = 0;
        } else if t.transport_frame < last {
            base += loop_frames;
        }
        self.unwrap.set((if t.playing { t.transport_frame } else { 0 }, base));
        s.set_transport(t.output_frame, base + t.transport_frame, t.playing, loop_frames, loop_frames / bars, loop_ticks);
    }

    /// Start or stop streaming your own voices with loop markers.
    pub fn toggle_dry(&mut self) -> Result<String, String> {
        let net = self.net.as_mut().ok_or("share or join first")?;
        if net.dry_streaming() {
            net.dry_off();
            self.say("dry off");
            return Ok("Stopped your dry stream".into());
        }
        net.dry_on()?;
        self.say("dry on");
        Ok("Streaming your playing (dry) to the session".into())
    }

    /// Publish your last loop as a stamped take.
    pub fn share_take(&mut self) -> Result<String, String> {
        let net = self.net.as_ref().ok_or("share or join first")?;
        let frames = net.publish_take()?;
        self.say(&format!("take published {frames} frames"));
        Ok("Your last loop is shared as a take".into())
    }

    /// Others in the session, with what of theirs you play: (id, take slot, live slot).
    pub fn others(&self) -> Vec<(weirdnet_songnotes::UserId, Option<usize>, Option<usize>)> {
        let Some(net) = &self.net else { return vec![] };
        let me = net.me();
        let along = net.along();
        net.people()
            .into_iter()
            .filter(|p| p.user != me && p.online)
            .map(|p| {
                let id = p.user.to_string();
                let slot = |take: bool| along.iter().find(|a| a.1 == id && self.slot_is_take[a.0] == take).map(|a| a.0);
                (p.user, slot(true), slot(false))
            })
            .collect()
    }

    /// Play or stop someone's take (`take`) or live dry stream.
    pub fn toggle_along(&mut self, user: &weirdnet_songnotes::UserId, take: bool) -> Result<String, String> {
        let current = self.others().into_iter().find(|o| &o.0 == user).and_then(|o| if take { o.1 } else { o.2 });
        let net = self.net.as_mut().ok_or("not in a session")?;
        let who = short(user.as_str()).to_string();
        if let Some(slot) = current {
            net.stop_along(slot);
            self.say(&format!("along off …{who}"));
            return Ok(format!("Stopped …{who}"));
        }
        let mode = if take { drummachine_live::align::Mode::Recorded } else { drummachine_live::align::Mode::LiveBars(0) };
        let slot = net.play_along(user, mode)?;
        self.slot_is_take[slot] = take;
        self.say(&format!("along on …{who} {} slot {slot}", if take { "take" } else { "live" }));
        Ok(format!("Playing …{who}'s {} on your loop", if take { "take" } else { "playing, a bar later," }))
    }

    /// Log the play-along measurements (every 2 s from `tick`).
    fn along_lines(&self) -> Vec<String> {
        let Some(net) = &self.net else { return vec![] };
        net.along()
            .into_iter()
            .map(|(slot, who, s)| {
                format!(
                    "along slot={slot} from=…{} take_frames={} frames={} delay_ms={:.2} jitter_ms={:.2} bars={} late={}",
                    short(&who),
                    s.take_frames,
                    s.frames,
                    s.delay_ms_mean,
                    s.jitter_ms,
                    s.bars,
                    s.late
                )
            })
            .collect()
    }

    /// (dry streaming, a take shared)
    pub fn dry_state(&self) -> bool {
        self.net.as_ref().is_some_and(drummachine_live::LiveNet::dry_streaming)
    }
}
