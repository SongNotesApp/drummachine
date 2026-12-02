//! The whole path the example takes: WAV bytes in, chain, WAV bytes out, read back by `weirdnet-media`.

use weirdnet_audio_plugin::{ParamValues, PluginInstance, Registry, apply_chain, chain_cache_key, waveform_hash};
use weirdnet_media::pcm::{Pcm, decode_wav, encode_wav};
use weirdnet_waveform::{WavFormat, Waveform};

fn input_wav() -> Vec<u8> {
    let samples: Vec<i16> = (0..4800).map(|i| ((i as f32 * 0.05).sin() * 12_000.0) as i16).collect();
    encode_wav(&Pcm::new(48_000, 1, samples))
}

fn chain() -> Vec<PluginInstance> {
    vec![
        PluginInstance::new("weirdnet.frequencies", ParamValues::new().with_choice("type", "low").with_float("cutoff_hz", 600.0)),
        PluginInstance::new("weirdnet.gain", ParamValues::new().with_float("gain_db", -6.0)),
        PluginInstance::new("weirdnet.levels", ParamValues::new().with_choice("target", "peak").with_float("target_db", -3.0)),
    ]
}

#[test]
fn wav_in_chain_wav_out() {
    let registry = Registry::with_builtins();
    let input = Waveform::from_wav(&input_wav()).unwrap();
    let out = apply_chain(&registry, &input, &chain()).unwrap();
    assert_eq!((out.sample_rate(), out.channels(), out.frames()), (48_000, 1, 4800));
    assert!((out.peak_db() + 3.0).abs() < 0.01, "normalised to -3 dBFS after the filter and gain: {}", out.peak_db());
    for format in [WavFormat::Pcm16, WavFormat::Pcm24, WavFormat::Float32] {
        let back = Waveform::from_wav(&out.to_wav(format)).unwrap();
        assert_eq!(back.frames(), out.frames());
        assert!((back.peak_db() - out.peak_db()).abs() < 0.01, "{format:?}");
    }
    let pcm = decode_wav(&out.to_wav(WavFormat::Pcm16)).unwrap();
    assert_eq!((pcm.sample_rate, pcm.channels, pcm.samples.len()), (48_000, 1, 4800), "weirdnet-media reads what we write");
}

#[test]
fn the_same_input_and_chain_always_give_the_same_bytes_and_key() {
    let registry = Registry::with_builtins();
    let input = Waveform::from_wav(&input_wav()).unwrap();
    let a = apply_chain(&registry, &input, &chain()).unwrap().to_wav(WavFormat::Float32);
    let b = apply_chain(&registry, &input, &chain()).unwrap().to_wav(WavFormat::Float32);
    assert_eq!(a, b, "plugins are deterministic");
    let h = waveform_hash(&input);
    assert_eq!(chain_cache_key(&registry, &h, &chain()).unwrap(), chain_cache_key(&registry, &h, &chain()).unwrap());
}
