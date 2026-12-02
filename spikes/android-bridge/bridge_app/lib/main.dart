import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:bridge_app/src/rust/api/engine.dart';
import 'package:bridge_app/src/rust/frb_generated.dart';

// Spike 2: the Rust engine (cpal, AAudio) started from Dart through flutter_rust_bridge, stats printed to logcat.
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

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      home: Scaffold(
        body: SafeArea(child: ListView(children: [for (final l in lines) Text(l)])),
      ),
    );
  }
}
