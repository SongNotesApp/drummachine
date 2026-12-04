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
    /// Posts the transport to the bus (counting loops) and follows a local master's transport.
    run: drummachine_live::headless::FollowRun,
    /// Following a local master (P6e): this instance's registry entry.
    local: Option<Local>,
    ticks: u32,
    /// Collab mode (C5): the collab app owns the collaboration controls and the gates.
    mode: Option<drummachine_live::collab::CollabMode>,
    /// The read-only reason collab mode set, to lift only its own.
    mode_ro: Option<String>,
    /// Ducking under talkback (C6) in collab mode: the ducker and the gain last sent.
    duck: Option<(weirdnet_audio_engine::talkback::Ducker, f32, std::time::Instant)>,
    /// Following the session transport in collab mode (CA).
    suite: Option<drummachine_live::suite::SuiteFollow>,
    /// The session's tempo as this window last took or sent it.
    session_bpm: Option<f64>,
}

/// How far the music ducks while someone talks on talkback, from `DRUMMACHINE_DUCK_DB` (default 6 dB; 0 is off).
pub fn duck_db() -> f32 {
    std::env::var("DRUMMACHINE_DUCK_DB").ok().and_then(|s| s.parse::<f32>().ok()).filter(|d| d.is_finite()).map_or(6.0, |d| d.abs().min(40.0))
}

/// One line for a locked gate: the first reason.
pub fn locked_line(g: &weirdnet_songnotes::stage::Gate) -> Option<String> {
    use weirdnet_songnotes::stage::Gate;
    match g {
        Gate::Allowed => None,
        Gate::Locked { why, .. } => Some(why.first().cloned().unwrap_or_else(|| "locked".into())),
        Gate::NeedsConsent { why, .. } => Some(format!("needs consent: {}", why.first().cloned().unwrap_or_default())),
    }
}

/// This instance in the local registry.
pub struct Local {
    pub instance: drummachine_live::instance::InstanceId,
    pub output: drummachine_live::instance::Output,
    _entry: drummachine_live::instance::Registered,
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
        let local = self.local.as_ref().map(|l| {
            let f = &self.run.follower;
            let state = if !self.run.following {
                "waiting for a master".to_string()
            } else if f.plan().is_some() {
                format!("following · error {} frames · {} corrections", f.last_error, f.corrections)
            } else {
                "stopped by the master".to_string()
            };
            format!("Instance {} · output {} · {state}", l.instance, format!("{:?}", l.output).to_lowercase())
        });
        net.with(|l| {
            if let Some(why) = l.ended() {
                return Some(format!("Session ended: {why}"));
            }
            if !l.active() {
                return local;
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

    /// Collab mode for `project` (an id or a `weirdnet-songnotes://collab/…` link): start the node, list this window in the
    /// local registry, and from now on gate edits and streams by what the collab app (or the stored certificate) says.
    pub fn collab_mode(&mut self, project: &str, session: &mut Session) -> Result<(), String> {
        let mut mode = drummachine_live::collab::CollabMode::new(project, std::env::var_os("DRUMMACHINE_STAGE_STORE").map(PathBuf::from))?;
        let net = self.net()?;
        for _ in 0..50 {
            if !net.addrs().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        mode.register(net)?;
        mode.set_clock(std::sync::Arc::new(drummachine_live::suite::SuiteFollow::engine_clock(session.live())));
        self.suite = Some(drummachine_live::suite::SuiteFollow::new(256, session.bpm()));
        self.say(&format!("collab mode for {}", mode.project()));
        self.mode = Some(mode);
        self.apply_gates(session);
        Ok(())
    }

    /// Duck the music while talkback is audible (the collab app says so).
    fn duck(&mut self, session: &Session) {
        let Some(mode) = self.mode.as_ref() else { return };
        let talking = mode.talking();
        let now = std::time::Instant::now();
        let (d, last, at) = self.duck.get_or_insert_with(|| (weirdnet_audio_engine::talkback::Ducker::new(duck_db(), 80.0, 500.0, 1000), 1.0, now));
        let ms = now.duration_since(*at).as_millis().min(1000) as usize;
        *at = now;
        let g = d.next(talking, ms);
        if (g - *last).abs() > 0.002 || (g == 1.0 && *last != 1.0) {
            *last = g;
            session.live().set_gain(crate::MASTER_GAIN * g);
            if self.log {
                println!("duck gain {g:.3} talking {talking}");
            }
        }
    }

    /// Whether the music is ducked now (talkback audible).
    pub fn ducked(&self) -> bool {
        self.duck.as_ref().is_some_and(|(_, g, _)| *g < 0.999)
    }

    /// Collab mode, if on.
    pub fn mode(&self) -> Option<&drummachine_live::collab::CollabMode> {
        self.mode.as_ref()
    }

    /// Open a panel of the project in the collab app.
    pub fn open_in_collab(&self, panel: weirdnet_songnotes::Panel) -> Option<drummachine_live::collab::Opened> {
        let (mode, net) = (self.mode.as_ref()?, self.net.as_ref()?);
        let name = format!("{panel:?}");
        let r = mode.open(net, panel);
        self.say(&format!("open in collab {name}: {r:?}"));
        Some(r)
    }

    /// In collab mode: why `permission` is not allowed now, if it is not.
    pub fn locked(&self, permission: &str) -> Option<String> {
        locked_line(&self.mode.as_ref()?.gate(permission))
    }

    /// Edits follow `project.edit`: read only (with the reason) while it is not allowed. Another reason to be read only
    /// (the project lock, following a live host) is left alone.
    fn apply_gates(&mut self, session: &mut Session) {
        let Some(mode) = &self.mode else { return };
        let want = locked_line(&mode.gate(weirdnet_songnotes::perm::PROJECT_EDIT)).map(|w| format!("collab: {w}"));
        let ours = session.read_only().is_none() || session.read_only() == self.mode_ro.as_deref();
        if ours && session.read_only() != want.as_deref() {
            self.say(&format!("edits: {}", want.as_deref().unwrap_or("allowed")));
            session.set_read_only(want.clone());
            self.mode_ro = want;
        }
    }

    /// Take in what arrived and publish our changes while hosting. Returns whether the window should redraw.
    pub fn tick(&mut self, session: &mut Session) -> bool {
        let mut changed = false;
        if let (Some(mode), Some(net)) = (self.mode.as_mut(), self.net.as_ref()) {
            let before = mode.status_line(weirdnet_songnotes::live::service::now_ms());
            changed |= mode.tick(net);
            let after = mode.status_line(weirdnet_songnotes::live::service::now_ms());
            if after != before {
                self.say(&format!("collab: {after}"));
                changed = true;
            }
            self.apply_gates(session);
            self.duck(session);
        }
        let Some(net) = self.net.as_mut() else { return changed };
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
                Incoming::Transport(m, at) => {
                    if !matches!(m, drummachine_live::follow::Transport::Beacon { .. }) {
                        lines.push(format!("transport {m:?}"));
                    }
                    if let Some(bpm) = self.run.on_message(session.live(), &m, at) {
                        // the session transport retimes this window too (not an undoable change here; the host owns the tempo)
                        match session.transport_tempo(f64::from(bpm)) {
                            Ok(true) => lines.push(format!("tempo {} from the session", session.bpm())),
                            Ok(false) => {}
                            Err(e) => lines.push(format!("tempo {bpm} not taken: {e}")),
                        }
                    }
                }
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
        // stopping is always allowed
        if !self.net.as_ref().is_some_and(LiveNet::streaming)
            && let Some(why) = self.locked(weirdnet_songnotes::perm::STREAM_PUBLISH)
        {
            return Err(format!("locked by collab: {why}"));
        }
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
        if !self.net.as_ref().is_some_and(LiveNet::listening)
            && let Some(why) = self.locked(weirdnet_songnotes::perm::STREAM_SUBSCRIBE)
        {
            return Err(format!("locked by collab: {why}"));
        }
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
    /// In collab mode, once the host's collab app answers: the engine follows the session transport, and Play and Stop
    /// ask the host to start or stop it (cheap; call on every poll). Returns whether what the window shows changed.
    pub fn follow_session(&mut self, session: &mut Session) -> bool {
        let (Some(mode), Some(suite)) = (self.mode.as_mut(), self.suite.as_mut()) else { return false };
        if !mode.has_session() {
            return false;
        }
        let mut changed = false;
        let may = matches!(mode.gate(weirdnet_songnotes::perm::TRANSPORT_CONTROL), weirdnet_songnotes::stage::Gate::Allowed);
        let plan = mode.follower().plan().map(|p| (p.rolling, p.bpm_at(0)));
        if !session.external_transport() {
            session.stop();
            session.set_external_transport(true);
            println!("follow the session transport");
            changed = true;
            // a stopped session takes this window's tempo when it may; otherwise this window takes the session's
            if let (Some((false, _)), true, Some(net)) = (plan, may, self.net.as_ref())
                && mode.control(net, weirdnet_songnotes::transport::Control::Tempo { bpm: session.bpm() }).is_ok()
            {
                suite.set_bpm(session.bpm());
                self.session_bpm = Some(session.bpm());
            }
        }
        if let Some(sent) = self.session_bpm
            && (session.bpm() - sent).abs() > 1e-9
            && let Some(net) = self.net.as_ref()
        {
            // a tempo edit here retimes the session when it may, else goes back
            if may && mode.control(net, weirdnet_songnotes::transport::Control::Tempo { bpm: session.bpm() }).is_ok() {
                println!("asked the host for tempo {}", session.bpm());
                self.session_bpm = Some(session.bpm());
            } else {
                let _ = session.set_bpm(sent);
                session.set_message("The session's tempo is set by those who may control the transport");
            }
            changed = true;
        }
        if let Some(play) = session.take_transport_request()
            && let Some(net) = self.net.as_ref()
        {
            let c = if play { weirdnet_songnotes::transport::Control::Start } else { weirdnet_songnotes::transport::Control::Stop };
            match mode.control(net, c) {
                Ok(()) => println!("asked the host to {}", if play { "start" } else { "stop" }),
                Err(e) => {
                    println!("session transport: {e}");
                    session.set_message(format!("The session transport: {e}"));
                    changed = true;
                }
            }
        }
        if let Some(beat) = session.take_locate_request()
            && let Some(net) = self.net.as_ref()
        {
            match mode.control(net, weirdnet_songnotes::transport::Control::Locate { beat }) {
                Ok(()) => println!("asked the host to locate to beat {beat}"),
                Err(e) => {
                    println!("session transport: {e}");
                    session.set_message(format!("The session transport: {e}"));
                    changed = true;
                }
            }
        }
        let step = {
            let f = mode.follower();
            suite.tick(session.live(), &f)
        };
        match step {
            Some(drummachine_live::suite::Step::Tempo(bpm)) => {
                let _ = session.transport_tempo(bpm);
                self.session_bpm = Some(bpm);
                println!("session tempo {bpm}");
                changed = true;
            }
            Some(drummachine_live::suite::Step::Did(a)) => {
                println!("session {a:?}");
                changed = true;
            }
            None => {}
        }
        let rolling = mode.follower().plan().is_some_and(|p| p.rolling);
        if rolling != session.is_playing() {
            session.show_playing(rolling);
            changed = true;
        }
        changed
    }

    /// Post the engine's transport to the audio side (cheap; call on every poll).
    pub fn post_transport(&mut self, session: &Session) {
        if let Some(a) = self.run.tick(session.live(), self.shared.as_deref()) {
            let e = self.run.follower.last_error;
            self.say(&format!("follow {a:?} error={e}"));
        }
    }

    /// Follow a local master (P6e): start the node, trust the user's own instances in the
    /// registry, answer `Prepare` with this instance's latency, and add a registry entry. With
    /// output `none` or `both` the dry and device-output streams start once the loop is known.
    pub fn follow_local(
        &mut self,
        session: &Session,
        instance: drummachine_live::instance::InstanceId,
        output: drummachine_live::instance::Output,
        latency: u32,
        sample_rate: u32,
    ) -> Result<(), String> {
        use drummachine_live::instance::{Entry, Registry, Role};
        if let Some(s) = &self.shared {
            s.out_latency.store(u64::from(latency), std::sync::atomic::Ordering::Relaxed);
        }
        self.post_transport(session);
        let (loop_frames, _) = session.live().loop_size();
        let net = self.net()?;
        for _ in 0..50 {
            if !net.addrs().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let registry = Registry::open(&Registry::default_dir()).map_err(|e| e.to_string())?;
        net.trust_local(registry.clone());
        net.set_ready(drummachine_live::follow::Transport::Ready {
            instance: instance.to_string(),
            output_latency: latency,
            sample_rate,
            loop_frames,
        });
        let entry = registry
            .register(&Entry {
                instance: instance.clone(),
                role: Role::Instance,
                pid: std::process::id(),
                peer: net.me().to_string(),
                addrs: net.addrs(),
                project: session.folder().map(|p| p.display().to_string()),
                output,
                ports: vec![instance.port("dry").to_string(), instance.port("out").to_string()],
                output_latency: latency,
                sample_rate,
                since_ms: weirdnet_songnotes::live::service::now_ms().max(0) as u64,
            })
            .map_err(|e| e.to_string())?;
        self.say(&format!("instance {instance} registered in {} (output {output:?}, latency {latency} frames)", registry.dir().display()));
        if output.streams() {
            let net = self.net.as_mut().expect("started");
            net.dry_on()?;
            net.out_on()?;
            self.say("dry and device-output streams on");
        }
        self.local = Some(Local { instance, output, _entry: entry });
        Ok(())
    }

    /// Start or stop streaming your own voices with loop markers.
    pub fn toggle_dry(&mut self) -> Result<String, String> {
        if !self.net.as_ref().is_some_and(LiveNet::dry_streaming)
            && let Some(why) = self.locked(weirdnet_songnotes::perm::STREAM_PUBLISH)
        {
            return Err(format!("locked by collab: {why}"));
        }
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
        if let Some(why) = self.locked(weirdnet_songnotes::perm::STREAM_RECORD) {
            return Err(format!("locked by collab: {why}"));
        }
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
        if current.is_none()
            && let Some(why) = self.locked(weirdnet_songnotes::perm::STREAM_SUBSCRIBE)
        {
            return Err(format!("locked by collab: {why}"));
        }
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
