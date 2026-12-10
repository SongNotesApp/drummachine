import 'dart:async';
import 'dart:math' as math;

import 'package:flutter/foundation.dart' show listEquals;
import 'package:material_ui/material_ui.dart';
import 'package:drummachine_app/backend.dart';
import 'package:drummachine_app/files.dart';
import 'package:drummachine_app/ui/bank.dart';
import 'package:drummachine_app/ui/lane_math.dart';
import 'package:drummachine_app/ui/collaborators.dart';
import 'package:drummachine_app/ui/loop_strip.dart';
import 'package:drummachine_app/ui/pad_sheet.dart';
import 'package:drummachine_app/ui/pad_grid.dart';
import 'package:drummachine_app/ui/timeline.dart';
import 'package:drummachine_app/ui/transport.dart';

import 'package:drummachine_app/theme/theme.dart';

/// The phone UI: a big multitouch pad grid first, a compact transport (a bar on top, a rail on the left in landscape), and the loop
/// pass timeline and arrangement lane at the top, above the pads, then the loop strip and loop bank as a panel under the pads (two pages; all at once on a tablet). The pad sheet and the collaborators
/// slide-over open on demand.
class DrumApp extends StatelessWidget {
  const DrumApp({
    super.key,
    required this.backend,
    this.files = const SystemFiles(),
  });
  final DrumBackend backend;
  final FilePort files;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Drum machine',
      debugShowCheckedModeBanner: false,
      theme: songNotesTheme(),
      home: DrumScreen(backend: backend, files: files),
    );
  }
}

class DrumScreen extends StatefulWidget {
  const DrumScreen({
    super.key,
    required this.backend,
    this.files = const SystemFiles(),
    this.pollInterval = const Duration(milliseconds: 33),
  });
  final DrumBackend backend;
  final FilePort files;
  final Duration pollInterval;

  @override
  State<DrumScreen> createState() => _DrumScreenState();
}

class _DrumScreenState extends State<DrumScreen> with WidgetsBindingObserver {
  late Snapshot snap;
  List<PassBlock> blocks = const [];
  List<SavedInfo> saved = const [];
  List<ClipInfo> clips = const [];
  late ArrangementInfo arrInfo;

  /// The window over the timeline and arrangement lanes; on a short screen it opens on the arrangement.
  final _lanesScroll = ScrollController(initialScrollOffset: kTimelineLaneH);
  PadDetail? detail;
  Timer? timer;
  String lastMessage = '';

  /// Interface state only (what is open); everything about the project is in the engine.
  bool editPads = false, people = false, locked = false, sheetExpanded = false;
  int? sheetPad;

  /// The build's version text and its About text (they do not change while the app runs).
  late final String version = be.versionLabel(), about = be.versionAbout();

  DrumBackend get be => widget.backend;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    snap = be.snapshot();
    blocks = be.timeline();
    saved = be.bank();
    clips = be.arrangement();
    arrInfo = be.arrangementInfo();
    timer = Timer.periodic(widget.pollInterval, (_) => refresh());
  }

  @override
  void dispose() {
    timer?.cancel();
    WidgetsBinding.instance.removeObserver(this);
    _lanesScroll.dispose();
    super.dispose();
  }

  /// Leaving the app lets go of every pad and saves the project (the system may end the process in the background).
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.paused ||
        state == AppLifecycleState.inactive) {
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
    final b = s.passes == 0 ? const <PassBlock>[] : be.timeline();
    var pad = sheetPad;
    if (pad != null && pad >= s.pads.length) pad = null;
    final d = pad == null ? null : be.padDetail(pad);
    final sv = be.bank();
    final cl = be.arrangement();
    final ar = be.arrangementInfo();
    // Redraw only when something changed: an idle screen stays idle (less battery, and uiautomator can read it).
    if (mounted &&
        !(sameSnapshot(s, snap) &&
            listEquals(b, blocks) &&
            listEquals(sv, saved) &&
            listEquals(cl, clips) &&
            ar == arrInfo &&
            pad == sheetPad &&
            sameDetail(d, detail))) {
      setState(() {
        snap = s;
        blocks = b;
        saved = sv;
        clips = cl;
        arrInfo = ar;
        sheetPad = pad;
        detail = d;
      });
    }
  }

  void act(void Function() f) {
    f();
    refresh();
  }

  /// Save project: the save picker writes the project as one `.songnotes` file wherever the user picks; the app's own copy is
  /// saved too. Returns whether it was written.
  Future<bool> saveToFile() async {
    final bytes = be.projectFile();
    refresh();
    if (bytes.isEmpty) return false;
    final name = be.suggestedFileName('project');
    return pick(
      () => widget.files.save(
        name: name,
        bytes: bytes,
        mimeType: 'application/zip',
      ),
      done: () {
        be.saveProject();
        be.showMessage('Saved $name');
      },
      what: 'Save',
    );
  }

  /// Export: renders the mix (or pad [pad]'s sound) and the save picker writes the WAV where the user picks.
  Future<void> exportToFile({int? pad}) async {
    final bytes = be.exportBytes(pad: pad);
    refresh();
    if (bytes.isEmpty) return;
    final name = be.suggestedFileName('wav', pad: pad);
    await pick(
      () => widget.files.save(name: name, bytes: bytes, mimeType: 'audio/wav'),
      done: () => be.showMessage('Exported $name'),
      what: 'Export',
    );
  }

  /// Open project: asks first (the opened file replaces the app's copy, so the current project is gone unless it was saved to a
  /// file), offering to save it, then reads the picked `.songnotes` file.
  Future<void> openFromFile(BuildContext context) async {
    final choice = await showDialog<String>(
      context: context,
      builder: (_) => AlertDialog(
        title: const Text('Open another project?'),
        content: Text(
          snap.dirty
              ? 'The current project has unsaved changes. Opening a file replaces it.'
              : 'Opening a file replaces the current project. Save it to a file first to keep a copy.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, 'cancel'),
            child: const Text('Cancel'),
          ),
          TextButton(
            key: const Key('open-save-first'),
            onPressed: () => Navigator.pop(context, 'save'),
            child: const Text('Save first'),
          ),
          TextButton(
            key: const Key('confirm-open'),
            onPressed: () => Navigator.pop(context, 'open'),
            child: const Text('Open'),
          ),
        ],
      ),
    );
    if (choice == 'save' && !await saveToFile()) return;
    if (choice != 'save' && choice != 'open') return;
    PickedFile? file;
    await pick(() async {
      file = await widget.files.open();
      return file != null;
    }, what: 'Open');
    final f = file;
    if (f != null) act(() => be.openProjectFile(f.bytes, f.name));
  }

  /// Runs a picker step; a cancel or a failure becomes the message. Returns whether it went through.
  Future<bool> pick(
    Future<bool> Function() step, {
    void Function()? done,
    required String what,
  }) async {
    try {
      if (await step()) {
        if (done != null) act(done);
        return true;
      }
      act(() => be.showMessage('$what cancelled'));
    } catch (e) {
      act(() => be.showMessage('$what failed: $e'));
    }
    return false;
  }

  Future<void> confirmClearArrangement(BuildContext context) async {
    final ok = await showDialog<bool>(
      context: context,
      builder: (_) => AlertDialog(
        title: const Text('Clear the arrangement?'),
        content: const Text('Every clip is removed. Undo brings them back.'),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Cancel'),
          ),
          TextButton(
            key: const Key('confirm-clear-arrangement'),
            onPressed: () => Navigator.pop(context, true),
            child: const Text('Clear arrangement'),
          ),
        ],
      ),
    );
    if (ok == true) act(be.clearArrangement);
  }

  Future<void> confirmClearBank(BuildContext context) async {
    final ok = await showDialog<bool>(
      context: context,
      builder: (_) => AlertDialog(
        title: const Text('Clear the loop bank?'),
        content: const Text(
          'This also clears the arrangement (every saved loop and every clip). Undo brings them back.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Cancel'),
          ),
          TextButton(
            key: const Key('confirm-clear-bank'),
            onPressed: () => Navigator.pop(context, true),
            child: const Text('Clear bank'),
          ),
        ],
      ),
    );
    if (ok == true) act(be.clearBank);
  }

  Future<void> addStock(BuildContext context) async {
    final names = be.stockNames();
    final name = await showDialog<String>(
      context: context,
      builder: (_) => SimpleDialog(
        title: const Text('Stock sound'),
        children: [
          for (final n in names)
            SimpleDialogOption(
              key: Key('stock-$n'),
              onPressed: () => Navigator.pop(context, n),
              child: Text(n),
            ),
        ],
      ),
    );
    if (name != null) act(() => be.addStockPad(name));
  }

  void openSheet(int pad) {
    sheetPad = pad;
    sheetExpanded = false;
    refresh();
  }

  void closeSheet() => setState(() {
    sheetPad = null;
    detail = null;
  });

  @override
  Widget build(BuildContext context) {
    final size = MediaQuery.sizeOf(context);
    final landscape = size.width > size.height;
    // A window class, not a device check: 600 dp or more on the short side counts as a tablet or a large foldable (an assumption).
    final tablet = size.shortestSide >= 600;
    final n = snap.pads.length + (editPads ? 1 : 0);
    final perBank = tablet ? 32 : 16;
    final shown = n < perBank ? n : perBank;
    final columns = tablet
        ? (shown <= 16 ? 4 : 8)
        : (landscape ? (shown <= 8 ? 4 : 8) : (shown <= 8 ? 2 : 4));
    final pads = PadGrid(
      backend: be,
      snap: snap,
      columns: columns,
      perBank: perBank,
      editMode: editPads,
      selected: sheetPad,
      onOpen: openSheet,
      onAdd: () => act(() => be.addPad()),
      onAddStock: () => addStock(context),
      act: act,
    );
    final strip = LoopStrip(
      snap: snap,
      rowHeight: landscape && !tablet ? 26 : 34,
      onToggle: (p, s) => act(() => be.toggleStep(p, s)),
      onClone: (b) => act(() => be.cloneBar(b)),
      onPickBar: (b, extend) => act(() => be.pickBar(b, extend: extend)),
      onMoveSection: (by) => act(() => be.moveBarSection(by)),
      onSaveSection: () => act(() => be.saveBarSection()),
      onDeleteSection: () => act(() => be.deleteBarSection()),
      onClearSection: () => act(() => be.clearBarSection()),
      onPickSteps: (from, to) => act(() => be.pickSteps(from, to)),
      onSaveSteps: () => act(() => be.saveStepSection()),
    );
    final timeline = TimelinePage(
      blocks: blocks,
      onSelect: (id) => act(() => be.selectPass(id)),
      onMute: (id) => act(() => be.togglePassMuted(id)),
      onRemove: (id) => act(() => be.deletePass(id)),
    );
    final bank = BankPage(
      bank: saved,
      recording: snap.recording,
      onSave: () => act(() => be.saveLoop('')),
      onTap: (id) => act(() => be.clickSaved(id)),
      onArrange: (id) => act(() => be.arrangeSaved(id)),
      onDelete: (id) => act(() => be.deleteSaved(id)),
      onRename: (id, name) => act(() => be.typeValue('saved', name, pad: id)),
      onClear: () => confirmClearBank(context),
      onMove: (id, to) => act(() => be.moveSaved(id, to)),
    );
    final arrangement = ArrangementLane(
      clips: clips,
      arrangementPlays: snap.view == 'arrangement',
      info: arrInfo,
      onNudgeSteps: (i, by) => act(() => be.nudgeClipSteps(i, by)),
      onMoveClip: (i, at) => act(() => be.moveClipTo(i, at)),
      onDivision: (steps) => act(() => be.setArrangementDivision(steps)),
      onLoopPreview: be.arrangementLoopPreview,
      onSetLoop: (a, b) => act(() => be.setArrangementLoop(a, b)),
      onToggleLoop: () => act(be.toggleArrangementLoop),
      onClearLoop: () => act(be.clearArrangementLoop),
      onRemoveClip: (i) => act(() => be.removeClip(i)),
      onPlayArrangement: () => act(() => be.setView('arrangement')),
      onClear: () => confirmClearArrangement(context),
      playheadBeats: snap.view == 'arrangement' ? snap.playheadBeats : -1,
      onSeek: (beats, {toBar = false}) =>
          act(() => be.seekBeats(beats, toBar: toBar)),
    );
    final panel = LoopPanel(
      key: const Key('loop-panel'),
      strip: strip,
      bank: bank,
      both: tablet,
      horizontal: tablet && landscape,
    );
    final transport = TransportBar(
      be: be,
      snap: snap,
      act: act,
      onExport: exportToFile,
      onSave: saveToFile,
      onOpen: () => openFromFile(context),
      editPads: editPads,
      onEditPads: () => setState(() => editPads = !editPads),
      onPeople: () => setState(() => people = !people),
      locked: locked,
      onLock: (v) => setState(() => locked = v),
      vertical: landscape && !tablet,
    );
    final permanentPeople = tablet && landscape;
    final collaborators = CollaboratorsPanel(
      status: be.collabStatus(),
      onClose: permanentPeople ? null : () => setState(() => people = false),
    );

    final padRows = (shown / columns).ceil().clamp(1, 8);
    // Lanes sit at the top; pads stay at least 72 dp on the short side; the panel keeps enough height for the loop strip.
    Widget stacked(double height) {
      const minRow = 72.0;
      final minPads = 12 + padRows * (minRow + 8);
      final minPanel = (landscape && !tablet) ? 120.0 : 176.0;
      const wantLanes = kTimelineLaneH + kArrangementLaneH;
      // Keep the same three children on every pass so the loop panel's page (and other state) is not thrown away when
      // the keyboard or a first layout pass shrinks the height. Never give SizedBox a negative height.
      var h = height;
      if (!h.isFinite || h < 0) h = 0;
      var lanesH = wantLanes;
      var panelH = minPanel;
      var padsH = h - lanesH - panelH;
      if (padsH < minPads) {
        padsH = minPads;
        lanesH = (h - padsH - minPanel).clamp(0.0, wantLanes);
        panelH = h - lanesH - padsH;
        if (panelH < 80) {
          panelH = 80.0.clamp(0.0, h);
          lanesH = (h - minPads - panelH).clamp(0.0, wantLanes);
          padsH = h - lanesH - panelH;
        }
      }
      lanesH = lanesH.clamp(0.0, h);
      padsH = padsH.clamp(0.0, h);
      panelH = (h - lanesH - padsH).clamp(0.0, h);
      return Column(
        children: [
          SizedBox(
            height: lanesH,
            // The lanes have the room they need (the arrangement: its header, the loop range's line, the loop bar and clips), or,
            // on a short screen, scroll in their window: it opens on the arrangement (the timeline is one swipe up).
            child: SingleChildScrollView(
              key: const Key('lanes-scroll'),
              controller: _lanesScroll,
              child: Column(
                children: [
                  SizedBox(
                    height: math.max(
                      kTimelineLaneH,
                      lanesH * kTimelineLaneH / wantLanes,
                    ),
                    child: timeline,
                  ),
                  SizedBox(
                    height: math.max(
                      kArrangementLaneH,
                      lanesH * kArrangementLaneH / wantLanes,
                    ),
                    child: arrangement,
                  ),
                ],
              ),
            ),
          ),
          SizedBox(height: padsH, child: pads),
          SizedBox(height: panelH, child: panel),
        ],
      );
    }

    Widget body;
    if (landscape && !tablet) {
      body = Row(
        children: [
          transport,
          Expanded(
            child: LayoutBuilder(builder: (_, box) => stacked(box.maxHeight)),
          ),
        ],
      );
    } else {
      final main = LayoutBuilder(builder: (_, box) => stacked(box.maxHeight));
      body = Column(
        children: [
          transport,
          Expanded(
            child: permanentPeople
                ? Row(
                    children: [
                      Expanded(child: main),
                      SizedBox(width: 300, child: collaborators),
                    ],
                  )
                : main,
          ),
        ],
      );
    }

    final sheet = sheetPad == null
        ? null
        : PadSheet(
            key: ValueKey('sheet-$sheetPad'),
            be: be,
            pad: sheetPad!,
            detail: detail,
            act: act,
            onClose: closeSheet,
            onExport: (pad) => exportToFile(pad: pad),
            expanded: sheetExpanded,
            onExpand: () => setState(() => sheetExpanded = !sheetExpanded),
          );
    // Portrait phones: the slide-over dims and blocks the pads; landscape and tablets keep the pads live under it.
    final blocking = !landscape && !tablet;
    return Scaffold(
      body: SafeArea(
        child: Column(
          children: [
            Expanded(
              child: LayoutBuilder(
                builder: (context, box) {
                  return Stack(
                    children: [
                      Positioned.fill(child: body),
                      if (sheet != null)
                        if (!landscape && !tablet)
                          Positioned(
                            left: 0,
                            right: 0,
                            bottom: 0,
                            height:
                                box.maxHeight * (sheetExpanded ? 0.92 : 0.5),
                            child: sheet,
                          )
                        else
                          Positioned(
                            right: 0,
                            top: 0,
                            bottom: 0,
                            width: tablet ? 380 : box.maxWidth * 0.45,
                            child: sheet,
                          ),
                      if (people && !permanentPeople) ...[
                        if (blocking)
                          Positioned.fill(
                            child: ModalBarrier(
                              key: const Key('people-barrier'),
                              color: Colors.black54,
                              onDismiss: () => setState(() => people = false),
                            ),
                          ),
                        Positioned(
                          right: 0,
                          top: 0,
                          bottom: 0,
                          width:
                              box.maxWidth *
                              (blocking ? 0.85 : (tablet ? 0.4 : 0.4)),
                          child: collaborators,
                        ),
                      ],
                    ],
                  );
                },
              ),
            ),
            StatusLine(snap: snap, version: version, about: about),
          ],
        ),
      ),
    );
  }
}

/// The engine's message and the audio output, with the build's version small at the end (long-press it for About).
class StatusLine extends StatelessWidget {
  const StatusLine({
    super.key,
    required this.snap,
    this.version = '',
    this.about = '',
  });
  final Snapshot snap;
  final String version, about;

  @override
  Widget build(BuildContext context) {
    final ro = snap.readOnly.isEmpty ? '' : 'Read only: ${snap.readOnly}  ·  ';
    final text = snap.message.isEmpty
        ? '$ro${snap.audio}'
        : '$ro${snap.message}  ·  ${snap.audio}';
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 4),
      child: Row(
        children: [
          Expanded(
            child: Text(
              text,
              key: const Key('status'),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: const TextStyle(fontSize: 12, color: kTextDim),
            ),
          ),
          if (version.isNotEmpty)
            Tooltip(
              message: 'About: SongNotes drum machine $about',
              child: Padding(
                padding: const EdgeInsets.only(left: 12),
                child: Text(
                  version,
                  key: const Key('version'),
                  style: const TextStyle(fontSize: 11, color: kTextDim),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

/// Whether two snapshots draw the same (the generated `==` compares lists by identity).
bool sameSnapshot(Snapshot a, Snapshot b) =>
    a.bpm == b.bpm &&
    a.playing == b.playing &&
    a.armed == b.armed &&
    a.recording == b.recording &&
    a.playhead == b.playhead &&
    a.playheadBeats == b.playheadBeats &&
    a.steps == b.steps &&
    a.beats == b.beats &&
    a.subdivision == b.subdivision &&
    a.passes == b.passes &&
    a.stretching == b.stretching &&
    a.dirty == b.dirty &&
    a.message == b.message &&
    a.audio == b.audio &&
    a.view == b.view &&
    a.bars == b.bars &&
    a.resolution == b.resolution &&
    a.undoLabel == b.undoLabel &&
    a.latencyMs == b.latencyMs &&
    a.readOnly == b.readOnly &&
    a.maxPads == b.maxPads &&
    a.stripPass == b.stripPass &&
    a.sectionStart == b.sectionStart &&
    a.sectionBars == b.sectionBars &&
    a.stepSectionStart == b.stepSectionStart &&
    a.stepSectionSteps == b.stepSectionSteps &&
    a.stepSectionText == b.stepSectionText &&
    listEquals(a.pads, b.pads) &&
    listEquals(a.grid, b.grid);

/// Whether two pad details draw the same.
bool sameDetail(PadDetail? a, PadDetail? b) {
  if (a == null || b == null) return a == b;
  if (a.label != b.label ||
      a.gate != b.gate ||
      a.follows != b.follows ||
      a.hasSound != b.hasSound ||
      a.auditioning != b.auditioning)
    return false;
  if (!listEquals(a.peaks, b.peaks) || a.plugins.length != b.plugins.length)
    return false;
  for (var i = 0; i < a.plugins.length; i++) {
    final (p, q) = (a.plugins[i], b.plugins[i]);
    if (p.id != q.id ||
        p.bypass != q.bypass ||
        p.params.length != q.params.length)
      return false;
    for (var j = 0; j < p.params.length; j++) {
      final (x, y) = (p.params[j], q.params[j]);
      if (x.name != y.name ||
          x.number != y.number ||
          x.text != y.text ||
          x.on_ != y.on_ ||
          x.choice != y.choice)
        return false;
    }
  }
  return true;
}
