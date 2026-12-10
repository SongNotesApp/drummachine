import 'package:drummachine_app/theme/theme.dart';

import 'dart:typed_data';

import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:drummachine_app/app.dart';
import 'package:drummachine_app/backend.dart';
import 'package:drummachine_app/ui/lane_math.dart';
import 'package:drummachine_app/files.dart';

/// A backend that records calls and holds a snapshot, so the UI is tested without the engine.
class FakeBackend implements DrumBackend {
  final List<String> calls = [];
  final FakeFiles files = FakeFiles();
  int pads = 8;
  bool playing = false, armed = false;
  double bpm = 100, latency = 0;
  int bars = 1;
  String resolution = '1/16';
  String message = '';
  String undoLabel = 'the step change';
  final Set<int> lit = {};
  final Set<int> steps = {};
  final Set<int> gates = {3};
  final Set<int> auditioned = {};
  final Map<int, String> names = {};
  final List<PassBlock> passes = [];
  int stripPass = 0;
  int sectionStart = 0;
  int sectionBars = 0;
  int pickStart = 0;
  int pickCount = 0;

  /// A loop that is not whole bars (a short loop from the bank on the strip): its steps; null for whole bars.
  int? loopSteps;
  final List<PluginInfo> chain = [
    PluginInfo(
      id: 'weirdnet.gain',
      name: 'gain',
      bypass: false,
      params: [
        ParamInfo(
          name: 'gain',
          unit: 'dB',
          kind: 'float',
          min: -60,
          max: 12,
          number: 0,
          text: '0',
          on_: false,
          choice: '',
          choices: const [],
        ),
      ],
    ),
    PluginInfo(
      id: 'weirdnet.pitch',
      name: 'pitch',
      bypass: false,
      params: [
        ParamInfo(
          name: 'preserve',
          unit: '',
          kind: 'bool',
          min: 0,
          max: 1,
          number: 0,
          text: '',
          on_: true,
          choice: '',
          choices: const [],
        ),
        ParamInfo(
          name: 'quality',
          unit: '',
          kind: 'choice',
          min: 0,
          max: 0,
          number: 0,
          text: '',
          on_: false,
          choice: 'good',
          choices: const ['fast', 'good', 'best'],
        ),
      ],
    ),
  ];

  int get perBar => resolution == '1/8T' ? 12 : 16;
  int get stepCount => loopSteps ?? perBar * bars;

  @override
  Snapshot snapshot() => Snapshot(
    bpm: bpm,
    playing: playing,
    armed: armed,
    recording: false,
    playhead: playing ? 0.25 : -1,
    playheadBeats: playing ? 1 : -1,
    steps: stepCount,
    beats: 4 * bars,
    subdivision: perBar ~/ 4,
    pads: [
      for (var i = 0; i < pads; i++)
        PadInfo(
          label: names[i] ?? 'Pad ${i + 1}',
          lit: lit.contains(i),
          gate: gates.contains(i),
          hasSound: true,
          follows: false,
        ),
    ],
    grid: [
      for (var p = 0; p < pads; p++)
        for (var s = 0; s < stepCount; s++) steps.contains(p * stepCount + s),
    ],
    passes: passes.length,
    stretching: 0,
    dirty: false,
    message: message,
    audio: 'fake audio',
    view: 'loop',
    bars: bars,
    resolution: resolution,
    undoLabel: undoLabel,
    latencyMs: latency,
    readOnly: '',
    maxPads: 64,
    stripPass: stripPass,
    sectionStart: sectionStart,
    sectionBars: sectionBars,
    stepSectionStart: pickStart,
    stepSectionSteps: pickCount,
    stepSectionText: pickCount == 0 ? '' : 'Steps $pickStart+$pickCount',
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
  void toggleArm() {
    calls.add('arm');
    armed = !armed;
  }

  @override
  void undoPass() => calls.add('undoPass');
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
    final k = pad * stepCount + step;
    steps.contains(k) ? steps.remove(k) : steps.add(k);
  }

  @override
  void cloneBar(int bar) {
    calls.add('cloneBar $bar');
    if (bars < 16) bars++;
  }

  @override
  void pickBar(int bar, {bool extend = false}) {
    calls.add('pickBar $bar $extend');
    if (extend && sectionBars > 0) {
      final first = sectionStart;
      sectionStart = bar < first ? bar : first;
      sectionBars = (bar < first ? first - bar : bar - first) + 1;
    } else if (sectionBars == 1 && sectionStart == bar) {
      sectionBars = 0;
    } else {
      sectionStart = bar;
      sectionBars = 1;
    }
  }

  @override
  void moveBarSection(int by) {
    calls.add('moveBarSection $by');
    sectionStart = (sectionStart + by).clamp(0, bars - sectionBars);
  }

  @override
  void saveBarSection() => calls.add('saveBarSection');
  @override
  void deleteBarSection() {
    calls.add('deleteBarSection');
    bars -= sectionBars;
    sectionBars = 0;
  }

  @override
  void clearBarSection() {
    calls.add('clearBarSection');
    sectionBars = 0;
    pickCount = 0;
  }

  @override
  void pickSteps(int from, int to) {
    calls.add('pickSteps $from $to');
    sectionBars = 0;
    final start = from < to ? from : to;
    final count = (from - to).abs() + 1;
    if (count == 1 && pickCount == 1 && pickStart == start) {
      pickCount = 0;
    } else {
      pickStart = start;
      pickCount = count;
    }
  }

  @override
  void saveStepSection() => calls.add('saveStepSection');

  @override
  void toggleGate(int pad) {
    calls.add('gate $pad');
    gates.contains(pad) ? gates.remove(pad) : gates.add(pad);
  }

  @override
  void toggleFollow(int pad) => calls.add('follow $pad');
  @override
  void setAudition(int pad, bool on) {
    calls.add('audition $pad $on');
    on ? auditioned.add(pad) : auditioned.remove(pad);
  }

  @override
  void saveProject() => calls.add('save');
  @override
  String suggestedFileName(String kind, {int? pad}) => kind == 'wav'
      ? (pad == null ? 'Beat.wav' : 'pad-${pad + 1}.wav')
      : 'Beat.songnotes';
  @override
  Uint8List projectFile() {
    calls.add('projectFile');
    return Uint8List.fromList([1, 2, 3]);
  }

  @override
  bool openProjectFile(Uint8List bytes, String name) {
    calls.add('openProjectFile ${bytes.length} $name');
    return true;
  }

  @override
  Uint8List exportBytes({int? pad}) {
    calls.add('exportBytes $pad');
    return Uint8List.fromList([9, 9]);
  }

  @override
  void showMessage(String text) => calls.add('message $text');
  @override
  bool undo() {
    calls.add('undo');
    return true;
  }

  @override
  void nudgeBars(int by) {
    calls.add('bars $by');
    bars = (bars + by).clamp(1, 16);
  }

  @override
  List<String> resolutions() => const [
    '1/4',
    '1/8',
    '1/16',
    '1/32',
    '1/64',
    '1/8T',
    '1/16T',
  ];
  @override
  void setResolution(String name) {
    calls.add('resolution $name');
    resolution = name;
  }

  @override
  bool typeValue(
    String field,
    String text, {
    int pad = 0,
    int index = 0,
    String name = '',
  }) {
    calls.add(
      field == 'param'
          ? 'type param $pad $index $name $text'
          : (field == 'name' ? 'type name $pad $text' : 'type $field $text'),
    );
    final v = double.tryParse(text);
    switch (field) {
      case 'bars':
        if (v == null) return false;
        bars = v.toInt().clamp(1, 16);
      case 'pads':
        if (v == null) return false;
        pads = v.toInt().clamp(1, 64);
      case 'latency':
        if (v == null) return false;
        latency = v.clamp(0, 500).toDouble();
      case 'name':
        names[pad] = text;
      case 'saved':
        final i = saved.indexWhere((s) => s.id == pad);
        if (i < 0) return false;
        saved[i] = SavedInfo(
          id: pad,
          name: text,
          bars: saved[i].bars,
          length: saved[i].length,
        );
    }
    return true;
  }

  @override
  int? addPad() {
    calls.add('addPad');
    pads++;
    return pads - 1;
  }

  @override
  void removePad(int pad) {
    calls.add('removePad $pad');
    pads--;
  }

  @override
  PadDetail? padDetail(int pad) => pad >= pads
      ? null
      : PadDetail(
          label: names[pad] ?? 'Pad ${pad + 1}',
          gate: gates.contains(pad),
          follows: false,
          hasSound: true,
          auditioning: auditioned.contains(pad),
          peaks: Float32List.fromList([0.2, 0.9, 0.5, 0.1]),
          plugins: List.of(chain),
        );
  @override
  List<String> pluginIds() => const [
    'weirdnet.duration',
    'weirdnet.gain',
    'weirdnet.pitch',
  ];
  @override
  void addPlugin(int pad, String id) => calls.add('addPlugin $pad $id');
  @override
  void removePlugin(int pad, int index) =>
      calls.add('removePlugin $pad $index');
  @override
  void movePlugin(int pad, int from, int to) =>
      calls.add('movePlugin $pad $from $to');
  @override
  void toggleBypass(int pad, int index) => calls.add('bypass $pad $index');
  @override
  void setParamNumber(int pad, int index, String name, double value) =>
      calls.add('number $pad $index $name');
  @override
  void setParamOn(int pad, int index, String name, bool on) =>
      calls.add('on $pad $index $name $on');
  @override
  void setParamChoice(int pad, int index, String name, String choice) =>
      calls.add('choice $pad $index $name $choice');
  @override
  List<PassBlock> timeline() => List.of(passes);
  @override
  void togglePassMuted(int id) => calls.add('mute $id');
  @override
  void deletePass(int id) => calls.add('deletePass $id');
  @override
  void selectPass(int? id) {
    calls.add('select $id');
    stripPass = stripPass == 0 && id != null ? 1 : 0;
  }

  @override
  String collabStatus() => 'Not in a session (fake)';
  @override
  String versionLabel() => 'v9.9.9 · fake';
  @override
  String versionAbout() => '9.9.9 · build fake';
  final List<SavedInfo> saved = [];
  final List<ClipInfo> clips = [];
  @override
  List<SavedInfo> bank() => List.of(saved);
  @override
  void saveLoop(String name) {
    calls.add('saveLoop');
    saved.add(
      SavedInfo(
        id: saved.length + 1,
        name: 'Loop ${saved.length + 1}',
        bars: bars,
        length: '$bars bar${bars == 1 ? '' : 's'}',
      ),
    );
  }

  @override
  void renameSaved(int id, String name) => calls.add('rename $id $name');
  @override
  void deleteSaved(int id) {
    calls.add('deleteSaved $id');
    saved.removeWhere((s) => s.id == id);
  }

  @override
  void clickSaved(int id) => calls.add('clickSaved $id');
  @override
  void arrangeSaved(int id) {
    calls.add('arrange $id');
    final s = saved.firstWhere((s) => s.id == id);
    final end = clips.fold<int>(
      0,
      (m, c) => c.bar + c.bars > m ? c.bar + c.bars : m,
    );
    clips.add(
      ClipInfo(
        index: clips.length,
        saved: id,
        name: s.name,
        bar: end,
        bars: s.bars,
        at: end.toDouble(),
        len: s.bars.toDouble(),
        length: s.length,
      ),
    );
  }

  @override
  List<ClipInfo> arrangement() => List.of(clips);
  @override
  void nudgeClip(int index, int bars) => calls.add('nudge $index $bars');
  int division = 1;
  @override
  ArrangementInfo arrangementInfo() {
    final ticks = clips.fold<int>(
      0,
      (m, c) => ((c.at + c.len) * 3840).round() > m
          ? ((c.at + c.len) * 3840).round()
          : m,
    );
    final bars = ticks ~/ 3840;
    final rest = ticks % 3840;
    final length = ticks == 0
        ? 'empty'
        : rest == 0
        ? '$bars bar${bars == 1 ? '' : 's'}'
        : '${bars == 0 ? '' : '$bars bar${bars == 1 ? '' : 's'} + '}${rest ~/ 60} \u00d7 1/64';
    return ArrangementInfo(
      division: division,
      divisions: [
        for (final (n, l) in [
          (1, 'Bar'),
          (4, '1/4'),
          (12, '1/8T'),
          (24, '1/16T'),
          (64, '1/64'),
        ])
          DivisionInfo(steps: n, label: '$l \u00b7 $n'),
      ],
      length: length,
      ticks: ticks,
      loopRange: loopInfo(),
    );
  }

  // the arrangement's loop range, snapped and worded the way the Rust side does it
  int loopStart = 0, loopEnd = 0;
  bool loopOn = false;

  int get loopStep => division > 1 ? 3840 ~/ division : 960;

  static String barText(int t) {
    final bar = t ~/ 3840 + 1, rest = t % 3840;
    if (rest == 0) return 'bar $bar';
    if (rest % 960 == 0) return 'bar $bar.${rest ~/ 960 + 1}';
    var a = rest, b = 3840;
    while (b != 0) {
      (a, b) = (b, a % b);
    }
    return 'bar $bar + ${rest ~/ a}/${3840 ~/ a}';
  }

  LoopRangeInfo snappedLoop(int start, int end, bool on) {
    final step = loopStep;
    int snap(int t) => ((t + step ~/ 2) ~/ step) * step;
    final a = snap(start), b = snap(end);
    final lo = a < b ? a : b;
    final hi = (a > b ? a : b) < lo + step ? lo + step : (a > b ? a : b);
    return LoopRangeInfo(
      set_: true,
      on_: on,
      start: lo,
      end: hi,
      label: 'Loop ${barText(lo)} to ${barText(hi)}',
    );
  }

  LoopRangeInfo loopInfo() => loopEnd > loopStart
      ? snappedLoop(loopStart, loopEnd, loopOn)
      : LoopRangeInfo(set_: false, on_: loopOn, start: 0, end: 0, label: '');

  @override
  LoopRangeInfo arrangementLoopPreview(int start, int end) {
    calls.add('loopPreview $start $end');
    return snappedLoop(start, end, true);
  }

  @override
  void setArrangementLoop(int start, int end) {
    final r = snappedLoop(start, end, true);
    calls.add('setLoop ${r.start} ${r.end}');
    loopStart = r.start;
    loopEnd = r.end;
    loopOn = true;
  }

  @override
  void toggleArrangementLoop() {
    calls.add('toggleLoop');
    if (loopEnd <= loopStart) {
      loopStart = 0;
      loopEnd = 4 * 3840;
    }
    loopOn = !loopOn;
  }

  @override
  void clearArrangementLoop() {
    calls.add('clearLoop');
    loopStart = loopEnd = 0;
    loopOn = false;
  }

  @override
  void setArrangementDivision(int steps) {
    calls.add('division $steps');
    division = steps;
  }

  @override
  void moveClipTo(int index, int at) => calls.add('moveTo $index $at');
  @override
  void nudgeClipSteps(int index, int steps) =>
      calls.add('nudgeSteps $index $steps');
  @override
  void removeClip(int index) => calls.add('removeClip $index');
  @override
  void newProject() => calls.add('newProject');
  @override
  List<String> stockNames() => const ['Kick', 'Snare'];
  @override
  int? addStockPad(String name) {
    calls.add('stock $name');
    return 0;
  }

  @override
  int? addPadFromPath(String path) {
    calls.add('wav $path');
    return 0;
  }

  @override
  void clearArrangement() => calls.add('clearArrangement');
  @override
  void clearBank() {
    calls.add('clearBank');
    clips.clear();
    saved.clear();
  }

  @override
  void moveSaved(int id, int to) {
    calls.add('moveSaved $id $to');
    final i = saved.indexWhere((s) => s.id == id);
    if (i < 0) return;
    final item = saved.removeAt(i);
    saved.insert(to.clamp(0, saved.length), item);
  }

  @override
  void seekBeats(double beats, {bool toBar = false}) =>
      calls.add('seek $beats $toBar');
  @override
  void setView(String view) => calls.add('view $view');
}

/// The system file picker, faked: records what was saved and hands back [toOpen].
class FakeFiles implements FilePort {
  final List<String> saved = [];
  bool cancel = false;
  PickedFile? toOpen = (
    name: 'Other.songnotes',
    bytes: Uint8List.fromList([4, 5, 6, 7]),
  );

  @override
  Future<bool> save({
    required String name,
    required Uint8List bytes,
    required String mimeType,
  }) async {
    if (cancel) return false;
    saved.add('$name ${bytes.length} $mimeType');
    return true;
  }

  @override
  Future<PickedFile?> open() async => cancel ? null : toOpen;
}

Future<FakeBackend> pump(
  WidgetTester tester, {
  Size size = const Size(400, 800),
}) async {
  tester.view.physicalSize = size;
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.resetPhysicalSize);
  final be = FakeBackend();
  await tester.pumpWidget(DrumApp(backend: be, files: be.files));
  await tester.pump(const Duration(milliseconds: 50));
  return be;
}

void main() {
  for (final (name, size) in [
    ('portrait', const Size(400, 800)),
    ('landscape', const Size(800, 400)),
    ('tablet', const Size(1000, 700)),
  ]) {
    testWidgets(
      '$name: every pad is at least 72 dp on its short side and all eight are shown',
      (tester) async {
        await pump(tester, size: size);
        for (var i = 0; i < 8; i++) {
          final r = tester.getRect(find.byKey(Key('pad-$i')));
          expect(
            r.shortestSide,
            greaterThanOrEqualTo(72),
            reason: 'pad $i is $r at $name',
          );
          expect(r.bottom, lessThanOrEqualTo(size.height));
        }
      },
    );
  }

  testWidgets('pad 1 is the bottom left, like the keys on the desktop', (
    tester,
  ) async {
    await pump(tester);
    final p0 = tester.getCenter(find.byKey(const Key('pad-0')));
    final p1 = tester.getCenter(find.byKey(const Key('pad-1')));
    final p2 = tester.getCenter(find.byKey(const Key('pad-2')));
    expect(p1.dx, greaterThan(p0.dx), reason: 'pad 2 is to the right of pad 1');
    expect(p2.dy, lessThan(p0.dy), reason: 'pad 3 is a row above pad 1');
    expect(
      p0.dy,
      greaterThan(tester.getCenter(find.byKey(const Key('pad-6'))).dy),
    );
  });

  testWidgets(
    'three fingers send three presses and each lifts alone; a cancel releases like a lift',
    (tester) async {
      final be = await pump(tester);
      final a = await tester.startGesture(
        tester.getCenter(find.byKey(const Key('pad-0'))),
        pointer: 1,
      );
      final b = await tester.startGesture(
        tester.getCenter(find.byKey(const Key('pad-1'))),
        pointer: 2,
      );
      final c = await tester.startGesture(
        tester.getCenter(find.byKey(const Key('pad-2'))),
        pointer: 3,
      );
      expect(be.calls.where((x) => x.startsWith('down')).toList(), [
        'down 0',
        'down 1',
        'down 2',
      ]);
      await b.up();
      expect(be.calls.last, 'up 1');
      await c.cancel();
      expect(be.calls.last, 'up 2');
      expect(
        be.calls.where((x) => x == 'up 0'),
        isEmpty,
        reason: 'the first finger is still down',
      );
      await a.up();
      expect(be.calls.last, 'up 0');
    },
  );

  testWidgets(
    'sliding off a pad neither releases it early nor presses its neighbour',
    (tester) async {
      final be = await pump(tester);
      final g = await tester.startGesture(
        tester.getCenter(find.byKey(const Key('pad-0'))),
      );
      await g.moveTo(tester.getCenter(find.byKey(const Key('pad-1'))));
      await tester.pump();
      expect(be.calls, [
        'down 0',
      ], reason: 'no early release and no press on pad 2');
      await g.up();
      expect(be.calls, ['down 0', 'up 0']);
    },
  );

  testWidgets('a lit pad is drawn from the snapshot', (tester) async {
    final be = await pump(tester);
    be.lit.add(4);
    await tester.pump(const Duration(milliseconds: 50));
    final box = tester.widget<Container>(
      find
          .descendant(
            of: find.byKey(const Key('pad-4')),
            matching: find.byType(Container),
          )
          .first,
    );
    expect((box.decoration as BoxDecoration).color, kLit);
  });

  testWidgets('a step cell toggles and shows its state', (tester) async {
    final be = await pump(tester);
    await tester.tap(find.byKey(const Key('step-2-5')));
    await tester.pump(const Duration(milliseconds: 50));
    expect(be.calls, contains('step 2 5'));
    expect(be.steps, {2 * 16 + 5});
  });

  testWidgets(
    'the transport buttons send their commands and the tempo can be typed',
    (tester) async {
      final be = await pump(tester);
      await tester.tap(find.byKey(const Key('play')));
      await tester.tap(find.byKey(const Key('rec')));
      await tester.tap(find.byKey(const Key('undo')));
      await tester.tap(find.byKey(const Key('stop')));
      await tester.tap(find.byKey(const Key('bpm+')));
      await tester.tap(find.byKey(const Key('bpm-')));
      expect(be.calls, ['play', 'arm', 'undo', 'stop', 'nudge 1', 'nudge -1']);
      await tester.pump(const Duration(milliseconds: 50));
      expect(
        find.byKey(const Key('playhead')),
        findsOneWidget,
        reason: 'playing shows the playhead',
      );
      await tester.tap(find.byKey(const Key('bpm')));
      await tester.pumpAndSettle();
      await tester.enterText(find.byKey(const Key('bpm-field')), '96.5');
      await tester.tap(find.byKey(const Key('bpm-apply')));
      await tester.pumpAndSettle();
      expect(be.calls.last, 'bpm 96.5');
      expect(find.text('96.5 BPM'), findsOneWidget);
    },
  );

  testWidgets('a message from the engine is shown in the status line', (
    tester,
  ) async {
    final be = await pump(tester);
    be.message = 'Tempo limited to 400 BPM';
    await tester.pump(const Duration(milliseconds: 50));
    expect(
      tester.widget<Text>(find.byKey(const Key('status'))).data,
      contains('Tempo limited to 400 BPM'),
    );
  });

  testWidgets('the build\'s version shows small, with About on a long press', (
    tester,
  ) async {
    await pump(tester);
    expect(find.text('v9.9.9 · fake'), findsOneWidget);
    final tip = tester.widget<Tooltip>(
      find.ancestor(
        of: find.byKey(const Key('version')),
        matching: find.byType(Tooltip),
      ),
    );
    expect(tip.message, 'About: SongNotes drum machine 9.9.9 · build fake');
  });

  testWidgets('going to the background lets go of every pad and saves', (
    tester,
  ) async {
    final be = await pump(tester);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
    expect(be.calls, ['releaseAll', 'releaseAll', 'save']);
  });

  testWidgets('rotation keeps the lit pads and the running state', (
    tester,
  ) async {
    final be = await pump(tester);
    await tester.startGesture(tester.getCenter(find.byKey(const Key('pad-3'))));
    await tester.tap(find.byKey(const Key('play')));
    tester.view.physicalSize = const Size(800, 400);
    await tester.pump(const Duration(milliseconds: 100));
    expect(be.lit, {3});
    expect(be.playing, isTrue);
    expect(find.byKey(const Key('playhead')), findsOneWidget);
  });

  // ---- P7: the phone panels --------------------------------------------------------------------------------------------------

  Future<void> typeInto(WidgetTester tester, String key, String text) async {
    await tester.tap(find.byKey(Key(key)));
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(Key('$key-field')), text);
    await tester.tap(find.byKey(Key('$key-apply')));
    await tester.pumpAndSettle();
  }

  Future<void> menu(WidgetTester tester, String item) async {
    await tester.tap(find.byKey(const Key('menu')));
    await tester.pumpAndSettle();
    final found = find.byKey(Key(item));
    await tester.ensureVisible(found);
    await tester.pumpAndSettle();
    await tester.tap(found);
    await tester.pumpAndSettle();
  }

  testWidgets(
    'bars: minus, plus and a typed value; a longer loop scrolls sideways in the strip',
    (tester) async {
      final be = await pump(tester);
      await tester.tap(find.byKey(const Key('bars+')));
      await tester.tap(find.byKey(const Key('bars-')));
      expect(be.calls, ['bars 1', 'bars -1']);
      expect(
        find.byKey(const Key('strip-scroll')),
        findsNothing,
        reason: 'one bar fits',
      );
      await typeInto(tester, 'bars', '4');
      expect(be.calls.last, 'type bars 4');
      await tester.pump(const Duration(milliseconds: 50));
      expect(find.text('4 bars'), findsOneWidget);
      expect(
        find.byKey(const Key('strip-scroll')),
        findsOneWidget,
        reason: '64 steps do not fit 400 dp at 14 dp a step',
      );
    },
  );

  testWidgets(
    'a clone button over each bar clones it; none while a pass is selected',
    (tester) async {
      final be = await pump(tester);
      expect(find.byKey(const Key('clone-bar-0')), findsOneWidget);
      expect(find.byKey(const Key('clone-bar-1')), findsNothing);
      await tester.tap(find.byKey(const Key('clone-bar-0')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'cloneBar 0');
      expect(
        find.byKey(const Key('clone-bar-1')),
        findsOneWidget,
        reason: 'two bars now',
      );
      be.stripPass = 1;
      await tester.pump(const Duration(milliseconds: 50));
      expect(find.byKey(const Key('clone-bar-0')), findsNothing);
    },
  );

  testWidgets(
    'bar numbers pick a section that moves, saves to the bank and deletes',
    (tester) async {
      final be = await pump(tester);
      be.bars = 3;
      await tester.pump(const Duration(milliseconds: 50));
      expect(find.byKey(const Key('section-label')), findsNothing);
      await tester.tap(find.byKey(const Key('pick-bar-0')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'pickBar 0 false');
      expect(find.text('Bar 1 picked'), findsOneWidget);
      await tester.longPress(find.byKey(const Key('pick-bar-1')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'pickBar 1 true');
      expect(find.text('Bars 1\u20132 picked'), findsOneWidget);
      await tester.tap(find.byKey(const Key('section-earlier')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(
        be.calls.last,
        'pickBar 1 true',
        reason: 'the section is at the start: Earlier is off',
      );
      await tester.tap(find.byKey(const Key('section-later')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'moveBarSection 1');
      expect(find.text('Bars 2\u20133 picked'), findsOneWidget);
      await tester.tap(find.byKey(const Key('section-save')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'saveBarSection');
      await tester.tap(find.byKey(const Key('section-delete')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'deleteBarSection');
      expect(be.bars, 1);
      expect(find.byKey(const Key('section-label')), findsNothing);
      await tester.tap(find.byKey(const Key('pick-bar-0')));
      await tester.pump(const Duration(milliseconds: 50));
      await tester.tap(find.byKey(const Key('section-clear')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'clearBarSection');
      expect(find.byKey(const Key('section-label')), findsNothing);
      be.stripPass = 1;
      await tester.pump(const Duration(milliseconds: 50));
      expect(find.byKey(const Key('pick-bar-0')), findsNothing);
    },
  );

  testWidgets(
    'a tap or a long-press drag over the bar header picks steps on the grid that save as a shorter loop',
    (tester) async {
      final be = await pump(tester);
      be.bars = 2;
      await tester.pump(const Duration(milliseconds: 50));
      final header = find.byKey(const Key('step-header'));
      expect(header, findsOneWidget);
      final box = tester.getRect(header);
      final stepW = box.width / 32;
      // a tap on step 6 (bar 1, beat 2, its second 1/16)
      await tester.tapAt(Offset(box.left + stepW * 5.5, box.center.dy));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'pickSteps 5 5');
      expect(find.text('Steps 5+1 picked'), findsOneWidget);
      // a long press on step 7 dragged to step 10 (the header moved down under the pick row)
      final box2 = tester.getRect(header);
      expect(box2.width, box.width);
      final g = await tester.startGesture(
        Offset(box2.left + stepW * 6.5, box2.center.dy),
      );
      await tester.pump(const Duration(milliseconds: 600));
      await g.moveTo(Offset(box2.left + stepW * 9.5, box2.center.dy));
      await tester.pump(const Duration(milliseconds: 50));
      await g.up();
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'pickSteps 6 9');
      expect(find.text('Steps 6+4 picked'), findsOneWidget);
      await tester.tap(find.byKey(const Key('steps-save')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'saveStepSection');
      await tester.tap(find.byKey(const Key('steps-clear')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'clearBarSection');
      expect(find.byKey(const Key('steps-label')), findsNothing);
      // a loop that is not whole bars (three steps loaded from the bank): no bar numbers, but its steps still pick
      be.loopSteps = 3;
      await tester.pump(const Duration(milliseconds: 50));
      expect(find.byKey(const Key('pick-bar-0')), findsNothing);
      final short = tester.getRect(header);
      await tester.tapAt(
        Offset(short.left + short.width / 3 * 1.5, short.center.dy),
      );
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'pickSteps 1 1');
      // with a pass selected the strip shows the pass: no header
      be.stripPass = 1;
      await tester.pump(const Duration(milliseconds: 50));
      expect(header, findsNothing);
    },
  );

  testWidgets(
    'the bank page saves loops, taps them, lines them up on the arrangement and moves a clip',
    (tester) async {
      final be = await pump(tester);
      await tester.tap(find.byKey(const Key('page-1')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('bank-save')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'saveLoop');
      expect(find.text('Loop 1 · 1 bar'), findsOneWidget);
      await tester.tap(find.byKey(const Key('saved-1')));
      expect(be.calls.last, 'clickSaved 1');
      await tester.tap(find.byKey(const Key('saved-rename-1')));
      await tester.pumpAndSettle();
      expect(
        find.text('Loop 1'),
        findsWidgets,
        reason: 'the dialog starts with the current name',
      );
      await tester.enterText(
        find.byKey(const Key('saved-name-field')),
        'Groove',
      );
      await tester.tap(find.byKey(const Key('saved-name-apply')));
      await tester.pumpAndSettle();
      expect(be.calls.last, 'type saved Groove');
      expect(find.text('Groove · 1 bar'), findsOneWidget);
      expect(find.byKey(const Key('play-arrangement')), findsOneWidget);
      await tester.tap(find.byKey(const Key('saved-arrange-1')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'arrange 1');
      expect(find.byKey(const Key('clip-0')), findsOneWidget);
      await tester.tap(find.byKey(const Key('clip-0')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('clip-right')));
      await tester.pumpAndSettle();
      expect(be.calls.last, 'nudgeSteps 0 1');
      // a sideways drag moves the clip: it shows the bar it lands on, and moves once on release
      final drag = await tester.startGesture(
        tester.getCenter(find.byKey(const Key('clip-0'))),
      );
      await tester.pump();
      await drag.moveBy(const Offset(20, 0));
      await tester.pump();
      await drag.moveBy(const Offset(90, 0));
      await tester.pump();
      expect(
        find.text('bar 3'),
        findsOneWidget,
        reason: 'two bars of 44 px later',
      );
      expect(
        be.calls.last,
        'nudgeSteps 0 1',
        reason: 'nothing moves until the finger lifts',
      );
      await drag.up();
      await tester.pump();
      expect(be.calls.last, 'moveTo 0 7680');
      final back = await tester.startGesture(
        tester.getCenter(find.byKey(const Key('clip-0'))),
      );
      await back.moveBy(const Offset(-60, 0));
      await back.moveBy(const Offset(-200, 0));
      await back.up();
      await tester.pump();
      expect(
        be.calls.last,
        'moveTo 0 7680',
        reason: 'a drag left of bar 1 stays at bar 1: no move',
      );
      if (find.byKey(const Key('clip-done')).evaluate().isNotEmpty) {
        await tester.tap(find.byKey(const Key('clip-done')));
        await tester.pumpAndSettle();
      }
      await tester.tap(find.byKey(const Key('play-arrangement')));
      expect(be.calls.last, 'view arrangement');
      await tester.tap(find.byKey(const Key('saved-delete-1')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'deleteSaved 1');
      expect(find.text('Groove · 1 bar'), findsNothing);
    },
  );

  testWidgets('a long arrangement scrolls past five hundred bars', (
    tester,
  ) async {
    final be = await pump(tester);
    be.clips.add(
      const ClipInfo(
        index: 0,
        saved: 1,
        name: 'Verse',
        bar: 500,
        bars: 1,
        at: 500,
        len: 1,
        length: '1 bar',
      ),
    );
    await tester.pump(const Duration(milliseconds: 50));
    final scrollable = find.descendant(
      of: find.byKey(const Key('arrangement-scroll')),
      matching: find.byType(Scrollable),
    );
    expect(scrollable, findsOneWidget);
    final pos = tester.state<ScrollableState>(scrollable);
    expect(
      pos.position.maxScrollExtent,
      greaterThan(500 * 44 - 400),
      reason: 'the lane is wide enough to scroll to bar 500',
    );
  });

  group(
    'the arrangement lane zooms with two fingers and moves clips by steps',
    () {
      Future<FakeBackend> laneWith(
        WidgetTester tester,
        List<ClipInfo> clips,
      ) async {
        final be = await pump(tester);
        be.clips.addAll(clips);
        await tester.pump(const Duration(milliseconds: 50));
        return be;
      }

      const bar = ClipInfo(
        index: 0,
        saved: 1,
        name: 'Bar',
        bar: 0,
        bars: 1,
        at: 0,
        len: 1,
        length: '1 bar',
      );

      double clipWidth(WidgetTester tester, int i) =>
          tester.getSize(find.byKey(Key('clip-$i'))).width;

      Future<void> twoFingers(
        WidgetTester tester,
        Offset center,
        double from,
        double to,
      ) async {
        final a = await tester.startGesture(
          center - Offset(from / 2, 0),
          pointer: 21,
        );
        final b = await tester.startGesture(
          center + Offset(from / 2, 0),
          pointer: 22,
        );
        await tester.pump();
        for (var i = 1; i <= 5; i++) {
          final d = from + (to - from) * i / 5;
          await a.moveTo(center - Offset(d / 2, 0));
          await b.moveTo(center + Offset(d / 2, 0));
          await tester.pump();
        }
        await a.up();
        await b.up();
        await tester.pump();
        await tester.pump();
      }

      test(
        'the two-finger zoom factor follows the flag and stays in range',
        () {
          // fingers moving together (scale below 1) zoom in only when the flag says so; as shipped a spread (scale above 1) zooms in
          expect(laneZoomFactor(0.5, pinchZoomsIn: true), 2);
          expect(laneZoomFactor(2, pinchZoomsIn: true), 0.5);
          expect(laneZoomFactor(0.5, pinchZoomsIn: false), 0.5);
          expect(laneZoomFactor(2, pinchZoomsIn: false), 2);
          expect(laneZoomFactor(0), 1);
          expect(laneZoomFactor(double.nan), 1);
          expect(clampLaneZoom(1000), kLaneZoomMax);
          expect(clampLaneZoom(0.001), kLaneZoomMin);
          expect(kLaneZoomMax, greaterThanOrEqualTo(64));
          expect(laneZoomFactor(2), 2, reason: 'as shipped a spread zooms in');
          expect(laneZoomFactor(0.5), 0.5, reason: 'and a pinch zooms out');
          expect(
            kPinchZoomsIn,
            isFalse,
            reason: 'Michael corrected it: spread zooms in, pinch zooms out',
          );
        },
      );

      test('clip drops snap to the division, down to 1/64 and triplets', () {
        expect(snapClipTicks(1000, 1), 0);
        expect(snapClipTicks(2000, 1), 3840);
        expect(snapClipTicks(1000, 4), 960);
        expect(snapClipTicks(1000, 64), 1020);
        expect(snapClipTicks(1000, 12), 960);
        expect(snapClipTicks(1200, 12), 1280);
        expect(snapClipTicks(100, 24), 160);
        expect(snapClipTicks(-500, 64), 0);
        expect(positionText(0), 'bar 1');
        expect(positionText(3840 + 960), 'bar 2, beat 2');
        expect(positionText(3840 + 180), 'bar 2 + 3/64 of a bar');
        expect(positionText(2 * 3840 + 320), 'bar 3 + 1/12 of a bar');
      });

      testWidgets('a spread zooms the lane in and a pinch zooms it out', (
        tester,
      ) async {
        await laneWith(tester, [bar]);
        final centre = tester.getCenter(
          find.byKey(const Key('arrangement-scroll')),
        );
        final w0 = clipWidth(tester, 0);
        await twoFingers(tester, centre, 100, 200); // apart: a spread
        final w1 = clipWidth(tester, 0);
        expect(
          w1,
          greaterThan(w0),
          reason: 'a spread zooms in (the clip grows)',
        );
        expect(
          (w1 + 3) / (w0 + 3),
          closeTo(2, 0.05),
          reason: 'doubling the distance doubles the zoom',
        );
        await twoFingers(tester, centre, 160, 40); // together: a pinch
        final w2 = clipWidth(tester, 0);
        expect(w2, lessThan(w1), reason: 'a pinch zooms out, the other way');
        expect(w2, lessThan(w0), reason: 'a quarter of the distance, a quarter');
      });

      testWidgets('the zoom is kept within its range', (tester) async {
        await laneWith(tester, [bar]);
        final centre = tester.getCenter(
          find.byKey(const Key('arrangement-scroll')),
        );
        await twoFingers(tester, centre, 8, 160); // spread: 20 times in
        await twoFingers(tester, centre, 8, 160); // and again: past 64 times
        expect(
          (clipWidth(tester, 0) + 3) / 44,
          closeTo(kLaneZoomMax, 0.5),
          reason: 'at the most, 64 times',
        );
        await twoFingers(tester, centre, 160, 8); // pinches zoom out
        await twoFingers(tester, centre, 160, 8);
        await twoFingers(tester, centre, 160, 8);
        expect(
          (clipWidth(tester, 0) + 3) / 44,
          closeTo(kLaneZoomMin, 0.01),
          reason: 'at the least, half',
        );
      });

      testWidgets('the zoom keeps the place between the fingers where it is', (
        tester,
      ) async {
        await laneWith(tester, [
          bar,
          const ClipInfo(
            index: 1,
            saved: 1,
            name: 'Far',
            bar: 6,
            bars: 1,
            at: 6,
            len: 1,
            length: '1 bar',
          ),
        ]);
        final view = tester.getRect(
          find.byKey(const Key('arrangement-scroll')),
        );
        final focal = Offset(view.left + 150, view.center.dy);
        final before = tester.getTopLeft(find.byKey(const Key('clip-1'))).dx;
        final w0 = clipWidth(tester, 1);
        await twoFingers(tester, focal, 60, 120); // a spread
        final after = tester.getTopLeft(find.byKey(const Key('clip-1'))).dx;
        final z = (clipWidth(tester, 1) + 3) / (w0 + 3);
        expect(z, closeTo(2, 0.1));
        expect(
          after,
          closeTo(focal.dx + (before - focal.dx) * z, 1.5),
          reason: 'the content under the fingers stayed under them',
        );
      });

      testWidgets('one finger still scrolls the lane', (tester) async {
        await laneWith(tester, [
          const ClipInfo(
            index: 0,
            saved: 1,
            name: 'Far',
            bar: 30,
            bars: 1,
            at: 30,
            len: 1,
            length: '1 bar',
          ),
        ]);
        final scroll = find.byKey(const Key('arrangement-scroll'));
        final pos = tester.state<ScrollableState>(
          find.descendant(of: scroll, matching: find.byType(Scrollable)),
        );
        final view = tester.getRect(scroll);
        // a finger on empty lane
        await tester.dragFrom(view.center, const Offset(-200, 0));
        await tester.pump();
        expect(pos.position.pixels, greaterThan(100));
      });

      testWidgets(
        'a dragged clip lands on the division: 1/64, a triplet, or the bar',
        (tester) async {
          final be = await laneWith(tester, [bar]);
          Future<void> dragBy(double dx) async {
            final g = await tester.startGesture(
              tester.getCenter(find.byKey(const Key('clip-0'))),
            );
            await g.moveBy(const Offset(25, 0));
            await tester.pump();
            await g.moveBy(Offset(dx, 0));
            await tester.pump();
            await g.up();
            await tester.pump();
          }

          // at 1/64 a step is 60 ticks: any drop is a multiple of 60, and not a bar
          be.division = 64;
          await tester.pump(const Duration(milliseconds: 50));
          await dragBy(47);
          var to = int.parse(be.calls.last.split(' ').last);
          expect(be.calls.last, startsWith('moveTo 0 '));
          expect(to % 60, 0);
          expect(to % 3840, isNot(0));
          expect(to, closeTo(47 / 44 * 3840, 90));
          // at 1/8T a step is 320 ticks
          be.division = 12;
          await tester.pump(const Duration(milliseconds: 50));
          await dragBy(60);
          to = int.parse(be.calls.last.split(' ').last);
          expect(to % 320, 0);
          expect(to % 960, isNot(0), reason: 'a triplet step is off the beat');
          // whole bars as before
          be.division = 1;
          await tester.pump(const Duration(milliseconds: 50));
          await dragBy(100);
          expect(be.calls.last, 'moveTo 0 7680');
        },
      );

      testWidgets(
        'the drag shows where the clip lands, and the header reads the exact length',
        (tester) async {
          final be = await laneWith(tester, [
            bar,
            const ClipInfo(
              index: 1,
              saved: 2,
              name: 'Short',
              bar: 1,
              bars: 1,
              at: 1,
              len: 3 / 64,
              length: '3 \u00d7 1/64',
            ),
          ]);
          expect(
            find.text('Arrangement · 1 bar + 3 \u00d7 1/64'),
            findsOneWidget,
          );
          be.division = 64;
          await tester.pump(const Duration(milliseconds: 50));
          final g = await tester.startGesture(
            tester.getCenter(find.byKey(const Key('clip-0'))),
          );
          await g.moveBy(const Offset(25, 0));
          await tester.pump();
          await g.moveBy(const Offset(15, 0));
          await tester.pump();
          final label = tester.widget<Text>(
            find.byKey(const Key('clip-drag-target')),
          );
          expect(label.data, startsWith('bar 1 + '));
          expect(label.data, endsWith('of a bar'));
          await g.up();
          await tester.pump();
        },
      );

      testWidgets('the grid menu sets the division and the nudges are steps', (
        tester,
      ) async {
        final be = await laneWith(tester, [bar]);
        expect(find.text('Grid Bar \u25be'), findsOneWidget);
        await tester.tap(find.byKey(const Key('arrangement-division')));
        await tester.pumpAndSettle();
        await tester.tap(find.byKey(const Key('arrangement-division-64')));
        await tester.pumpAndSettle();
        expect(be.calls.last, 'division 64');
        await tester.pump(const Duration(milliseconds: 50));
        expect(find.text('Grid 1/64 \u25be'), findsOneWidget);
        await tester.tap(find.byKey(const Key('clip-0')));
        await tester.pumpAndSettle();
        await tester.tap(find.byKey(const Key('clip-right')));
        await tester.pumpAndSettle();
        expect(be.calls.last, 'nudgeSteps 0 1');
        expect(
          tester
              .widget<TextButton>(find.byKey(const Key('clip-left')))
              .onPressed,
          isNull,
          reason: 'a clip at the start has nothing to the left',
        );
      });
    },
  );

  testWidgets(
    'a short clip off the bar line is drawn at its exact place and width and named by its exact length',
    (tester) async {
      final be = await pump(tester);
      // a bar, then a three-step 1/64 clip right after it: 3/64 of a bar long, starting at bar 2
      be.clips.addAll(const [
        ClipInfo(
          index: 0,
          saved: 1,
          name: 'Bar',
          bar: 0,
          bars: 1,
          at: 0,
          len: 1,
          length: '1 bar',
        ),
        ClipInfo(
          index: 1,
          saved: 2,
          name: 'Short',
          bar: 1,
          bars: 1,
          at: 1,
          len: 3 / 64,
          length: '3 \u00d7 1/64',
        ),
      ]);
      await tester.pump(const Duration(milliseconds: 50));
      final bar = tester.getRect(find.byKey(const Key('clip-0')));
      final short = tester.getRect(find.byKey(const Key('clip-1')));
      expect(
        short.left,
        closeTo(bar.left + 44, 0.5),
        reason: 'right after bar 1',
      );
      expect(short.width, lessThan(8), reason: 'not a whole bar wide');
      await tester.longPress(find.byKey(const Key('clip-1')));
      await tester.pumpAndSettle();
      expect(
        find.text('Short, 3 \u00d7 1/64, starts at bar 2'),
        findsOneWidget,
      );
    },
  );

  testWidgets(
    'a long press on an arrangement clip shows its name, length and start bar',
    (tester) async {
      final be = await pump(tester);
      be.clips.add(
        const ClipInfo(
          index: 0,
          saved: 1,
          name: 'Verse Groove',
          bar: 2,
          bars: 4,
          at: 2,
          len: 4,
          length: '4 bars',
        ),
      );
      await tester.pump(const Duration(milliseconds: 50));
      await tester.longPress(find.byKey(const Key('clip-0')));
      await tester.pumpAndSettle();
      expect(
        find.text('Verse Groove, 4 bars, starts at bar 3'),
        findsOneWidget,
      );
    },
  );

  group('the arrangement loop range', () {
    const bar = ClipInfo(
      index: 0,
      saved: 1,
      name: 'Bar',
      bar: 0,
      bars: 1,
      at: 0,
      len: 1,
      length: '1 bar',
    );

    Future<FakeBackend> lane(
      WidgetTester tester, {
      int division = 1,
      (int, int)? range,
      bool on = true,
    }) async {
      final be = await pump(tester);
      be.clips.add(bar);
      be.division = division;
      if (range != null) {
        be.loopStart = range.$1;
        be.loopEnd = range.$2;
        be.loopOn = on;
      }
      await tester.pump(const Duration(milliseconds: 50));
      return be;
    }

    Finder label() => find.byKey(const Key('arrangement-loop-label'));
    String labelText(WidgetTester tester) => tester.widget<Text>(label()).data!;
    List<String> sets(FakeBackend be) =>
        be.calls.where((c) => c.startsWith('setLoop')).toList();

    // where a tick is on screen now, from the first clip (it starts at tick 0) and its width (one bar, 3 dp short)
    double perBar(WidgetTester tester) =>
        tester.getSize(find.byKey(const Key('clip-0'))).width + 3;
    double xOf(WidgetTester tester, num tick) =>
        tester.getTopLeft(find.byKey(const Key('clip-0'))).dx +
        tick / 3840 * perBar(tester);
    double barY(WidgetTester tester) =>
        tester.getCenter(find.byKey(const Key('loop-bar'))).dy;
    double scrolled(WidgetTester tester) => tester
        .state<ScrollableState>(
          find.descendant(
            of: find.byKey(const Key('arrangement-scroll')),
            matching: find.byType(Scrollable),
          ),
        )
        .position
        .pixels;

    Future<void> drag(
      WidgetTester tester,
      Offset from,
      double dx, {
      int pointer = 31,
    }) async {
      final g = await tester.startGesture(from, pointer: pointer);
      for (var i = 1; i <= 6; i++) {
        await g.moveTo(from + Offset(dx * i / 6, 0));
        await tester.pump();
      }
      await g.up();
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 50));
    }

    Future<void> twoFingers(
      WidgetTester tester,
      Offset center,
      double from,
      double to,
    ) async {
      final a = await tester.startGesture(
        center - Offset(from / 2, 0),
        pointer: 41,
      );
      final b = await tester.startGesture(
        center + Offset(from / 2, 0),
        pointer: 42,
      );
      await tester.pump();
      for (var i = 1; i <= 5; i++) {
        final d = from + (to - from) * i / 5;
        await a.moveTo(center - Offset(d / 2, 0));
        await b.moveTo(center + Offset(d / 2, 0));
        await tester.pump();
      }
      await a.up();
      await b.up();
      await tester.pump();
      await tester.pump();
    }

    Future<void> zoomIn(WidgetTester tester) async {
      final c = tester.getCenter(find.byKey(const Key('arrangement-scroll')));
      await twoFingers(tester, c, 8, 160);
      await twoFingers(tester, c, 8, 160);
    }

    Future<void> division(WidgetTester tester, int steps) async {
      await tester.tap(find.byKey(const Key('arrangement-division')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(Key('arrangement-division-$steps')));
      await tester.pumpAndSettle();
      await tester.pump(const Duration(milliseconds: 50));
    }

    testWidgets('a short screen opens the lanes on the arrangement; a tall one shows both', (
      tester,
    ) async {
      await lane(tester);
      final window = tester.getRect(find.byKey(const Key('lanes-scroll')));
      for (final k in ['arrangement-division', 'loop-bar', 'clip-0']) {
        final r = tester.getRect(find.byKey(Key(k)));
        expect(r.top, greaterThanOrEqualTo(window.top - 0.1), reason: k);
        expect(r.top, lessThan(window.bottom), reason: '$k is in view');
      }
      expect(
        tester.getRect(find.byKey(const Key('timeline'))).bottom,
        lessThanOrEqualTo(window.top + 0.1),
        reason: 'the timeline is one swipe up',
      );
      await tester.drag(find.byKey(const Key('lanes-scroll')), const Offset(0, 80));
      await tester.pumpAndSettle();
      expect(tester.getRect(find.byKey(const Key('timeline'))).top, greaterThanOrEqualTo(window.top - 0.1));
    });

    testWidgets('a tall screen has room for both lanes without scrolling', (
      tester,
    ) async {
      final be = await pump(tester, size: const Size(400, 1400));
      be.clips.add(bar);
      await tester.pump(const Duration(milliseconds: 50));
      final window = tester.getRect(find.byKey(const Key('lanes-scroll')));
      for (final k in ['timeline', 'arrangement-division', 'loop-bar', 'clip-0']) {
        final r = tester.getRect(find.byKey(Key(k)));
        expect(r.top, greaterThanOrEqualTo(window.top - 0.1), reason: k);
        expect(r.bottom, lessThanOrEqualTo(window.bottom + 0.1), reason: k);
      }
    });

    testWidgets('with no range the lane says nothing and offers the switch', (
      tester,
    ) async {
      await lane(tester);
      expect(label(), findsNothing);
      expect(find.byKey(const Key('loop-band')), findsNothing);
      expect(find.byKey(const Key('arrangement-loop-toggle')), findsOneWidget);
      expect(find.byKey(const Key('arrangement-loop-clear')), findsNothing);
    });

    testWidgets('a drag on the loop bar sets a range, snapped to 1/8T', (
      tester,
    ) async {
      final be = await lane(tester, division: 12);
      // 1/8T is 320 ticks a step: 4040 and 7580 are between steps, and snap to 4160 (bar 2 + 1/12) and 7680 (bar 3)
      await drag(
        tester,
        Offset(xOf(tester, 4040), barY(tester)),
        xOf(tester, 7580) - xOf(tester, 4040),
      );
      expect(sets(be), ['setLoop 4160 7680']);
      expect(labelText(tester), 'Loop bar 2 + 1/12 to bar 3');
      expect(find.byKey(const Key('loop-band')), findsOneWidget);
    });

    testWidgets('while the range is dragged the label follows it, snapped', (
      tester,
    ) async {
      final be = await lane(tester, division: 12);
      final from = Offset(xOf(tester, 4040), barY(tester));
      final g = await tester.startGesture(from);
      await g.moveTo(from + Offset(30, 0));
      await tester.pump();
      await g.moveTo(Offset(xOf(tester, 7580), from.dy));
      await tester.pump();
      expect(labelText(tester), 'Loop bar 2 + 1/12 to bar 3');
      expect(sets(be), isEmpty, reason: 'nothing is set until the finger lifts');
      // taken back to where it began, it is one step long (a range is never shorter)
      await g.moveTo(from + const Offset(1, 0));
      await tester.pump();
      expect(labelText(tester), 'Loop bar 2 + 1/12 to bar 2 + 1/6');
      await g.up();
      await tester.pump();
    });

    testWidgets('at 1/64, zoomed right in, a range snaps to sixty-fourths', (
      tester,
    ) async {
      final be = await lane(tester);
      await division(tester, 64);
      await zoomIn(tester);
      expect(perBar(tester), closeTo(44 * 64, 1), reason: 'zoomed right in');
      // the tick at the middle of the view, then a drag of 100 dp to its right
      final x0 = tester.getCenter(find.byKey(const Key('arrangement-scroll'))).dx;
      final t0 = (x0 - xOf(tester, 0)) / perBar(tester) * 3840;
      final t1 = t0 + 100 / perBar(tester) * 3840;
      await drag(tester, Offset(x0, barY(tester)), 100);
      int snap(double t) => (t / 60).round() * 60;
      expect(sets(be), ['setLoop ${snap(t0)} ${snap(t1)}']);
      expect(snap(t0) % 60, 0);
      expect(snap(t1) - snap(t0), inInclusiveRange(120, 180));
      expect(labelText(tester), contains('/64'));
    });

    testWidgets('a drag from right to left reads and sets the same range', (
      tester,
    ) async {
      final be = await lane(tester, division: 12);
      await drag(
        tester,
        Offset(xOf(tester, 7580), barY(tester)),
        xOf(tester, 4040) - xOf(tester, 7580),
      );
      expect(sets(be), ['setLoop 4160 7680']);
      expect(labelText(tester), 'Loop bar 2 + 1/12 to bar 3');
    });

    testWidgets('the edge handles are big enough and move one edge each', (
      tester,
    ) async {
      final be = await lane(tester, range: (3840 * 2, 3840 * 4));
      expect(labelText(tester), 'Loop bar 3 to bar 5');
      final start = find.byKey(const Key('loop-handle-start'));
      final end = find.byKey(const Key('loop-handle-end'));
      for (final h in [start, end]) {
        final r = tester.getRect(h);
        expect(r.width, greaterThanOrEqualTo(28));
        expect(r.height, greaterThanOrEqualTo(24));
      }
      expect(
        tester.getRect(start).right,
        lessThanOrEqualTo(tester.getRect(end).left),
        reason: 'the two never overlap',
      );
      // the end one bar later (44 dp), then the start half a bar earlier
      await drag(tester, tester.getCenter(end), 44);
      expect(sets(be).last, 'setLoop 7680 19200');
      expect(labelText(tester), 'Loop bar 3 to bar 6');
      await drag(tester, tester.getCenter(start), -22);
      expect(sets(be).last, 'setLoop 5760 19200');
      expect(labelText(tester), 'Loop bar 2.3 to bar 6');
      expect(be.calls.where((c) => c == 'toggleLoop'), isEmpty);
    });

    testWidgets('an edge dragged past the other swaps, and is still a step long', (
      tester,
    ) async {
      final be = await lane(tester, range: (3840 * 2, 3840 * 4));
      await drag(
        tester,
        tester.getCenter(find.byKey(const Key('loop-handle-start'))),
        44 * 4,
      );
      expect(sets(be), ['setLoop 15360 23040']);
      expect(labelText(tester), 'Loop bar 5 to bar 7');
    });

    testWidgets('an edge snaps to the grid: 1/8T here', (tester) async {
      final be = await lane(
        tester,
        division: 12,
        range: (3840 * 2, 3840 * 4),
      );
      final end = find.byKey(const Key('loop-handle-end'));
      // 20 dp is 1745 ticks: the end goes from 15360 to 17105, which snaps to 53 steps of 320
      await drag(tester, tester.getCenter(end), 20);
      expect(sets(be).last, 'setLoop 7680 16960');
      expect(labelText(tester), 'Loop bar 3 to bar 5 + 5/12');
      // a finger that moves less than the touch slop does not move the edge at all
      final before = sets(be).length;
      await drag(tester, tester.getCenter(find.byKey(const Key('loop-handle-end'))), 5);
      expect(sets(be).length, before);
    });

    testWidgets('zoomed right in, an edge moves in sixty-fourths', (
      tester,
    ) async {
      final be = await lane(tester, range: (3840, 3840 * 2));
      await division(tester, 64);
      await zoomIn(tester);
      // bring the end edge into view
      final pos = tester
          .state<ScrollableState>(
            find.descendant(
              of: find.byKey(const Key('arrangement-scroll')),
              matching: find.byType(Scrollable),
            ),
          )
          .position;
      pos.jumpTo(3840 * 2 / 3840 * perBar(tester) - 200);
      await tester.pump();
      final end = find.byKey(const Key('loop-handle-end'));
      expect(tester.getRect(end).width, greaterThanOrEqualTo(28));
      final edgeX = xOf(tester, 3840 * 2);
      expect(edgeX, inInclusiveRange(150.0, 250.0));
      // 100 dp at 2816 dp a bar is 136 ticks: the end goes from 7680 to 7800 (two sixty-fourths)
      await drag(tester, tester.getCenter(end), 100);
      expect(sets(be).last, 'setLoop 3840 7800');
      expect(labelText(tester), 'Loop bar 2 to bar 3 + 1/32');
    });

    testWidgets('zoomed right out, handles are as big and an edge still moves', (
      tester,
    ) async {
      final be = await lane(tester, range: (3840 * 2, 3840 * 4));
      final c = tester.getCenter(find.byKey(const Key('arrangement-scroll')));
      await twoFingers(tester, c, 160, 8);
      await twoFingers(tester, c, 160, 8);
      expect(perBar(tester), closeTo(22, 0.5), reason: 'half the usual');
      final end = find.byKey(const Key('loop-handle-end'));
      expect(tester.getRect(end).width, greaterThanOrEqualTo(28));
      await drag(tester, tester.getCenter(end), 22); // a bar at half size
      expect(sets(be).last, 'setLoop 7680 19200');
    });

    testWidgets('a range one step long keeps two separate handles at every zoom', (
      tester,
    ) async {
      await lane(tester, division: 64, range: (3840 * 3, 3840 * 3 + 60));
      final end = find.byKey(const Key('loop-handle-end'));
      final start = find.byKey(const Key('loop-handle-start'));
      expect(
        tester.getRect(start).right,
        lessThanOrEqualTo(tester.getRect(end).left + 0.01),
      );
      expect(tester.getRect(start).width, greaterThanOrEqualTo(28));
      expect(tester.getRect(end).width, greaterThanOrEqualTo(28));
    });

    testWidgets('the Loop switch keeps the range and the clear takes it away', (
      tester,
    ) async {
      final be = await lane(tester, range: (3840, 3840 * 3));
      expect(labelText(tester), 'Loop bar 2 to bar 4');
      await tester.tap(find.byKey(const Key('arrangement-loop-toggle')));
      await tester.pump(const Duration(milliseconds: 60));
      expect(be.calls.last, 'toggleLoop');
      expect(be.loopOn, isFalse);
      expect(labelText(tester), 'Loop bar 2 to bar 4 \u00b7 off');
      expect(find.byKey(const Key('loop-band')), findsOneWidget, reason: 'kept');
      await tester.tap(find.byKey(const Key('arrangement-loop-toggle')));
      await tester.pump(const Duration(milliseconds: 60));
      expect(be.loopOn, isTrue);
      expect(labelText(tester), 'Loop bar 2 to bar 4');
      await tester.tap(find.byKey(const Key('arrangement-loop-clear')));
      await tester.pump(const Duration(milliseconds: 60));
      expect(be.calls.last, 'clearLoop');
      expect(label(), findsNothing);
      expect(find.byKey(const Key('loop-band')), findsNothing);
      expect(find.byKey(const Key('arrangement-loop-clear')), findsNothing);
      // with none set the switch makes one (four bars, from the engine)
      await tester.tap(find.byKey(const Key('arrangement-loop-toggle')));
      await tester.pump(const Duration(milliseconds: 60));
      expect(labelText(tester), 'Loop bar 1 to bar 5');
    });

    testWidgets('one finger on the lane still scrolls it, with a range set', (
      tester,
    ) async {
      final be = await lane(tester, range: (3840, 3840 * 3));
      be.clips.add(
        const ClipInfo(
          index: 1,
          saved: 1,
          name: 'Far',
          bar: 30,
          bars: 1,
          at: 30,
          len: 1,
          length: '1 bar',
        ),
      );
      await tester.pump(const Duration(milliseconds: 60));
      final view = tester.getRect(find.byKey(const Key('arrangement-scroll')));
      final window = tester.getRect(find.byKey(const Key('lanes-scroll')));
      final bar = tester.getRect(find.byKey(const Key('loop-bar')));
      final before = scrolled(tester);
      // just below the loop bar, on empty lane (inside the window the lanes are seen through)
      await tester.dragFrom(
        Offset(view.left + 300, (bar.bottom + window.bottom) / 2),
        const Offset(-200, 0),
      );
      await tester.pump();
      expect(scrolled(tester), greaterThan(before + 100));
      expect(sets(be), isEmpty);
    });

    testWidgets('a drag on the loop bar draws a range and does not scroll', (
      tester,
    ) async {
      final be = await lane(tester, division: 12);
      be.clips.add(
        const ClipInfo(
          index: 1,
          saved: 1,
          name: 'Far',
          bar: 30,
          bars: 1,
          at: 30,
          len: 1,
          length: '1 bar',
        ),
      );
      await tester.pump(const Duration(milliseconds: 60));
      final before = scrolled(tester);
      await drag(tester, Offset(300, barY(tester)), -150);
      expect(scrolled(tester), before);
      expect(sets(be), hasLength(1));
    });

    testWidgets('a pinch over the loop bar zooms and sets nothing', (
      tester,
    ) async {
      final be = await lane(tester, division: 12, range: (3840, 3840 * 3));
      final w0 = perBar(tester);
      await twoFingers(tester, Offset(200, barY(tester)), 40, 120);
      expect(perBar(tester), greaterThan(w0 * 2), reason: 'a spread zooms in');
      expect(sets(be), isEmpty);
    });

    testWidgets('a second finger turns an edge drag into a zoom, not a range', (
      tester,
    ) async {
      final be = await lane(tester, range: (3840 * 2, 3840 * 4));
      final end = tester.getCenter(find.byKey(const Key('loop-handle-end')));
      final a = await tester.startGesture(end, pointer: 51);
      await a.moveTo(end + const Offset(30, 0));
      await tester.pump();
      final b = await tester.startGesture(Offset(100, end.dy), pointer: 52);
      await tester.pump();
      await a.moveTo(end + const Offset(60, 0));
      await tester.pump();
      await a.up();
      await b.up();
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 60));
      expect(sets(be), isEmpty);
    });

    testWidgets('a tap on the loop bar still seeks, and a clip drags as before', (
      tester,
    ) async {
      final be = await lane(tester, range: (3840 * 2, 3840 * 4));
      await tester.tapAt(Offset(xOf(tester, 3840 * 6), barY(tester)));
      expect(be.calls.where((c) => c.startsWith('seek')), isNotEmpty);
      expect(sets(be), isEmpty);
      await tester.drag(find.byKey(const Key('clip-0')), const Offset(44, 0));
      await tester.pump();
      expect(be.calls.where((c) => c.startsWith('moveTo')), isNotEmpty);
      expect(sets(be), isEmpty);
    });
  });

  testWidgets('tapping the arrangement ruler seeks the playhead', (
    tester,
  ) async {
    final be = await pump(tester);
    be.clips.add(
      const ClipInfo(
        index: 0,
        saved: 1,
        name: 'Verse',
        bar: 0,
        bars: 4,
        at: 0,
        len: 4,
        length: '4 bars',
      ),
    );
    await tester.pump(const Duration(milliseconds: 50));
    final ruler = tester.getRect(find.byKey(const Key('arrangement-ruler')));
    // The clip covers bars 1-4; tap an empty bar so the ruler, not the clip, gets the seek.
    await tester.tapAt(Offset(ruler.left + 5 * 44 + 22, ruler.center.dy));
    expect(
      be.calls.where((c) => c.startsWith('seek')),
      isNotEmpty,
      reason: 'a tap on the ruler seeks',
    );
  });

  testWidgets('a selected clip shows a delete action that removes it', (
    tester,
  ) async {
    final be = await pump(tester);
    be.clips.add(
      const ClipInfo(
        index: 0,
        saved: 1,
        name: 'Verse',
        bar: 0,
        bars: 4,
        at: 0,
        len: 4,
        length: '4 bars',
      ),
    );
    await tester.pump(const Duration(milliseconds: 50));
    expect(find.byKey(const Key('clip-remove')), findsNothing);
    await tester.tap(find.byKey(const Key('clip-0')));
    await tester.pumpAndSettle();
    expect(find.byKey(const Key('clip-remove')), findsOneWidget);
    await tester.tap(find.byKey(const Key('clip-remove')));
    await tester.pump();
    expect(be.calls.last, 'removeClip 0');
  });

  testWidgets('dragging a saved loop in the bank reorders it', (tester) async {
    final be = await pump(tester);
    await tester.tap(find.byKey(const Key('page-1')));
    await tester.pumpAndSettle();
    be.saved.addAll(const [
      SavedInfo(id: 1, name: 'One', bars: 1, length: '1 bar'),
      SavedInfo(id: 2, name: 'Two', bars: 1, length: '1 bar'),
    ]);
    await tester.pump(const Duration(milliseconds: 50));
    expect(find.text('One · 1 bar'), findsOneWidget);
    final g = await tester.startGesture(
      tester.getCenter(find.byKey(const ValueKey(1))),
    );
    await tester.pump(const Duration(milliseconds: 600));
    await g.moveBy(const Offset(0, 48));
    await tester.pump();
    await g.up();
    await tester.pumpAndSettle();
    expect(
      be.calls.where((c) => c.startsWith('moveSaved')),
      isNotEmpty,
      reason: 'a long-press drag reorders the bank',
    );
  });

  testWidgets('steps per bar are picked from a list', (tester) async {
    final be = await pump(tester);
    await tester.tap(find.byKey(const Key('resolution')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('resolution-1/8T')));
    await tester.pumpAndSettle();
    expect(be.calls.last, 'resolution 1/8T');
    expect(find.text('1/8T ▾'), findsOneWidget);
    expect(find.byKey(const Key('step-0-11')), findsOneWidget);
    expect(find.byKey(const Key('step-0-12')), findsNothing);
  });

  testWidgets('undo takes back any change and is off with nothing to undo', (
    tester,
  ) async {
    final be = await pump(tester);
    await tester.tap(find.byKey(const Key('undo')));
    expect(be.calls, ['undo']);
    be.undoLabel = '';
    await tester.pump(const Duration(milliseconds: 50));
    await tester.tap(find.byKey(const Key('undo')));
    expect(be.calls, ['undo'], reason: 'disabled with nothing to undo');
  });

  testWidgets(
    'a long press opens the pad sheet, but not while record is armed',
    (tester) async {
      final be = await pump(tester);
      final g = await tester.startGesture(
        tester.getCenter(find.byKey(const Key('pad-2'))),
      );
      await tester.pump(const Duration(milliseconds: 200));
      expect(
        find.byKey(const Key('pad-sheet')),
        findsNothing,
        reason: 'a short touch only plays',
      );
      await tester.pump(const Duration(milliseconds: 300));
      await tester.pump();
      expect(find.byKey(const Key('pad-sheet')), findsOneWidget);
      expect(be.calls.first, 'down 2', reason: 'the touch played first');
      await g.up();
      await tester.tap(find.byKey(const Key('sheet-close')));
      await tester.pump();
      expect(find.byKey(const Key('pad-sheet')), findsNothing);

      await tester.tap(find.byKey(const Key('rec')));
      await tester.pump(const Duration(milliseconds: 50));
      final h = await tester.startGesture(
        tester.getCenter(find.byKey(const Key('pad-2'))),
      );
      await tester.pump(const Duration(milliseconds: 600));
      expect(
        find.byKey(const Key('pad-sheet')),
        findsNothing,
        reason: 'armed: a resting finger never opens the sheet',
      );
      await h.up();
    },
  );

  testWidgets(
    'the pad sheet stays at half height so the pads above still play, and drags to full',
    (tester) async {
      final be = await pump(tester);
      final g = await tester.startGesture(
        tester.getCenter(find.byKey(const Key('pad-6'))),
      );
      await tester.pump(const Duration(milliseconds: 450));
      await g.up();
      await tester.pump();
      final sheet = tester.getRect(find.byKey(const Key('pad-sheet')));
      final top = tester.getRect(find.byKey(const Key('pad-6')));
      expect(
        sheet.top,
        greaterThan(top.bottom),
        reason: 'the top pads stay uncovered',
      );
      be.calls.clear();
      await tester.tap(find.byKey(const Key('pad-6')));
      expect(be.calls, ['down 6', 'up 6']);
      await tester.tap(find.byKey(const Key('sheet-handle')));
      await tester.pump();
      expect(
        tester.getRect(find.byKey(const Key('pad-sheet'))).top,
        lessThan(sheet.top),
      );
    },
  );

  testWidgets(
    'edit pads mode: a tap selects instead of playing, the gate badge toggles, and a tile adds a pad',
    (tester) async {
      final be = await pump(tester);
      await tester.tap(find.byKey(const Key('gate-3')));
      expect(
        be.calls.where((c) => c.startsWith('gate')),
        isEmpty,
        reason: 'in play mode the badge does nothing',
      );
      be.calls.clear();
      await menu(tester, 'menu-edit');
      expect(find.byKey(const Key('editing')), findsOneWidget);
      await tester.tap(find.byKey(const Key('gate-1')));
      await tester.pump();
      expect(be.calls, ['gate 1']);
      expect(
        find.byKey(const Key('pad-sheet')),
        findsNothing,
        reason: 'the badge tap does not select the pad',
      );
      await tester.tap(find.byKey(const Key('pad-0')));
      await tester.pump();
      expect(find.byKey(const Key('pad-sheet')), findsOneWidget);
      expect(
        be.calls.where((c) => c.startsWith('down')),
        isEmpty,
        reason: 'nothing played',
      );
      await tester.tap(find.byKey(const Key('sheet-close')));
      await tester.pump();
      await tester.tap(find.byKey(const Key('add-pad')));
      await tester.pump(const Duration(milliseconds: 50));
      expect(be.calls.last, 'addPad');
      expect(find.byKey(const Key('pad-8')), findsOneWidget);
      await menu(tester, 'menu-edit');
      expect(find.byKey(const Key('editing')), findsNothing);
    },
  );

  testWidgets(
    'the pad sheet: name typed, a number typed beside its slider, a switch, a list, bypass, chain order, remove',
    (tester) async {
      final be = await pump(tester, size: const Size(400, 1000));
      await menu(tester, 'menu-edit');
      await tester.tap(find.byKey(const Key('pad-1')));
      await tester.pump(const Duration(milliseconds: 50));
      await tester.tap(find.byKey(const Key('sheet-handle')));
      await tester.pump();
      await typeInto(tester, 'pad-name', 'Snare 2');
      expect(be.calls.last, 'type name 1 Snare 2');
      expect(find.text('Snare 2'), findsWidgets);
      expect(find.byKey(const Key('waveform')), findsOneWidget);

      await typeInto(tester, 'param-gain', '-6.5');
      expect(be.calls.last, 'type param 1 0 gain -6.5');
      await tester.drag(
        find.byKey(const Key('slider-gain')),
        const Offset(40, 0),
      );
      expect(
        be.calls.last,
        'number 1 0 gain',
        reason: 'the slider stays beside the typed number',
      );
      await tester.tap(find.byKey(const Key('plugin-on')));
      expect(be.calls.last, 'bypass 1 0');
      await tester.tap(find.byKey(const Key('plugin-right')));
      expect(be.calls.last, 'movePlugin 1 0 1');
      await tester.pump(const Duration(milliseconds: 50));

      await tester.tap(find.byKey(const Key('chip-1')));
      await tester.pump();
      await tester.tap(find.byKey(const Key('param-preserve')));
      expect(be.calls.last, 'on 1 1 preserve false');
      await tester.tap(find.byKey(const Key('param-quality')));
      await tester.pumpAndSettle();
      await tester.tap(find.text('best').last);
      await tester.pumpAndSettle();
      expect(be.calls.last, 'choice 1 1 quality best');
      await tester.tap(find.byKey(const Key('plugin-remove')));
      expect(be.calls.last, 'removePlugin 1 1');

      await tester.tap(find.byKey(const Key('add-plugin')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('add-weirdnet.duration')));
      await tester.pumpAndSettle();
      expect(be.calls.last, 'addPlugin 1 weirdnet.duration');
      await tester.tap(find.byKey(const Key('sheet-gate')));
      expect(be.calls.last, 'gate 1');
      await tester.tap(find.byKey(const Key('sheet-hold')));
      await tester.pump();
      expect(be.calls.last, 'audition 1 true');
      expect(
        tester.widget<FilterChip>(find.byKey(const Key('sheet-hold'))).selected,
        isTrue,
        reason: 'the chip shows the pad is held',
      );
      await tester.tap(find.byKey(const Key('sheet-hold')));
      await tester.pump();
      expect(be.calls.last, 'audition 1 false');
      await tester.tap(find.byKey(const Key('sheet-export')));
      await tester.pumpAndSettle();
      expect(be.calls.sublist(be.calls.length - 2), [
        'exportBytes 1',
        'message Exported pad-2.wav',
      ]);
      expect(be.files.saved.last, 'pad-2.wav 2 audio/wav');
      await tester.tap(find.byKey(const Key('sheet-remove-pad')));
      await tester.pump();
      expect(be.calls.last, 'removePad 1');
      expect(find.byKey(const Key('pad-sheet')), findsNothing);
    },
  );

  testWidgets(
    'the timeline sits at the top, above the pads: tap a pass to select it, long-press to mute or remove it',
    (tester) async {
      final be = await pump(tester);
      expect(find.byKey(const Key('timeline')), findsOneWidget);
      expect(
        tester.getTopLeft(find.byKey(const Key('timeline'))).dy,
        lessThan(tester.getTopLeft(find.byKey(const Key('pad-0'))).dy),
        reason: 'the timeline is above the pads',
      );
      expect(
        tester.getTopLeft(find.byKey(const Key('arrangement-lane'))).dy,
        lessThan(tester.getTopLeft(find.byKey(const Key('pad-0'))).dy),
        reason: 'the arrangement is above the pads',
      );
      be.passes.addAll([
        PassBlock(
          id: 1,
          start: 0,
          beats: 4,
          muted: false,
          hits: 5,
          selected: false,
        ),
        PassBlock(
          id: 2,
          start: 4,
          beats: 4,
          muted: true,
          hits: 3,
          selected: false,
        ),
      ]);
      await tester.pump(const Duration(milliseconds: 50));
      // on this short screen the lanes open on the arrangement: one swipe down brings the timeline in
      await tester.drag(
        find.byKey(const Key('lanes-scroll')),
        const Offset(0, 60),
      );
      await tester.pumpAndSettle();
      expect(find.textContaining('(muted)'), findsOneWidget);
      await tester.tap(find.byKey(const Key('pass-1')));
      await tester.pumpAndSettle();
      expect(be.calls.last, 'select 1');
      await tester.tap(find.byKey(const Key('page-0')));
      await tester.pumpAndSettle();
      expect(
        find.textContaining('Editing pass 1'),
        findsOneWidget,
        reason: 'the strip says it is editing the pass',
      );
      await tester.tap(find.byKey(const Key('step-0-3')));
      expect(
        be.calls.last,
        'step 0 3',
        reason:
            'a tap on a cell goes to the engine, which edits the selected pass',
      );
      await tester.tap(find.byKey(const Key('pass-1')));
      await tester.pumpAndSettle();
      expect(be.calls.last, 'select 1');
      expect(be.stripPass, 0, reason: 'the selected pass again clears it');
      await tester.longPress(find.byKey(const Key('pass-1')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('pass-mute')));
      await tester.pumpAndSettle();
      expect(be.calls.last, 'mute 1');
      await tester.longPress(find.byKey(const Key('pass-2')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const Key('pass-remove')));
      await tester.pumpAndSettle();
      expect(be.calls.last, 'deletePass 2');
      await tester.tap(find.byKey(const Key('page-0')));
      await tester.pumpAndSettle();
      expect(find.byKey(const Key('strip-rows')), findsOneWidget);
    },
  );

  testWidgets(
    'portrait: the collaborators slide-over dims the pads and blocks them',
    (tester) async {
      final be = await pump(tester);
      await tester.tap(find.byKey(const Key('people')));
      await tester.pump();
      expect(find.byKey(const Key('collaborators')), findsOneWidget);
      expect(find.text('Not in a session (fake)'), findsOneWidget);
      expect(
        tester.getRect(find.byKey(const Key('collaborators'))).width,
        closeTo(400 * 0.85, 1),
      );
      await tester.tapAt(
        tester.getTopLeft(find.byKey(const Key('pad-0'))) +
            const Offset(10, 10),
        kind: PointerDeviceKind.touch,
      );
      expect(
        be.calls.where((c) => c.startsWith('down')),
        isEmpty,
        reason: 'the pads are off under the slide-over',
      );
      await tester.tap(find.byKey(const Key('collaborators-close')));
      await tester.pump();
      expect(find.byKey(const Key('collaborators')), findsNothing);
    },
  );

  testWidgets(
    'landscape: the transport is a rail, and the pads stay live under the slide-over',
    (tester) async {
      final be = await pump(tester, size: const Size(800, 400));
      expect(
        tester.getCenter(find.byKey(const Key('play'))).dx,
        lessThan(tester.getRect(find.byKey(const Key('pad-0'))).left),
        reason: 'the rail is left of the pads',
      );
      await tester.tap(find.byKey(const Key('people')));
      await tester.pump();
      expect(
        tester.getRect(find.byKey(const Key('collaborators'))).width,
        closeTo(800 * 0.4, 1),
      );
      await tester.tap(find.byKey(const Key('pad-0')));
      expect(be.calls, ['down 0', 'up 0']);
    },
  );

  testWidgets(
    'tablet: loop strip and timeline at once, the collaborators panel always there, the sheet at the side',
    (tester) async {
      await pump(tester, size: const Size(1200, 800));
      expect(find.byKey(const Key('strip-rows')), findsOneWidget);
      expect(find.byKey(const Key('timeline')), findsOneWidget);
      expect(find.byKey(const Key('loop-pages')), findsNothing);
      expect(find.byKey(const Key('collaborators')), findsOneWidget);
      expect(
        find.byKey(const Key('collaborators-close')),
        findsNothing,
        reason: 'permanent in landscape',
      );
      await menu(tester, 'menu-edit');
      await tester.tap(find.byKey(const Key('pad-0')));
      await tester.pump(const Duration(milliseconds: 50));
      final sheet = tester.getRect(find.byKey(const Key('pad-sheet')));
      expect(sheet.width, 380);
      expect(sheet.right, 1200);
    },
  );

  testWidgets('tablet: 4 by 4 for 16 pads and 8 by 4 for 32, without banks', (
    tester,
  ) async {
    final be = await pump(tester, size: const Size(1200, 800));
    be.pads = 16;
    await tester.pump(const Duration(milliseconds: 50));
    expect(
      tester.getCenter(find.byKey(const Key('pad-4'))).dy,
      lessThan(tester.getCenter(find.byKey(const Key('pad-3'))).dy),
      reason: 'four a row',
    );
    be.pads = 32;
    await tester.pump(const Duration(milliseconds: 50));
    expect(find.byKey(const Key('bank-0')), findsNothing);
    expect(find.byKey(const Key('pad-31')), findsOneWidget);
    expect(
      tester.getCenter(find.byKey(const Key('pad-8'))).dy,
      lessThan(tester.getCenter(find.byKey(const Key('pad-7'))).dy),
      reason: 'eight a row',
    );
  });

  testWidgets(
    'a phone splits more than 16 pads into banks; the grid never scrolls',
    (tester) async {
      final be = await pump(tester);
      be.pads = 20;
      await tester.pump(const Duration(milliseconds: 50));
      expect(find.byKey(const Key('pad-15')), findsOneWidget);
      expect(find.byKey(const Key('pad-16')), findsNothing);
      await tester.tap(find.byKey(const Key('bank-1')));
      await tester.pump();
      expect(find.byKey(const Key('pad-16')), findsOneWidget);
      expect(find.byKey(const Key('pad-0')), findsNothing);
      final r = tester.getRect(find.byKey(const Key('pad-16')));
      expect(r.shortestSide, greaterThanOrEqualTo(72));
    },
  );

  testWidgets('the pad count and the recording delay are typed from the menu', (
    tester,
  ) async {
    final be = await pump(tester);
    await menu(tester, 'menu-pads');
    await tester.enterText(find.byKey(const Key('pads-field')), '12');
    await tester.tap(find.byKey(const Key('pads-apply')));
    await tester.pumpAndSettle();
    expect(be.calls.last, 'type pads 12');
    expect(find.byKey(const Key('pad-11')), findsOneWidget);
    await menu(tester, 'menu-latency');
    await tester.enterText(find.byKey(const Key('latency-field')), '18.5');
    await tester.tap(find.byKey(const Key('latency-apply')));
    await tester.pumpAndSettle();
    expect(be.calls.last, 'type latency 18.5');
    await menu(tester, 'menu-add-pad');
    expect(be.calls.last, 'addPad');
  });

  testWidgets('the lock leaves only the pads and Panic', (tester) async {
    final be = await pump(tester);
    await menu(tester, 'menu-lock');
    await tester.tap(find.byKey(const Key('play')), warnIfMissed: false);
    await tester.tap(find.byKey(const Key('bars+')), warnIfMissed: false);
    expect(be.calls, isEmpty, reason: 'locked controls do nothing');
    expect(find.byKey(const Key('menu')), findsNothing);
    await tester.tap(find.byKey(const Key('pad-0')));
    await tester.tap(find.byKey(const Key('panic')));
    expect(be.calls, ['down 0', 'up 0', 'releaseAll', 'stop']);
    await tester.tap(find.byKey(const Key('unlock')));
    await tester.pump();
    await tester.tap(find.byKey(const Key('play')));
    expect(be.calls.last, 'play');
  });

  testWidgets(
    'Save project, Export mix and Open project go through the file picker',
    (tester) async {
      final be = await pump(tester);
      await menu(tester, 'menu-save');
      expect(be.files.saved, ['Beat.songnotes 3 application/zip']);
      expect(be.calls, ['projectFile', 'save', 'message Saved Beat.songnotes']);

      be.calls.clear();
      await menu(tester, 'menu-export');
      expect(be.files.saved.last, 'Beat.wav 2 audio/wav');
      expect(be.calls, ['exportBytes null', 'message Exported Beat.wav']);

      be.calls.clear();
      await menu(tester, 'menu-open');
      expect(find.text('Open another project?'), findsOneWidget);
      await tester.tap(find.byKey(const Key('confirm-open')));
      await tester.pumpAndSettle();
      expect(be.calls, ['openProjectFile 4 Other.songnotes']);

      // Save first saves, then opens.
      be.calls.clear();
      await menu(tester, 'menu-open');
      await tester.tap(find.byKey(const Key('open-save-first')));
      await tester.pumpAndSettle();
      expect(be.calls, [
        'projectFile',
        'save',
        'message Saved Beat.songnotes',
        'openProjectFile 4 Other.songnotes',
      ]);
    },
  );

  testWidgets('a cancelled picker saves, exports and opens nothing', (
    tester,
  ) async {
    final be = await pump(tester);
    be.files.cancel = true;
    await menu(tester, 'menu-save');
    expect(be.calls, ['projectFile', 'message Save cancelled']);
    be.calls.clear();
    await menu(tester, 'menu-export');
    expect(be.calls, ['exportBytes null', 'message Export cancelled']);
    be.calls.clear();
    await menu(tester, 'menu-open');
    await tester.tap(find.byKey(const Key('confirm-open')));
    await tester.pumpAndSettle();
    expect(be.calls, ['message Open cancelled']);
    expect(be.files.saved, isEmpty);
  });
}
