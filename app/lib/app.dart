import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:drummachine_app/backend.dart';
import 'package:drummachine_app/ui/loop_strip.dart';
import 'package:drummachine_app/ui/pad_grid.dart';
import 'package:drummachine_app/ui/transport.dart';

const Color bg = Color(0xFF14161A);
const Color panel = Color(0xFF1D2026);
const Color accent = Color(0xFFE6A23C);

/// The phone UI: a big multitouch pad grid first, a compact transport bar on top, the loop strip as a panel. Portrait puts the strip
/// under the pads; landscape puts it beside them.
class DrumApp extends StatelessWidget {
  const DrumApp({super.key, required this.backend, this.exportDir = ''});
  final DrumBackend backend;
  final String exportDir;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Drum machine',
      debugShowCheckedModeBanner: false,
      theme: ThemeData(
        brightness: Brightness.dark,
        scaffoldBackgroundColor: bg,
        colorScheme: const ColorScheme.dark(primary: accent, surface: panel),
      ),
      home: DrumScreen(backend: backend, exportDir: exportDir),
    );
  }
}

class DrumScreen extends StatefulWidget {
  const DrumScreen({super.key, required this.backend, this.exportDir = '', this.pollInterval = const Duration(milliseconds: 33)});
  final DrumBackend backend;
  final String exportDir;
  final Duration pollInterval;

  @override
  State<DrumScreen> createState() => _DrumScreenState();
}

class _DrumScreenState extends State<DrumScreen> with WidgetsBindingObserver {
  late Snapshot snap;
  Timer? timer;
  String lastMessage = '';

  DrumBackend get be => widget.backend;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    snap = be.snapshot();
    timer = Timer.periodic(widget.pollInterval, (_) => refresh());
  }

  @override
  void dispose() {
    timer?.cancel();
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  /// Leaving the app lets go of every pad and saves the project (the system may end the process in the background).
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.paused || state == AppLifecycleState.inactive) {
      be.releaseAll();
      if (state == AppLifecycleState.paused) be.saveProject();
    }
  }

  void refresh() {
    final s = be.snapshot();
    if (s.message != lastMessage) {
      lastMessage = s.message;
      // ignore: avoid_print
      if (s.message.isNotEmpty) print('DM message: ${s.message}');
    }
    if (mounted) setState(() => snap = s);
  }

  void act(void Function() f) {
    f();
    refresh();
  }

  void exportMix() {
    final path = '${widget.exportDir}/mix.wav';
    act(() => be.exportMix(path));
  }

  @override
  Widget build(BuildContext context) {
    final landscape = MediaQuery.orientationOf(context) == Orientation.landscape;
    final pads = PadGrid(backend: be, snap: snap, columns: landscape ? 4 : (snap.pads.length <= 8 ? 2 : 4));
    final strip = LoopStrip(snap: snap, onToggle: (p, s) => act(() => be.toggleStep(p, s)));
    final transport = TransportBar(
      snap: snap,
      onPlay: () => act(be.togglePlay),
      onStop: () => act(be.stop),
      onRec: () => act(be.toggleArm),
      onUndo: () => act(be.undoPass),
      onNudge: (d) => act(() => be.nudgeBpm(d)),
      onSetBpm: (t) {
        final ok = be.setBpmText(t);
        refresh();
        return ok;
      },
      onSave: () => act(be.saveProject),
      onExport: exportMix,
    );
    return Scaffold(
      body: SafeArea(
        child: Column(
          children: [
            transport,
            Expanded(
              child: landscape
                  ? Row(children: [
                      Expanded(flex: 5, child: pads),
                      Expanded(flex: 6, child: strip),
                    ])
                  : Column(children: [
                      Expanded(flex: 5, child: pads),
                      Expanded(flex: 3, child: strip),
                    ]),
            ),
            StatusLine(snap: snap),
          ],
        ),
      ),
    );
  }
}

class StatusLine extends StatelessWidget {
  const StatusLine({super.key, required this.snap});
  final Snapshot snap;

  @override
  Widget build(BuildContext context) {
    final text = snap.message.isEmpty ? snap.audio : '${snap.message}  ·  ${snap.audio}';
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 4),
      child: Text(text, key: const Key('status'), maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 12, color: Colors.white54)),
    );
  }
}

