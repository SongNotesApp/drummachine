import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:drummachine_app/app.dart';
import 'package:drummachine_app/backend.dart';

/// A backend that records calls and holds a snapshot, so the UI is tested without the engine.
class FakeBackend implements DrumBackend {
  final List<String> calls = [];
  int pads = 8;
  bool playing = false;
  double bpm = 100;
  String message = '';
  final Set<int> lit = {};
  final Set<int> steps = {};

  @override
  Snapshot snapshot() => Snapshot(
        bpm: bpm,
        playing: playing,
        armed: false,
        recording: false,
        playhead: playing ? 0.25 : -1,
        steps: 16,
        beats: 4,
        subdivision: 4,
        pads: [
          for (var i = 0; i < pads; i++) PadInfo(label: 'Pad ${i + 1}', lit: lit.contains(i), gate: i == 3, hasSound: true, follows: false),
        ],
        grid: [for (var p = 0; p < pads; p++) for (var s = 0; s < 16; s++) steps.contains(p * 16 + s)],
        passes: 0,
        stretching: 0,
        dirty: false,
        message: message,
        audio: 'fake audio',
        view: 'loop',
      );

  @override
  void padDown(int pad) {
    calls.add('down $pad');
    lit.add(pad);
  }

  @override
  void padUp(int pad) {
    calls.add('up $pad');
    lit.remove(pad);
  }

  @override
  void releaseAll() => calls.add('releaseAll');
  @override
  void togglePlay() {
    calls.add('play');
    playing = !playing;
  }

  @override
  void stop() => calls.add('stop');
  @override
  void toggleArm() => calls.add('arm');
  @override
  void undoPass() => calls.add('undo');
  @override
  void nudgeBpm(int by) {
    calls.add('nudge $by');
    bpm += by;
  }

  @override
  bool setBpmText(String text) {
    calls.add('bpm $text');
    final v = double.tryParse(text);
    if (v == null) return false;
    bpm = v.clamp(20, 400).toDouble();
    return true;
  }

  @override
  void toggleStep(int pad, int step) {
    calls.add('step $pad $step');
    steps.contains(pad * 16 + step) ? steps.remove(pad * 16 + step) : steps.add(pad * 16 + step);
  }

  @override
  void toggleGate(int pad) => calls.add('gate $pad');
  @override
  void toggleFollow(int pad) => calls.add('follow $pad');
  @override
  void saveProject() => calls.add('save');
  @override
  void exportMix(String path) => calls.add('export $path');
}

Future<FakeBackend> pump(WidgetTester tester, {Size size = const Size(400, 800)}) async {
  tester.view.physicalSize = size;
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.resetPhysicalSize);
  final be = FakeBackend();
  await tester.pumpWidget(DrumApp(backend: be, exportDir: '/files'));
  await tester.pump(const Duration(milliseconds: 50));
  return be;
}

void main() {
  for (final (name, size) in [('portrait', const Size(400, 800)), ('landscape', const Size(800, 400)), ('tablet', const Size(1000, 700))]) {
    testWidgets('$name: every pad is at least 72 dp on its short side and all eight are shown', (tester) async {
      await pump(tester, size: size);
      for (var i = 0; i < 8; i++) {
        final r = tester.getRect(find.byKey(Key('pad-$i')));
        expect(r.shortestSide, greaterThanOrEqualTo(72), reason: 'pad $i is $r at $name');
        expect(r.bottom, lessThanOrEqualTo(size.height));
      }
    });
  }

  testWidgets('pad 1 is the bottom left, like the keys on the desktop', (tester) async {
    await pump(tester);
    final p0 = tester.getCenter(find.byKey(const Key('pad-0')));
    final p1 = tester.getCenter(find.byKey(const Key('pad-1')));
    final p2 = tester.getCenter(find.byKey(const Key('pad-2')));
    expect(p1.dx, greaterThan(p0.dx), reason: 'pad 2 is to the right of pad 1');
    expect(p2.dy, lessThan(p0.dy), reason: 'pad 3 is a row above pad 1');
    expect(p0.dy, greaterThan(tester.getCenter(find.byKey(const Key('pad-6'))).dy));
  });

  testWidgets('three fingers send three presses and each lifts alone; a cancel releases like a lift', (tester) async {
    final be = await pump(tester);
    final a = await tester.startGesture(tester.getCenter(find.byKey(const Key('pad-0'))), pointer: 1);
    final b = await tester.startGesture(tester.getCenter(find.byKey(const Key('pad-1'))), pointer: 2);
    final c = await tester.startGesture(tester.getCenter(find.byKey(const Key('pad-2'))), pointer: 3);
    expect(be.calls.where((x) => x.startsWith('down')).toList(), ['down 0', 'down 1', 'down 2']);
    await b.up();
    expect(be.calls.last, 'up 1');
    await c.cancel();
    expect(be.calls.last, 'up 2');
    expect(be.calls.where((x) => x == 'up 0'), isEmpty, reason: 'the first finger is still down');
    await a.up();
    expect(be.calls.last, 'up 0');
  });

  testWidgets('sliding off a pad neither releases it early nor presses its neighbour', (tester) async {
    final be = await pump(tester);
    final g = await tester.startGesture(tester.getCenter(find.byKey(const Key('pad-0'))));
    await g.moveTo(tester.getCenter(find.byKey(const Key('pad-1'))));
    await tester.pump();
    expect(be.calls, ['down 0'], reason: 'no early release and no press on pad 2');
    await g.up();
    expect(be.calls, ['down 0', 'up 0']);
  });

  testWidgets('a lit pad is drawn from the snapshot', (tester) async {
    final be = await pump(tester);
    be.lit.add(4);
    await tester.pump(const Duration(milliseconds: 50));
    final box = tester.widget<Container>(find.descendant(of: find.byKey(const Key('pad-4')), matching: find.byType(Container)).first);
    expect((box.decoration as BoxDecoration).color, const Color(0xFFE6A23C));
  });

  testWidgets('a step cell toggles and shows its state', (tester) async {
    final be = await pump(tester);
    await tester.tap(find.byKey(const Key('step-2-5')));
    await tester.pump(const Duration(milliseconds: 50));
    expect(be.calls, contains('step 2 5'));
    expect(be.steps, {2 * 16 + 5});
  });

  testWidgets('the transport buttons send their commands and the tempo can be typed', (tester) async {
    final be = await pump(tester);
    await tester.tap(find.byKey(const Key('play')));
    await tester.tap(find.byKey(const Key('rec')));
    await tester.tap(find.byKey(const Key('undo')));
    await tester.tap(find.byKey(const Key('stop')));
    await tester.tap(find.byKey(const Key('bpm+')));
    await tester.tap(find.byKey(const Key('bpm-')));
    expect(be.calls, ['play', 'arm', 'undo', 'stop', 'nudge 1', 'nudge -1']);
    await tester.pump(const Duration(milliseconds: 50));
    expect(find.byKey(const Key('playhead')), findsOneWidget, reason: 'playing shows the playhead');
    await tester.tap(find.byKey(const Key('bpm')));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const Key('bpm-field')), '96.5');
    await tester.tap(find.byKey(const Key('bpm-apply')));
    await tester.pumpAndSettle();
    expect(be.calls.last, 'bpm 96.5');
    expect(find.text('96.5 BPM'), findsOneWidget);
  });

  testWidgets('a message from the engine is shown in the status line', (tester) async {
    final be = await pump(tester);
    be.message = 'Tempo limited to 400 BPM';
    await tester.pump(const Duration(milliseconds: 50));
    expect(tester.widget<Text>(find.byKey(const Key('status'))).data, contains('Tempo limited to 400 BPM'));
  });

  testWidgets('going to the background lets go of every pad and saves', (tester) async {
    final be = await pump(tester);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
    expect(be.calls, ['releaseAll', 'releaseAll', 'save']);
  });

  testWidgets('rotation keeps the lit pads and the running state', (tester) async {
    final be = await pump(tester);
    await tester.startGesture(tester.getCenter(find.byKey(const Key('pad-3'))));
    await tester.tap(find.byKey(const Key('play')));
    tester.view.physicalSize = const Size(800, 400);
    await tester.pump(const Duration(milliseconds: 100));
    expect(be.lit, {3});
    expect(be.playing, isTrue);
    expect(find.byKey(const Key('playhead')), findsOneWidget);
  });
}
