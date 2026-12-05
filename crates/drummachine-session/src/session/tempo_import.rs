//! The tempo of an imported WAV: a sound with a beat sets the song's tempo, and the window shows what was found where the user can
//! change it. A clear beat is applied (one Undo takes it back, and the notice has a button that does); an unclear one is only offered.
//! A drum hit, a short sample or a sound without a beat says nothing.

use super::Session;
use drummachine_core::CoreError;
use drummachine_core::tempo::{self, CONFIDENT, WORTH_OFFERING};
use drummachine_core::time::Tempo;
use weirdnet_media::waveform::Waveform;

/// The undo name of a tempo taken from a WAV.
const WHAT: &str = "the tempo taken from the WAV";

/// What detection found in the last imported WAV, for the notice that shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct TempoNotice {
    /// The file the tempo came from, without its folder.
    pub file: String,
    /// The tempo found (or typed over it since), in BPM.
    pub bpm: f64,
    /// How sure detection was, 0 to 1.
    pub confidence: f32,
    /// The song's tempo before the import: where Revert goes back to.
    pub previous: f64,
}

impl Session {
    /// The notice for the last imported WAV that had a beat, until it is dismissed or the project is replaced.
    pub fn tempo_notice(&self) -> Option<&TempoNotice> {
        self.tempo_notice.as_ref()
    }

    /// Whether the song's tempo is the one in the notice now (else it is only offered).
    pub fn tempo_notice_applied(&self) -> bool {
        self.tempo_notice.as_ref().is_some_and(|n| (self.project.tempo.bpm - n.bpm).abs() < 1e-9)
    }

    /// Looks for a beat in the WAV `bytes` of `file` and acts on it: sets the tempo when it is clear, offers it when it is not, and
    /// says nothing for a pad sound with no beat to speak of (a drum hit).
    pub(super) fn offer_tempo_from(&mut self, file: &str, bytes: &[u8]) {
        self.find_tempo(file, bytes, false);
    }

    /// Like [`Session::offer_tempo_from`], for when the user asked (Detect BPM, or a backing track, which is loaded for its beat):
    /// any tempo found is shown, however unsure, and finding none is said.
    pub(super) fn ask_tempo_from(&mut self, file: &str, bytes: &[u8]) {
        self.find_tempo(file, bytes, true);
    }

    fn find_tempo(&mut self, file: &str, bytes: &[u8], asked: bool) {
        // a new sound's notice replaces the old one; a Detect that finds nothing leaves the notice there is
        if !asked {
            self.tempo_notice = None;
        }
        if self.read_only.is_some() {
            return;
        }
        let wave = Waveform::from_wav(bytes).ok();
        let floor = if asked { 0.0 } else { WORTH_OFFERING };
        let Some(found) = wave.as_ref().and_then(tempo::detect).filter(|f| f.confidence >= floor && f.bpm.is_finite()) else {
            if asked {
                self.message = Some(match wave {
                    Some(w) if w.duration_secs() < tempo::MIN_SECS => {
                        format!("{file} is too short to find a tempo in (under {} s)", super::number_text(tempo::MIN_SECS))
                    }
                    _ => format!("No beat found in {file}: the tempo stays {}", super::number_text(self.project.tempo.bpm)),
                });
            }
            return;
        };
        self.tempo_notice = None;
        let bpm = tempo::round_bpm(found.bpm);
        self.last_found = Some((file.to_string(), bpm));
        let previous = self.project.tempo.bpm;
        self.tempo_notice = Some(TempoNotice { file: file.to_string(), bpm, confidence: found.confidence, previous });
        if found.confidence < CONFIDENT {
            self.message =
                Some(format!("{file} may be {} BPM (not sure): the tempo stays {}", super::number_text(bpm), super::number_text(previous)));
        } else if (previous - bpm).abs() < 1e-9 {
            self.message = Some(format!("{file} is {} BPM, the tempo already", super::number_text(bpm)));
        } else if self.set_tempo_from_notice(bpm).is_ok() {
            self.message = Some(format!("Tempo set to {} BPM from {file}", super::number_text(bpm)));
        }
    }

    fn set_tempo_from_notice(&mut self, bpm: f64) -> Result<(), CoreError> {
        let bpm = bpm.clamp(Tempo::MIN_BPM, Tempo::MAX_BPM);
        self.edit(WHAT, |s| {
            s.discard_recording();
            s.project.set_tempo(bpm)
        })
    }

    /// Sets the tempo to the notice's value (what Use does for a tempo that was only offered, and what typing over it does).
    pub fn use_notice_tempo(&mut self, bpm: f64) -> Result<(), CoreError> {
        let Some(notice) = self.tempo_notice.as_mut() else { return Ok(()) };
        notice.bpm = bpm.clamp(Tempo::MIN_BPM, Tempo::MAX_BPM);
        let (bpm, file) = (notice.bpm, notice.file.clone());
        if (self.project.tempo.bpm - bpm).abs() < 1e-9 {
            return Ok(());
        }
        self.set_tempo_from_notice(bpm)?;
        self.message = Some(format!("Tempo set to {} BPM from {file}", super::number_text(bpm)));
        Ok(())
    }

    /// Puts the tempo back to what it was before the import, as one more change that Undo can take back. The notice stays, with
    /// the detected tempo offered again.
    pub fn revert_notice_tempo(&mut self) -> Result<(), CoreError> {
        let Some(previous) = self.tempo_notice.as_ref().map(|n| n.previous) else { return Ok(()) };
        self.set_tempo_from_notice(previous)?;
        self.message = Some(format!("Tempo back to {} BPM", super::number_text(previous)));
        Ok(())
    }

    /// The last tempo detection found, with the file it came from (what the Detect BPM buttons show).
    pub fn last_found_tempo(&self) -> Option<(&str, f64)> {
        self.last_found.as_ref().map(|(f, b)| (f.as_str(), *b))
    }

    /// Looks for the backing track's tempo again and shows the notice, even if it was closed.
    pub fn detect_backing_tempo(&mut self) -> Result<(), CoreError> {
        let b = self.project.backing.as_ref().ok_or_else(|| CoreError::Invalid("there is no backing track".into()))?;
        let (file, source) = (format!("{}.wav", b.name), b.source);
        let bytes = self.store.get(&source)?;
        self.ask_tempo_from(&file, &bytes);
        Ok(())
    }

    /// Looks for the tempo of pad `pad`'s sound and shows the notice.
    pub fn detect_pad_tempo(&mut self, pad: usize) -> Result<(), CoreError> {
        let inst = self
            .project
            .keys
            .get(pad)
            .and_then(|k| k.instrument)
            .and_then(|i| self.project.instrument(i))
            .ok_or_else(|| CoreError::Invalid(format!("pad {} has no sound", pad + 1)))?;
        let (file, source) = (inst.name.clone(), inst.source);
        let bytes = self.store.get(&source)?;
        self.ask_tempo_from(&file, &bytes);
        Ok(())
    }

    /// Closes the notice, keeping the tempo as it is.
    pub fn dismiss_tempo_notice(&mut self) {
        self.tempo_notice = None;
    }
}

#[cfg(test)]
mod tests;
