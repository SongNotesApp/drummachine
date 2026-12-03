import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:drummachine_app/src/rust/api/engine.dart';
import 'package:drummachine_app/src/rust/frb_generated.dart';

// Spike 2: the Rust engine (cpal, AAudio) started from Dart through flutter_rust_bridge, stats printed to logcat.
// Spike 7: a big pad. Touching it asks Rust for a click; each tap prints where the time went (see docs/spikes/android-bridge-phone.md).
const int buffer = int.fromEnvironment('BUF', defaultValue: 0);

Future<void> main() async {
  await RustLib.init();
  runApp(const SpikeApp());
}

class SpikeApp extends StatefulWidget {
  const SpikeApp({super.key});
  @override
  State<SpikeApp> createState() => _SpikeAppState();
}

class _SpikeAppState extends State<SpikeApp> {
  final List<String> lines = [];
  final List<double> totals = [];
  int taps = 0;

  @override
  void initState() {
    super.initState();
    unawaited(run());
  }

  void log(String s) {
    // ignore: avoid_print
    print('SPIKE $s');
    if (mounted) setState(() => lines.add(s));
  }

  Future<void> run() async {
    final t0 = DateTime.now();
    final r = await startEngine(sampleRate: 48000, bufferFrames: buffer);
    log('start (buffer=$buffer): $r, took ${DateTime.now().difference(t0).inMilliseconds} ms');
    log('stretch: ${await stretchProbe()}');
    for (var i = 0; i < 12; i++) {
      await Future<void>.delayed(const Duration(seconds: 1));
      final s = await engineStats();
      log('stats t=${i + 1}s status="${s.status}" callbacks=${s.callbacks} frames=${s.framesMin}..${s.framesMax} '
          'interval mean=${s.intervalMeanMs.toStringAsFixed(2)} max=${s.intervalMaxMs.toStringAsFixed(2)} ms '
          'playback-latency=${s.playbackLatencyMs.toStringAsFixed(2)} ms xruns=${s.xruns}');
    }
    log('done');
  }

  // Spike 7. The first thing the handler does is call Rust (synchronous, atomics only); the report is read back once the click has played.
  void onTap(PointerDownEvent e) {
    final seq = triggerTap(eventMicros: e.timeStamp.inMicroseconds);
    taps++;
    unawaited(report(seq));
  }

  Future<void> report(BigInt seq) async {
    for (var i = 0; i < 40; i++) {
      await Future<void>.delayed(const Duration(milliseconds: 25));
      final r = await tapReport(seq: seq);
      if (r == null) continue;
      final total = r.inputToBridgeMs + r.bridgeToCallbackMs + r.bufferMs;
      final clockOk = r.inputToBridgeMs >= 0 && r.inputToBridgeMs < 500;
      if (clockOk) totals.add(total);
      log('tap #$seq touch->bridge=${r.inputToBridgeMs.toStringAsFixed(1)} bridge->callback=${r.bridgeToCallbackMs.toStringAsFixed(1)} '
          'callback->device=${r.bufferMs.toStringAsFixed(1)} total~${total.toStringAsFixed(1)} ms'
          '${clockOk ? '' : ' (touch clock not comparable: ignore touch->bridge)'}');
      if (totals.length >= 10 && totals.length % 10 == 0) {
        final sorted = [...totals]..sort();
        log('SUMMARY ${totals.length} taps total~ median=${sorted[sorted.length ~/ 2].toStringAsFixed(1)} '
            'p90=${sorted[(sorted.length * 9) ~/ 10].toStringAsFixed(1)} max=${sorted.last.toStringAsFixed(1)} ms');
      }
      return;
    }
    log('tap #$seq: no report (the audio callback did not pick it up in 1 s)');
  }

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      home: Scaffold(
        body: SafeArea(
          child: Column(children: [
            Expanded(child: ListView(children: [for (final l in lines.reversed) Text(l, style: const TextStyle(fontSize: 11))])),
            Listener(
              onPointerDown: onTap,
              child: Container(
                height: 280,
                width: double.infinity,
                color: Colors.deepOrange,
                alignment: Alignment.center,
                child: const Text('TAP', style: TextStyle(fontSize: 48, color: Colors.white)),
              ),
            ),
          ]),
        ),
      ),
    );
  }
}
