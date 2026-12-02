//! The released Weirdnet audio crates work together as this app will use them: a waveform, a plugin chain, a player on a manual sink,
//! and the WAV that comes out reads back through `weirdnet-media`.

use weirdnet_audio_engine::{AudioSink, ManualSink, SinkConfig, WaveformPlayer};
use weirdnet_audio_plugin::{ParamValues, PluginInstance, Registry, apply_chain, chain_cache_key, waveform_hash};
use weirdnet_media::pcm::decode_wav;
use weirdnet_media::waveform::{FadeCurve, MixSource, WavFormat, Waveform, mix};

fn chain() -> Vec<PluginInstance> {
    vec![
        PluginInstance::new("weirdnet.frequencies", ParamValues::new().with_choice("type", "low").with_float("cutoff_hz", 800.0)),
        PluginInstance::new("weirdnet.gain", ParamValues::new().with_float("gain_db", -6.0)),
    ]
}

#[test]
fn mix_chain_play_and_write_a_wav() {
    let kick = Waveform::tone(48_000, 60.0, 4_800, 0.8).unwrap().fade_out(2_400, FadeCurve::EqualPower);
    let hat = Waveform::tone(48_000, 8_000.0, 1_200, 0.3).unwrap();
    let bar = mix(&[MixSource::new(&kick), MixSource::new(&hat).with_gain(0.5).at(2_400)]).unwrap();

    let registry = Registry::with_builtins();
    let processed = apply_chain(&registry, &bar, &chain()).unwrap();
    assert_eq!(processed.frames(), bar.frames());
    assert!(processed.peak() < bar.peak(), "the gain and the low-pass lower the peak");
    let key = chain_cache_key(&registry, &waveform_hash(&bar), &chain()).unwrap();
    assert_eq!(key, chain_cache_key(&registry, &waveform_hash(&bar), &chain()).unwrap(), "the key is stable");

    let config = SinkConfig::new(48_000, 1);
    let (player, control) = WaveformPlayer::new(processed.clone(), &config).unwrap();
    let mut sink = ManualSink::new();
    let _running = sink.start(config, player.into_render()).unwrap();
    control.play();
    let played = sink.render_block(processed.frames()).unwrap();
    assert_eq!(played, processed.samples(), "the player renders the waveform sample for sample");

    let wav = processed.to_wav(WavFormat::Pcm16);
    let back = decode_wav(&wav).unwrap();
    assert_eq!((back.sample_rate, back.channels, back.samples.len()), (48_000, 1, processed.frames()));
}
