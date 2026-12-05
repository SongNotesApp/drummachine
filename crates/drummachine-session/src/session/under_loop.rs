//! The backing track under the loop strip: in the Loop and Newest pass views it plays with the loop, in step, from where the playhead
//! last stood in the arrangement (or the song), so a pattern can be tried against a part of the track. By default it runs on, a new
//! stretch of the track each trip around the loop, the way the beat has to hold up over the song; Repeat plays the same stretch under
//! every trip instead. While recording is armed it repeats, so a recorded pass stays one loop long. The volume and mute are the
//! backing track's own. See `drummachine_core::backing::UnderLoop`.

use super::{Session, View};
use drummachine_core::CoreError;
use drummachine_core::backing::UnderLoop;
use drummachine_core::time::TICKS_PER_BEAT;

impl Session {
    /// Whether the backing track plays under the loop strip (on unless switched off; it needs a track that sounds).
    pub fn loop_backing(&self) -> bool {
        self.loop_backing
    }

    /// Whether it repeats one stretch under every trip (else it runs on).
    pub fn loop_backing_repeats(&self) -> bool {
        self.loop_backing_repeat
    }

    /// Where in the song (in beats) the track starts under the loop.
    pub fn loop_backing_from_beats(&self) -> f64 {
        self.song_beat
    }

    pub fn toggle_loop_backing(&mut self) -> Result<(), CoreError> {
        self.loop_backing = !self.loop_backing;
        self.resync()?;
        self.message = Some(if self.loop_backing {
            format!("The backing track plays under the loop from bar {}", self.song_bar_text())
        } else {
            "The loop plays without the backing track".into()
        });
        Ok(())
    }

    pub fn toggle_loop_backing_repeat(&mut self) -> Result<(), CoreError> {
        self.loop_backing_repeat = !self.loop_backing_repeat;
        self.resync()?;
        self.message = Some(if self.loop_backing_repeat {
            "The same stretch of the backing track repeats under every trip".into()
        } else {
            "The backing track runs on under the loop".into()
        });
        Ok(())
    }

    fn song_bar_text(&self) -> String {
        super::number_text((self.song_beat / f64::from(drummachine_core::BEATS_PER_BAR)).floor() + 1.0)
    }

    /// What the engine is told to play under the loop now, if anything.
    pub(super) fn under_loop(&self) -> Option<UnderLoop> {
        self.project.backing.as_ref().filter(|b| b.sounds())?;
        if !self.loop_backing || !matches!(self.view, View::Loop | View::Pass) || self.selected.is_some() {
            return None;
        }
        let rate = self.live.timing().sample_rate.max(1);
        let tick = (self.song_beat.max(0.0) * f64::from(TICKS_PER_BEAT)).round() as u64;
        Some(UnderLoop {
            from_frame: self.project.tempo.tick_to_frame(tick, rate),
            repeat: self.loop_backing_repeat || self.armed || self.rec.is_some(),
        })
    }

    /// Remembers where the song's playhead is: after a seek in the Arrangement or Song view, or when leaving one while it plays (a
    /// stopped transport stays where the last seek put it).
    pub(super) fn note_song_beat(&mut self, beats: Option<f64>) {
        if matches!(self.view, View::Arrangement | View::Song)
            && let Some(b) = beats.or_else(|| self.playing.then(|| self.playhead_beats()).flatten())
            && b.is_finite()
        {
            self.song_beat = b.max(0.0);
        }
    }
}
