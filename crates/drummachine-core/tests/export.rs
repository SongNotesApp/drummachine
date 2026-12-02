//! Export formats: WAV in Rust, FLAC, MP3 and Opus through ffmpeg (skipped without ffmpeg unless DRUMMACHINE_REQUIRE_FFMPEG is set).

use drummachine_core::ExportFormat;
use drummachine_core::export::encode;
use std::path::Path;
use weirdnet_media::ffmpeg::Runner;
use weirdnet_media::waveform::{WavFormat, Waveform};

fn mix() -> Waveform {
    let mono = Waveform::tone(48_000, 440.0, 48_000, 0.5).unwrap(); // one second
    mono.to_stereo().unwrap()
}

fn runner() -> Option<Runner> {
    match Runner::locate(Some("DRUMMACHINE_FFMPEG")) {
        Ok(r) => Some(r),
        Err(e) => {
            assert!(std::env::var_os("DRUMMACHINE_REQUIRE_FFMPEG").is_none(), "ffmpeg is required here: {e}");
            eprintln!("skipping: {e}");
            None
        }
    }
}

#[test]
fn formats_are_named_by_extension_and_cycle() {
    for (name, f) in [
        ("a.wav", ExportFormat::Wav),
        ("a.FLAC", ExportFormat::Flac),
        ("x/y.mp3", ExportFormat::Mp3),
        ("a.opus", ExportFormat::Opus),
        ("a.ogg", ExportFormat::Opus),
    ] {
        assert_eq!(ExportFormat::from_path(Path::new(name)), Some(f), "{name}");
    }
    assert_eq!(ExportFormat::from_path(Path::new("mix")), None);
    assert_eq!(ExportFormat::from_path(Path::new("mix.txt")), None);
    let mut f = ExportFormat::Wav;
    let mut seen = vec![f];
    for _ in 0..4 {
        f = f.next();
        seen.push(f);
    }
    assert_eq!(seen, [ExportFormat::Wav, ExportFormat::Flac, ExportFormat::Mp3, ExportFormat::Opus, ExportFormat::Wav]);
}

#[test]
fn wav_needs_no_ffmpeg_and_the_others_say_what_is_missing() {
    let w = mix();
    assert_eq!(encode(None, &w, ExportFormat::Wav, 1 << 30).unwrap(), w.to_wav(WavFormat::Pcm24));
    let e = encode(None, &w, ExportFormat::Mp3, 1 << 30).unwrap_err().to_string();
    assert!(e.contains("MP3") && e.contains("ffmpeg") && e.contains("DRUMMACHINE_FFMPEG") && e.contains("WAV works"), "{e}");
}

#[test]
fn flac_is_24_bit_stereo_at_the_mix_rate_and_decodes_to_the_same_audio() {
    let Some(r) = runner() else { return };
    let w = mix();
    let b = encode(Some(&r), &w, ExportFormat::Flac, 1 << 30).unwrap();
    assert_eq!(&b[..4], b"fLaC");
    let si = &b[8..];
    let rate = (u32::from(si[10]) << 12) | (u32::from(si[11]) << 4) | (u32::from(si[12]) >> 4);
    let channels = ((si[12] >> 1) & 7) + 1;
    let bits = (((si[12] & 1) << 4) | (si[13] >> 4)) + 1;
    assert_eq!((rate, channels, bits), (48_000, 2, 24));
    // Lossless: decoding it again gives the 24-bit samples of the mix.
    use weirdnet_media::ffmpeg::{Exec, Input, Job};
    let wav = r.exec(&Job::ffmpeg(Input::bytes(b)).args(["-vn", "-c:a", "pcm_s24le", "-f", "wav", "pipe:1"])).unwrap();
    let back = Waveform::from_wav(&wav).unwrap();
    assert_eq!((back.frames(), back.channels()), (w.frames(), 2));
    let worst = back.samples().iter().zip(w.samples()).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
    assert!(worst < 2e-7, "lossless to 24 bits, worst difference {worst}");
}

#[test]
fn mp3_and_opus_are_real_files_of_about_the_right_length() {
    let Some(r) = runner() else { return };
    let w = mix();
    let mp3 = encode(Some(&r), &w, ExportFormat::Mp3, 1 << 30).unwrap();
    assert!(mp3.starts_with(b"ID3") || (mp3[0] == 0xFF && mp3[1] & 0xE0 == 0xE0), "an MP3 stream");
    assert!((3_000..80_000).contains(&mp3.len()), "{} bytes for one second (variable rate, a pure tone is cheap)", mp3.len());
    assert_decodes_to_about_a_second(&r, mp3);
    let opus = encode(Some(&r), &w, ExportFormat::Opus, 1 << 30).unwrap();
    assert_eq!(&opus[..4], b"OggS");
    assert!(opus.windows(8).any(|x| x == b"OpusHead"));
    assert!((3_000..60_000).contains(&opus.len()), "{} bytes for one second", opus.len());
    assert_decodes_to_about_a_second(&r, opus);
}

#[test]
fn the_output_bound_is_kept() {
    let Some(r) = runner() else { return };
    assert!(encode(Some(&r), &mix(), ExportFormat::Flac, 1_000).is_err(), "a bound smaller than the file is an error, not a cut file");
}

fn assert_decodes_to_about_a_second(r: &Runner, bytes: Vec<u8>) {
    use weirdnet_media::ffmpeg::{Exec, Input, Job};
    let wav =
        r.exec(&Job::ffmpeg(Input::bytes(bytes)).args(["-vn", "-ar", "48000", "-ac", "2", "-c:a", "pcm_s16le", "-f", "wav", "pipe:1"])).unwrap();
    let back = Waveform::from_wav(&wav).unwrap();
    // Encoders add a little priming and padding, so allow 60 ms either way.
    assert!((back.frames() as i64 - 48_000).abs() < 2_900, "{} frames", back.frames());
    assert!(back.peak() > 0.3, "the tone is still there: peak {}", back.peak());
}
