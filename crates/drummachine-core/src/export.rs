//! Audio file formats for export: WAV in Rust, and FLAC, MP3 and Opus through the hardened ffmpeg runner of `weirdnet-media`.
//!
//! The mix is handed to ffmpeg as a 32-bit float WAV on a pipe, so nothing is rounded before the encoder. ffmpeg is looked up by the
//! caller (`weirdnet_media::ffmpeg::Runner::locate`); without it only WAV works, and the error says so. Desktop only: phones export WAV.

use crate::error::{CoreError, invalid};
use std::path::Path;
use weirdnet_media::ffmpeg::{Exec, Input, Job};
use weirdnet_media::waveform::{WavFormat, Waveform};

/// A file format a mix or a sound can be exported as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportFormat {
    /// 24-bit PCM WAV, written in Rust.
    #[default]
    Wav,
    /// 24-bit FLAC (lossless).
    Flac,
    /// MP3 at about 190 kbit/s (LAME quality 2).
    Mp3,
    /// Opus in an Ogg file at 160 kbit/s.
    Opus,
}

impl ExportFormat {
    pub const ALL: [ExportFormat; 4] = [ExportFormat::Wav, ExportFormat::Flac, ExportFormat::Mp3, ExportFormat::Opus];

    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Wav => "wav",
            ExportFormat::Flac => "flac",
            ExportFormat::Mp3 => "mp3",
            ExportFormat::Opus => "opus",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ExportFormat::Wav => "WAV",
            ExportFormat::Flac => "FLAC",
            ExportFormat::Mp3 => "MP3",
            ExportFormat::Opus => "Opus",
        }
    }

    /// The format a file name asks for by its extension (`wav`, `flac`, `mp3`, `opus` or `ogg`, any case), if it names one.
    pub fn from_path(path: &Path) -> Option<ExportFormat> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "wav" | "wave" => Some(ExportFormat::Wav),
            "flac" => Some(ExportFormat::Flac),
            "mp3" => Some(ExportFormat::Mp3),
            "opus" | "ogg" => Some(ExportFormat::Opus),
            _ => None,
        }
    }

    /// The next format in the order WAV, FLAC, MP3, Opus, and round again.
    pub fn next(self) -> ExportFormat {
        let at = Self::ALL.iter().position(|f| *f == self).unwrap_or(0);
        Self::ALL[(at + 1) % Self::ALL.len()]
    }

    /// Whether the format needs ffmpeg.
    pub fn needs_ffmpeg(self) -> bool {
        self != ExportFormat::Wav
    }

    fn ffmpeg_args(self) -> (&'static [&'static str], &'static str) {
        match self {
            ExportFormat::Wav => (&[], "wav"),
            ExportFormat::Flac => (&["-c:a", "flac", "-sample_fmt", "s32", "-bits_per_raw_sample", "24"], "flac"),
            ExportFormat::Mp3 => (&["-c:a", "libmp3lame", "-q:a", "2"], "mp3"),
            ExportFormat::Opus => (&["-c:a", "libopus", "-b:a", "160k"], "ogg"),
        }
    }
}

/// `wave` as the bytes of a file in `format`. `exec` is only used for the formats that need ffmpeg (pass `None` when there is none: those
/// then fail with a message that says what is missing). `max_bytes` bounds ffmpeg's output.
pub fn encode(exec: Option<&dyn Exec>, wave: &Waveform, format: ExportFormat, max_bytes: u64) -> Result<Vec<u8>, CoreError> {
    if format == ExportFormat::Wav {
        return Ok(wave.to_wav(WavFormat::Pcm24));
    }
    let exec = exec.ok_or_else(|| {
        invalid(format!(
            "{} export needs ffmpeg, which was not found: install it, or set DRUMMACHINE_FFMPEG to an ffmpeg binary (with ffprobe beside it). WAV works without it",
            format.label()
        ))
    })?;
    let (codec, muxer) = format.ffmpeg_args();
    let job = Job::ffmpeg(Input::bytes(wave.to_wav(WavFormat::Float32)))
        .before_input(["-f", "wav"])
        .args(["-vn", "-map_metadata", "-1"])
        .args(codec.iter().copied())
        .args(["-f", muxer, "pipe:1"])
        .max_output(max_bytes);
    exec.exec(&job).map_err(|e| invalid(format!("{} export failed: {e}", format.label())))
}
