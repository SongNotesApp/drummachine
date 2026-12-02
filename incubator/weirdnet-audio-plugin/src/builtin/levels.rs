use crate::{ParamSpec, ParamValues, Plugin, PluginError};
use weirdnet_waveform::Waveform;

/// `weirdnet.levels`: normalise to a target, hold a ceiling, pan.
///
/// | Parameter | Range | Default |
/// | --- | --- | --- |
/// | `target` | `off`, `peak` or `rms` | `off` |
/// | `target_db` | -60 to 0 dBFS | -1 |
/// | `ceiling_db` | -60 to 0 dBFS | 0 |
/// | `pan` | -1 (left) to 1 (right) | 0 |
///
/// The steps run in that order. `target` scales the whole waveform so its peak or RMS sits at `target_db` (silence stays silent). The ceiling
/// then scales the waveform down, never clips, if its peak is above `ceiling_db`; so `rms` normalising cannot push the peak past the ceiling.
/// Pan is constant-power balance and needs a stereo waveform; a non-zero pan on any other channel count is
/// [`PluginError::UnsupportedFormat`].
///
/// The defaults leave audio inside full scale unchanged.
pub struct Levels;

fn specs() -> &'static [ParamSpec] {
    use std::sync::OnceLock;
    static SPECS: OnceLock<Vec<ParamSpec>> = OnceLock::new();
    SPECS.get_or_init(|| {
        vec![
            ParamSpec::choice("target", &["off", "peak", "rms"], "off"),
            ParamSpec::float("target_db", -60.0, 0.0, -1.0, "dBFS"),
            ParamSpec::float("ceiling_db", -60.0, 0.0, 0.0, "dBFS"),
            ParamSpec::float("pan", -1.0, 1.0, 0.0, ""),
        ]
    })
}

impl Plugin for Levels {
    fn id(&self) -> &'static str {
        "weirdnet.levels"
    }

    fn params(&self) -> &[ParamSpec] {
        specs()
    }

    fn process(&self, input: &Waveform, values: &ParamValues) -> Result<Waveform, PluginError> {
        let pan = values.float("pan") as f32;
        if pan != 0.0 && input.channels() != 2 {
            return Err(PluginError::UnsupportedFormat);
        }
        let target_db = values.float("target_db") as f32;
        let mut out = match values.choice("target") {
            "peak" => input.normalize_peak(target_db)?,
            "rms" => input.normalize_rms(target_db)?,
            _ => input.clone(),
        };
        out = out.limit_peak(values.float("ceiling_db") as f32)?;
        Ok(out.pan_if_stereo(pan)?)
    }
}

trait PanIfStereo {
    fn pan_if_stereo(&self, pan: f32) -> Result<Waveform, weirdnet_waveform::WaveformError>;
}

impl PanIfStereo for Waveform {
    fn pan_if_stereo(&self, pan: f32) -> Result<Waveform, weirdnet_waveform::WaveformError> {
        if pan == 0.0 { Ok(self.clone()) } else { self.pan(pan) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Registry;

    fn run(input: &Waveform, v: ParamValues) -> Result<Waveform, PluginError> {
        Registry::with_builtins().process("weirdnet.levels", input, &v)
    }

    fn db(x: f32) -> f32 {
        weirdnet_dsp::db_to_linear(x)
    }

    #[test]
    fn default_changes_nothing_for_mono_and_stereo() {
        for ch in [1u16, 2] {
            let w = Waveform::new(48_000, ch, vec![0.5; 10 * usize::from(ch)]).unwrap();
            assert_eq!(run(&w, ParamValues::new()).unwrap(), w);
        }
    }

    #[test]
    fn peak_target() {
        let w = Waveform::new(48_000, 1, vec![0.1, -0.2, 0.05]).unwrap();
        let out = run(&w, ParamValues::new().with_choice("target", "peak").with_float("target_db", -6.0)).unwrap();
        assert!((out.peak() - db(-6.0)).abs() < 1e-5, "{}", out.peak());
        assert!(out.samples()[1] < 0.0, "the shape and sign are kept");
    }

    #[test]
    fn rms_target_and_the_ceiling_stops_the_peak() {
        let w = Waveform::new(48_000, 1, vec![0.9, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]).unwrap();
        let out = run(&w, ParamValues::new().with_choice("target", "rms").with_float("target_db", -6.0)).unwrap();
        assert!(out.peak() <= 1.0 + 1e-6, "ceiling 0 dBFS holds: {}", out.peak());
        let out = run(&w, ParamValues::new().with_choice("target", "rms").with_float("target_db", -20.0).with_float("ceiling_db", -30.0)).unwrap();
        assert!((out.peak() - db(-30.0)).abs() < 1e-5);
        let quiet = run(&w, ParamValues::new().with_choice("target", "rms").with_float("target_db", -30.0)).unwrap();
        assert!((quiet.rms_db() + 30.0).abs() < 0.01, "{}", quiet.rms_db());
    }

    #[test]
    fn ceiling_scales_down_and_leaves_quiet_audio_alone() {
        let hot = Waveform::new(48_000, 1, vec![2.0, -1.0, 0.5]).unwrap();
        let out = run(&hot, ParamValues::new()).unwrap();
        assert_eq!(out.samples(), &[1.0, -0.5, 0.25], "scaled, not clipped");
        let quiet = Waveform::new(48_000, 1, vec![0.25, -0.1]).unwrap();
        assert_eq!(run(&quiet, ParamValues::new().with_float("ceiling_db", -6.0)).unwrap(), quiet);
    }

    #[test]
    fn silence_stays_silent_with_any_target() {
        let w = Waveform::silence(48_000, 2, 10).unwrap();
        for t in ["peak", "rms"] {
            assert_eq!(run(&w, ParamValues::new().with_choice("target", t)).unwrap(), w);
        }
    }

    #[test]
    fn pan_is_constant_power_and_needs_stereo() {
        let w = Waveform::new(48_000, 2, vec![0.5, 0.5, 0.5, 0.5]).unwrap();
        let left = run(&w, ParamValues::new().with_float("pan", -1.0)).unwrap();
        assert!(left.samples()[1].abs() < 1e-6 && (left.samples()[0] - 0.5 * std::f32::consts::SQRT_2).abs() < 1e-5);
        let mid = run(&w, ParamValues::new().with_float("pan", 0.5)).unwrap();
        let power = mid.samples()[0].powi(2) + mid.samples()[1].powi(2);
        assert!((power - 0.5).abs() < 1e-5, "power is the centre's: {power}");
        let mono = Waveform::new(48_000, 1, vec![0.5]).unwrap();
        assert_eq!(run(&mono, ParamValues::new().with_float("pan", 0.3)), Err(PluginError::UnsupportedFormat));
        assert_eq!(run(&mono, ParamValues::new().with_float("pan", 0.0)).unwrap(), mono, "no pan needs no stereo");
    }

    #[test]
    fn out_of_range_values_are_rejected() {
        let w = Waveform::silence(48_000, 2, 1).unwrap();
        for (name, x) in [("pan", 1.1), ("target_db", 0.5), ("ceiling_db", 1.0), ("ceiling_db", -61.0)] {
            assert!(matches!(run(&w, ParamValues::new().with_float(name, x)), Err(PluginError::InvalidParam { .. })), "{name}={x}");
        }
        assert!(matches!(run(&w, ParamValues::new().with_choice("target", "loudness")), Err(PluginError::InvalidParam { .. })));
    }
}
