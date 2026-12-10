import 'dart:math' as math;

import 'package:drummachine_app/theme/theme.dart';
import 'package:drummachine_app/ui/scroll.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/gestures.dart' show DragStartBehavior;
import 'package:drummachine_app/backend.dart';
import 'package:drummachine_app/ui/fields.dart';
import 'package:drummachine_app/ui/lane_math.dart';

/// The loop bank, a page under the pads. Save loop copies the loop strip into the bank. A tap on a saved loop loads it onto the
/// strip, or, while recording, puts it into the recording from the next bar (mixed with what plays). + lines it up at the end of
/// the arrangement (the lane itself sits at the top of the main layout, above the pads). Every change can be undone and is saved
/// with the project.
class BankPage extends StatelessWidget {
  const BankPage({
    super.key,
    required this.bank,
    required this.recording,
    required this.onSave,
    required this.onTap,
    required this.onArrange,
    required this.onDelete,
    required this.onRename,
    required this.onClear,
    required this.onMove,
  });
  final List<SavedInfo> bank;
  final bool recording;
  final VoidCallback onSave, onClear;
  final void Function(int id) onTap, onArrange, onDelete;
  final void Function(int id, String name) onRename;
  final void Function(int id, int to) onMove;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 4, 8, 0),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Wrap(
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              Text(
                recording
                    ? 'Loop bank · tap to put into the recording'
                    : 'Loop bank',
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(fontSize: 12, color: kTextDim),
              ),
              TextButton.icon(
                key: const Key('bank-save'),
                onPressed: onSave,
                icon: const Icon(Icons.save_alt, size: 16),
                label: const Text('Save loop'),
              ),
              TextButton.icon(
                key: const Key('bank-clear'),
                onPressed: onClear,
                icon: const Icon(Icons.clear_all, size: 16),
                label: const Text('Clear'),
              ),
            ],
          ),
          Expanded(
            flex: 3,
            child: bank.isEmpty
                ? const Center(
                    child: Text(
                      'Save the loop strip here, then tap a saved loop to load it or to put it into a recording',
                      textAlign: TextAlign.center,
                      style: TextStyle(fontSize: 12, color: kTextDim),
                    ),
                  )
                : ThemedScroll(
                    builder: (scroll) => ReorderableListView(
                      key: const Key('bank-list'),
                      scrollController: scroll,
                      buildDefaultDragHandles: true,
                      onReorder: (oldIndex, newIndex) {
                        if (newIndex > oldIndex) newIndex -= 1;
                        onMove(bank[oldIndex].id, newIndex);
                      },
                      children: [
                        for (final s in bank)
                          SizedBox(
                            key: ValueKey(s.id),
                            height: 36,
                            child: Row(
                              children: [
                                Expanded(
                                  child: InkWell(
                                    key: Key('saved-${s.id}'),
                                    onTap: () => onTap(s.id),
                                    child: Container(
                                      alignment: Alignment.centerLeft,
                                      padding: const EdgeInsets.symmetric(
                                        horizontal: 8,
                                      ),
                                      margin: const EdgeInsets.symmetric(
                                        vertical: 2,
                                      ),
                                      decoration: BoxDecoration(
                                        color: recording
                                            ? kRecSurface
                                            : kSurface,
                                        borderRadius: BorderRadius.circular(6),
                                      ),
                                      child: Tooltip(
                                        message: s.name,
                                        child: Text(
                                          '${s.name} · ${s.length}',
                                          overflow: TextOverflow.ellipsis,
                                          style: const TextStyle(fontSize: 13),
                                        ),
                                      ),
                                    ),
                                  ),
                                ),
                                IconButton(
                                  key: Key('saved-rename-${s.id}'),
                                  tooltip: 'Rename',
                                  onPressed: () async {
                                    final t = await askValue(
                                      context,
                                      key: 'saved-name',
                                      title: 'Loop name',
                                      initial: s.name,
                                      helper: '1 to 32 characters',
                                      text: true,
                                    );
                                    if (t != null) onRename(s.id, t);
                                  },
                                  icon: const Icon(
                                    Icons.edit_outlined,
                                    size: 20,
                                  ),
                                ),
                                IconButton(
                                  key: Key('saved-arrange-${s.id}'),
                                  tooltip: 'Add to the end of the arrangement',
                                  onPressed: () => onArrange(s.id),
                                  icon: const Icon(
                                    Icons.playlist_add,
                                    size: 20,
                                  ),
                                ),
                                IconButton(
                                  key: Key('saved-delete-${s.id}'),
                                  tooltip: 'Remove from the bank (Undo brings it back)',
                                  onPressed: () => onDelete(s.id),
                                  icon: const Icon(
                                    Icons.delete_outline,
                                    size: 20,
                                  ),
                                ),
                              ],
                            ),
                          ),
                      ],
                    ),
                  ),
          ),
        ],
      ),
    );
  }
}

/// The arrangement lane, at the top of the main layout (above the pads, the loop strip and the loop bank). A sideways drag moves a clip, snapped to the Steps per bar choice (whole bars, down to 1/64 and triplets); a tap on one moves it a step either way or removes it. Two fingers zoom the lane (see [kPinchZoomsIn]).
class ArrangementLane extends StatefulWidget {
  const ArrangementLane({
    super.key,
    required this.clips,
    required this.arrangementPlays,
    required this.info,
    required this.onNudgeSteps,
    required this.onMoveClip,
    required this.onDivision,
    required this.onLoopPreview,
    required this.onSetLoop,
    required this.onToggleLoop,
    required this.onClearLoop,
    required this.onRemoveClip,
    required this.onPlayArrangement,
    required this.onClear,
    this.playheadBeats = -1,
    required this.onSeek,
  });
  final List<ClipInfo> clips;
  final bool arrangementPlays;
  final VoidCallback onPlayArrangement, onClear;

  /// The division clips snap to, the choices, and the arrangement's exact length as words.
  final ArrangementInfo info;

  /// A clip moved by [steps] of the division (the ‹ and › buttons).
  final void Function(int index, int steps) onNudgeSteps;

  /// A dragged clip dropped at [ticks] from the start (3840 a bar); the engine snaps it to the division.
  final void Function(int index, int ticks) onMoveClip;

  /// A new Steps per bar (1 is whole bars).
  final void Function(int steps) onDivision;

  /// What a range dragged from one tick to another would be (snapped, worded like the desktop); changes nothing.
  final LoopRangeInfo Function(int start, int end) onLoopPreview;

  /// A dragged loop range, in ticks from the start (any order); the engine snaps it to the division and turns looping on.
  final void Function(int start, int end) onSetLoop;

  /// Turns looping on or off, keeping the range (with none set, makes one four bars long).
  final VoidCallback onToggleLoop;

  /// Takes the loop range away.
  final VoidCallback onClearLoop;
  final void Function(int index) onRemoveClip;

  /// Beats from the start of the arrangement; -1 hides the playhead.
  final double playheadBeats;
  final void Function(double beats, {bool toBar}) onSeek;

  @override
  State<ArrangementLane> createState() => _ArrangementLaneState();
}

class _ArrangementLaneState extends State<ArrangementLane> {
  /// How far a drag would extend the lane (the landing bar plus the clip's length); null when no drag is in progress.
  int? _dragEnd;
  int? _selected;
  final _scroll = ScrollController();

  /// The loop range being dragged: its fixed end and the end under the finger (raw ticks), and what the engine says that makes.
  _LoopDrag? _loop;

  /// Where the finger took hold of an edge handle (window x) and the edge it holds (ticks); the build is redone as the edge moves.
  double _handleDown = 0, _handleEdge = 0;

  /// 1 is 44 px a bar; two fingers change it (interface state, not saved).
  double _zoom = 1;
  static const _basePerBar = 44.0;
  double get _perBar => _basePerBar * _zoom;

  // two-finger zoom: raw pointers, so one finger still scrolls, drags and taps as before
  final Map<int, Offset> _fingers = {};
  bool _pinching = false;
  double _scrubFrom = 0, _scrubDx = 0;
  double _pinchDist0 = 1, _pinchZoom0 = 1, _pinchContent0 = 0;

  Offset get _focal {
    final p = _fingers.values.toList();
    return (p[0] + p[1]) / 2;
  }

  double get _spread {
    final p = _fingers.values.toList();
    return math.max((p[0] - p[1]).distance, 1);
  }

  void _fingerDown(PointerDownEvent e) {
    _fingers[e.pointer] = e.localPosition;
    if (_fingers.length == 2) {
      _pinchDist0 = _spread;
      _pinchZoom0 = _zoom;
      // the place under the fingers, in zoom-1 pixels, so it can be kept under them as the zoom changes
      _pinchContent0 =
          ((_scroll.hasClients ? _scroll.offset : 0) + _focal.dx) / _zoom;
      // a second finger is a zoom: a loop range being dragged by the first is let go of, not set
      setState(() {
        _pinching = true;
        _loop = null;
      });
    }
  }

  void _fingerMove(PointerMoveEvent e) {
    if (!_fingers.containsKey(e.pointer)) return;
    _fingers[e.pointer] = e.localPosition;
    if (!_pinching || _fingers.length != 2) return;
    final zoom = clampLaneZoom(
      _pinchZoom0 * laneZoomFactor(_spread / _pinchDist0),
    );
    final want = _pinchContent0 * zoom - _focal.dx;
    setState(() => _zoom = zoom);
    // the lane is wider after this frame: scroll then, so the focal point stays put
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!_scroll.hasClients) return;
      _scroll.jumpTo(want.clamp(0.0, _scroll.position.maxScrollExtent));
    });
  }

  void _fingerUp(PointerEvent e) {
    _fingers.remove(e.pointer);
    if (_fingers.length < 2 && _pinching) setState(() => _pinching = false);
  }

  @override
  void didUpdateWidget(covariant ArrangementLane old) {
    super.didUpdateWidget(old);
    if (widget.playheadBeats >= 0 &&
        widget.playheadBeats != old.playheadBeats &&
        !_pinching) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _followPlayhead());
    }
  }

  /// A loop drag begins: [fixed] stays put and [moving] follows the finger (both raw ticks, from the lane's start).
  void _loopStart(double fixed, double moving) {
    if (_pinching) return;
    setState(
      () => _loop = _LoopDrag(
        fixed,
        moving,
        widget.onLoopPreview(fixed.round(), moving.round()),
      ),
    );
  }

  void _loopMove(double moving) {
    final d = _loop;
    if (d == null || _pinching) return;
    if (moving == d.moving) return;
    setState(
      () => _loop = _LoopDrag(
        d.fixed,
        moving,
        widget.onLoopPreview(d.fixed.round(), moving.round()),
      ),
    );
  }

  void _loopEnd() {
    final d = _loop;
    if (d == null) return;
    setState(() => _loop = null);
    if ((d.moving - d.fixed).abs() < 1) return;
    widget.onSetLoop(d.fixed.round(), d.moving.round());
  }

  void _loopCancel() {
    if (_loop != null) setState(() => _loop = null);
  }

  void _followPlayhead() {
    if (!_scroll.hasClients) return;
    final x = (widget.playheadBeats / 4) * _perBar;
    final pos = _scroll.position;
    final left = pos.pixels;
    final right = left + pos.viewportDimension;
    const margin = 24.0;
    if (x >= left + margin && x <= right - margin) return;
    final target = (x - pos.viewportDimension * 0.35).clamp(
      0.0,
      pos.maxScrollExtent,
    );
    _scroll.jumpTo(target);
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final clips = widget.clips;
    final used = clips.fold<int>(0, (m, c) {
      final end = (c.at + c.len).ceil();
      return end > m ? end : m;
    });
    final extent = math.max(used, _dragEnd ?? 0) + 16;
    return Padding(
      key: const Key('arrangement-lane'),
      padding: const EdgeInsets.fromLTRB(8, 0, 8, 0),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          _header(clips),
          Expanded(
            child: Stack(
              fit: StackFit.expand,
              children: [
                Listener(
                  behavior: HitTestBehavior.translucent,
                  onPointerDown: _fingerDown,
                  onPointerMove: _fingerMove,
                  onPointerUp: _fingerUp,
                  onPointerCancel: _fingerUp,
                  child: LayoutBuilder(
                    builder: (context, box) {
                      final perBar = _perBar;
                      final width = math.max(extent * perBar, box.maxWidth);
                      final labelEvery = math.max(
                        extent > 64 ? 4 : 1,
                        perBar >= 28 ? 1 : (perBar >= 14 ? 2 : 4),
                      );
                      void seekAt(Offset local, {bool toBar = false}) {
                        widget.onSeek((local.dx / perBar) * 4, toBar: toBar);
                      }

                      return ThemedScroll(
                        controller: _scroll,
                        axis: Axis.horizontal,
                        builder: (c) => SingleChildScrollView(
                          key: const Key('arrangement-scroll'),
                          controller: c,
                          scrollDirection: Axis.horizontal,
                          physics: _pinching
                              ? const NeverScrollableScrollPhysics()
                              : null,
                          child: SizedBox(
                            width: width,
                            child: Stack(
                              clipBehavior: Clip.hardEdge,
                              children: [
                                Positioned.fill(
                                  child: IgnorePointer(
                                    child: CustomPaint(
                                      key: const Key('arrangement-grid'),
                                      painter: _GridPainter(
                                        perBar: perBar,
                                        division: widget.info.division,
                                        bars: extent,
                                      ),
                                    ),
                                  ),
                                ),
                                ..._loopBand(perBar),
                                Positioned.fill(
                                  child: GestureDetector(
                                    key: const Key('arrangement-ruler'),
                                    behavior: HitTestBehavior.opaque,
                                    // a tap seeks; a drag over empty lane scrolls it (scrub with the playhead's handle)
                                    onTapDown: (e) => seekAt(e.localPosition),
                                    child: Align(
                                      alignment: Alignment.topLeft,
                                      child: SizedBox(
                                        height: 16,
                                        width: width,
                                        child: Row(
                                          children: [
                                            for (var b = 0; b < extent; b++)
                                              SizedBox(
                                                width: perBar,
                                                child: Text(
                                                  b % labelEvery == 0
                                                      ? '${b + 1}'
                                                      : '',
                                                  style: const TextStyle(
                                                    fontSize: 10,
                                                    color: kTextDim,
                                                  ),
                                                ),
                                              ),
                                          ],
                                        ),
                                      ),
                                    ),
                                  ),
                                ),
                                ..._loopHandles(perBar),
                                for (final c in clips)
                                  Positioned(
                                    left: c.at * perBar,
                                    width: math.max(c.len * perBar - 3, 4),
                                    top: kLoopRowHeight,
                                    bottom: 0,
                                    child: _Clip(
                                      clip: c,
                                      perBar: perBar,
                                      division: widget.info.division,
                                      selected: _selected == c.index,
                                      onTap: () =>
                                          setState(() => _selected = c.index),
                                      onMove: (ticks) =>
                                          widget.onMoveClip(c.index, ticks),
                                      onPreview: (end) =>
                                          setState(() => _dragEnd = end),
                                    ),
                                  ),
                                if (widget.playheadBeats >= 0)
                                  Positioned(
                                    left:
                                        (widget.playheadBeats / 4) * perBar -
                                        11,
                                    top: kLoopRowHeight,
                                    bottom: 0,
                                    width: 22,
                                    child: GestureDetector(
                                      key: const Key('arrangement-playhead'),
                                      behavior: HitTestBehavior.translucent,
                                      onHorizontalDragStart: (_) {
                                        _scrubFrom = widget.playheadBeats;
                                        _scrubDx = 0;
                                      },
                                      // from where the drag began, so small moves add up (the playhead snaps to beats or steps)
                                      onHorizontalDragUpdate: (e) {
                                        _scrubDx += e.delta.dx;
                                        widget.onSeek(
                                          _scrubFrom + (_scrubDx / perBar) * 4,
                                        );
                                      },
                                      child: Align(
                                        alignment: Alignment.center,
                                        child: Container(
                                          width: 2,
                                          color: kJade,
                                        ),
                                      ),
                                    ),
                                  ),
                              ],
                            ),
                          ),
                        ),
                      );
                    },
                  ),
                ),
                _loopLabel(),
              ],
            ),
          ),
        ],
      ),
    );
  }

  /// The loop range as shown: the one being dragged, else the arrangement's own (null when there is none).
  LoopRangeInfo? get _shownLoop {
    final live = _loop?.preview;
    if (live != null) return live;
    final r = widget.info.loopRange;
    return r.set_ ? r : null;
  }

  /// The band behind the bar numbers over the loop range (bright while looping, dim when off).
  List<Widget> _loopBand(double perBar) {
    final r = _shownLoop;
    if (r == null) return const [];
    final on = _loop != null || r.on_;
    final left = r.start / kBarTicks * perBar;
    final width = math.max((r.end - r.start) / kBarTicks * perBar, 2.0);
    final edge = on ? kJade : kTextDim;
    Widget grip(String name, double x) => Positioned(
      key: Key(name),
      left: x - 4,
      width: 8,
      top: 3,
      height: kLoopRowHeight - 6,
      child: IgnorePointer(
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: edge,
            borderRadius: BorderRadius.circular(4),
          ),
        ),
      ),
    );
    return [
      Positioned(
        key: const Key('loop-band-box'),
        left: left,
        width: width,
        top: 0,
        height: kLoopRowHeight,
        child: IgnorePointer(
          child: DecoratedBox(
            key: const Key('loop-band'),
            decoration: BoxDecoration(
              color: edge.withValues(alpha: on ? 0.35 : 0.18),
            ),
          ),
        ),
      ),
      grip('loop-grip-start', left),
      grip('loop-grip-end', left + width),
    ];
  }

  /// The loop bar's touch layer and the two edge handles. A drag on the bar draws a new range; a drag on a handle moves that edge
  /// (past the other, it swaps). Each handle sits outside its edge, [kLoopGrab] dp wide however far the lane is zoomed, so the two
  /// never overlap. Clips, the playhead handle and the scroll are below the bar, so one finger on the bar only ever draws.
  List<Widget> _loopHandles(double perBar) {
    final r = _shownLoop;
    final bar = Positioned(
      key: const Key('loop-bar-box'),
      left: 0,
      right: 0,
      top: 0,
      height: kLoopRowHeight,
      child: GestureDetector(
        key: const Key('loop-bar'),
        behavior: HitTestBehavior.translucent,
        dragStartBehavior: DragStartBehavior.down,
        onHorizontalDragStart: (e) {
          final at = ticksAtX(e.localPosition.dx, perBar);
          _loopStart(at, at);
        },
        onHorizontalDragUpdate: (e) =>
            _loopMove(ticksAtX(e.localPosition.dx, perBar)),
        onHorizontalDragEnd: (_) => _loopEnd(),
        onHorizontalDragCancel: _loopCancel,
      ),
    );
    if (r == null) return [bar];
    final startPx = r.start / kBarTicks * perBar;
    final endPx = math.max(r.end / kBarTicks * perBar, startPx + 2);
    final zones = loopHandleZones(startPx, endPx);
    Widget handle(String name, (double, double) zone, bool isStart) {
      final edge = isStart ? r.start : r.end;
      final other = isStart ? r.end : r.start;
      return Positioned(
        key: Key('$name-box'),
        left: zone.$1,
        width: math.max(zone.$2 - zone.$1, 1),
        top: 0,
        height: kLoopRowHeight,
        child: GestureDetector(
          key: Key(name),
          behavior: HitTestBehavior.opaque,
          dragStartBehavior: DragStartBehavior.down,
          onHorizontalDragStart: (e) {
            _handleDown = e.globalPosition.dx;
            _handleEdge = edge.toDouble();
            _loopStart(other.toDouble(), _handleEdge);
          },
          // from where the finger took hold, so the edge keeps its distance from the finger instead of jumping to it
          onHorizontalDragUpdate: (e) => _loopMove(
            _handleEdge +
                (e.globalPosition.dx - _handleDown) / perBar * kBarTicks,
          ),
          onHorizontalDragEnd: (_) => _loopEnd(),
          onHorizontalDragCancel: _loopCancel,
        ),
      );
    }

    return [
      bar,
      handle('loop-handle-start', zones.$1, true),
      handle('loop-handle-end', zones.$2, false),
    ];
  }

  /// The loop range's words ("Loop bar 2 to bar 2 + 1/12", the same the desktop says), over the loop bar at the right of the view, so
  /// they cost no height and stay in sight however the lane is scrolled or zoomed.
  Widget _loopLabel() {
    final r = widget.info.loopRange;
    final live = _loop?.preview;
    final words = live?.label ?? (r.set_ ? r.label : '');
    if (words.isEmpty) return const SizedBox.shrink();
    final on = live != null || r.on_;
    return Positioned(
      right: 6,
      top: 2,
      height: kLoopRowHeight - 4,
      child: IgnorePointer(
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 6),
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: kPanel.withValues(alpha: 0.85),
            borderRadius: BorderRadius.circular(4),
          ),
          child: Text(
            on ? words : '$words \u00b7 off',
            key: const Key('arrangement-loop-label'),
            style: TextStyle(fontSize: 11, color: on ? kJade : kTextDim),
          ),
        ),
      ),
    );
  }

  /// The Loop switch (looping on or off, the range kept; with none set it makes one four bars long) and, with a range set, its clear.
  Widget _loopButtons(ButtonStyle style) {
    final r = widget.info.loopRange;
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Semantics(
          button: true,
          toggled: r.on_,
          label: 'Loop the range',
          excludeSemantics: true,
          child: IconButton(
            key: const Key('arrangement-loop-toggle'),
            tooltip: r.set_ ? 'Loop on or off (the range stays)' : 'Loop four bars from the playhead (or drag on the bar over the clips)',
            visualDensity: VisualDensity.compact,
            padding: EdgeInsets.zero,
            constraints: const BoxConstraints.tightFor(width: 32, height: 20),
            iconSize: 18,
            color: r.on_ ? kJade : kTextDim,
            onPressed: widget.onToggleLoop,
            icon: const Icon(Icons.repeat),
          ),
        ),
        if (r.set_)
          Semantics(
            button: true,
            label: 'Clear the loop range',
            excludeSemantics: true,
            child: IconButton(
              key: const Key('arrangement-loop-clear'),
              tooltip: 'Clear the loop range',
              visualDensity: VisualDensity.compact,
              padding: EdgeInsets.zero,
              constraints: const BoxConstraints.tightFor(width: 28, height: 20),
              iconSize: 16,
              color: kTextDim,
              onPressed: widget.onClearLoop,
              icon: const Icon(Icons.close),
            ),
          ),
      ],
    );
  }

  /// Steps per bar: what a dragged or nudged clip snaps to (Bar, 1/4 ... 1/64, and the triplets).
  Widget _divisionMenu() {
    final now = widget.info.division;
    String short(DivisionInfo d) => d.label.split(' \u00b7 ').first;
    final current = widget.info.divisions.where((d) => d.steps == now);
    return PopupMenuButton<int>(
      key: const Key('arrangement-division'),
      tooltip: 'Steps per bar: what clips snap to',
      initialValue: now,
      onSelected: widget.onDivision,
      itemBuilder: (_) => [
        for (final d in widget.info.divisions)
          PopupMenuItem(
            key: Key('arrangement-division-${d.steps}'),
            value: d.steps,
            child: Text(d.label),
          ),
      ],
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 5),
        child: Text(
          'Grid ${current.isEmpty ? '' : short(current.first)} \u25be',
          style: const TextStyle(fontSize: 13),
        ),
      ),
    );
  }

  Widget _header(List<ClipInfo> clips) {
    final style = TextButton.styleFrom(
      visualDensity: VisualDensity.compact,
      tapTargetSize: MaterialTapTargetSize.shrinkWrap,
    );
    ClipInfo? picked;
    for (final c in clips) {
      if (c.index == _selected) picked = c;
    }
    if (picked != null) {
      final c = picked;
      return SizedBox(
        height: 20,
        child: Row(
          children: [
            Expanded(
              child: Text(
                'Clip ${c.index + 1} · ${c.name}',
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(fontSize: 12, color: kTextDim),
              ),
            ),
            Semantics(
              button: true,
              label: 'One step earlier',
              excludeSemantics: true,
              child: TextButton(
                key: const Key('clip-left'),
                style: style,
                onPressed: c.at > 0
                    ? () => widget.onNudgeSteps(c.index, -1)
                    : null,
                child: const Text('‹'),
              ),
            ),
            Semantics(
              button: true,
              label: 'One step later',
              excludeSemantics: true,
              child: TextButton(
                key: const Key('clip-right'),
                style: style,
                onPressed: () => widget.onNudgeSteps(c.index, 1),
                child: const Text('›'),
              ),
            ),
            Semantics(
              button: true,
              label: 'Delete',
              excludeSemantics: true,
              child: TextButton(
                key: const Key('clip-remove'),
                style: style,
                onPressed: () {
                  final i = c.index;
                  setState(() => _selected = null);
                  widget.onRemoveClip(i);
                },
                child: const Text('Delete'),
              ),
            ),
            TextButton(
              key: const Key('clip-done'),
              style: style,
              onPressed: () => setState(() => _selected = null),
              child: const Text('Done'),
            ),
          ],
        ),
      );
    }
    return SizedBox(
      height: 20,
      child: Row(
        children: [
          Expanded(
            child: Text(
              clips.isEmpty
                  ? 'Arrangement: empty'
                  : 'Arrangement · ${widget.info.length}',
              overflow: TextOverflow.ellipsis,
              style: const TextStyle(fontSize: 12, color: kTextDim),
            ),
          ),
          _divisionMenu(),
          _loopButtons(style),
          IconButton(
            key: const Key('play-arrangement'),
            tooltip: 'Play the arrangement',
            visualDensity: VisualDensity.compact,
            padding: EdgeInsets.zero,
            constraints: const BoxConstraints.tightFor(width: 34, height: 20),
            iconSize: 18,
            color: widget.arrangementPlays ? kJade : null,
            onPressed: clips.isEmpty ? null : widget.onPlayArrangement,
            icon: Icon(
              widget.arrangementPlays ? Icons.check : Icons.queue_music,
            ),
          ),
          TextButton(
            key: const Key('arrangement-clear'),
            style: style.merge(
              TextButton.styleFrom(
                padding: const EdgeInsets.symmetric(horizontal: 6),
                minimumSize: const Size(40, 20),
              ),
            ),
            onPressed: clips.isEmpty ? null : widget.onClear,
            child: const Text('Clear'),
          ),
        ],
      ),
    );
  }
}

String clipTooltip(ClipInfo c) {
  final start = c.at == c.bar
      ? 'bar ${c.bar + 1}'
      : 'bar ${c.bar + 1} + ${((c.at - c.bar) * 4).toStringAsFixed(2)} beats';
  return '${c.name}, ${c.length}, starts at $start';
}

/// One clip on the arrangement lane: a tap opens its actions, a sideways drag moves it (it follows the finger, shows the bar it
/// will land on, and moves once on release: one Undo). Dragging past the end grows the lane so a full song can be laid out.
class _Clip extends StatefulWidget {
  const _Clip({
    required this.clip,
    required this.perBar,
    required this.division,
    required this.selected,
    required this.onTap,
    required this.onMove,
    required this.onPreview,
  });
  final ClipInfo clip;
  final double perBar;

  /// Steps per bar a drop snaps to (1 is whole bars).
  final int division;
  final bool selected;
  final VoidCallback onTap;

  /// Where the drag ended, in ticks from the start, snapped to the division.
  final void Function(int ticks) onMove;
  final void Function(int? endBar) onPreview;
  @override
  State<_Clip> createState() => _ClipState();
}

class _ClipState extends State<_Clip> {
  double dx = 0;
  bool dragging = false;

  void _reset() {
    dx = 0;
    dragging = false;
  }

  int get _startTicks => (widget.clip.at * kBarTicks).round();
  int get _lenTicks => math.max((widget.clip.len * kBarTicks).round(), 1);

  /// Where the clip would start if let go now, in ticks, snapped to the division and never before the start.
  int get toTicks => snapClipTicks(
    _startTicks + dx / widget.perBar * kBarTicks,
    widget.division,
  );

  void _preview() {
    widget.onPreview(((toTicks + _lenTicks) / kBarTicks).ceil());
  }

  @override
  Widget build(BuildContext context) {
    final c = widget.clip;
    return Transform.translate(
      offset: Offset(dx, 0),
      child: Tooltip(
        message: clipTooltip(c),
        triggerMode: TooltipTriggerMode.longPress,
        child: GestureDetector(
          key: Key('clip-${c.index}'),
          dragStartBehavior: DragStartBehavior.start,
          onTap: widget.onTap,
          onHorizontalDragStart: (_) => setState(() {
            dragging = true;
            _preview();
          }),
          onHorizontalDragUpdate: (e) => setState(() {
            dx += e.delta.dx;
            _preview();
          }),
          onHorizontalDragCancel: () {
            widget.onPreview(null);
            setState(_reset);
          },
          onHorizontalDragEnd: (_) {
            final to = toTicks;
            widget.onPreview(null);
            setState(_reset);
            if (to != _startTicks) widget.onMove(to);
          },
          child: Container(
            padding: const EdgeInsets.all(4),
            decoration: BoxDecoration(
              color: kClip,
              borderRadius: BorderRadius.circular(6),
              border: Border.all(
                color: (dragging || widget.selected) ? kJade : kLine,
                width: (dragging || widget.selected) ? 2 : 1,
              ),
            ),
            child: Text(
              dragging ? positionText(toTicks) : c.name,
              key: dragging ? const Key('clip-drag-target') : null,
              overflow: TextOverflow.ellipsis,
              style: const TextStyle(fontSize: 11),
            ),
          ),
        ),
      ),
    );
  }
}

/// A loop range being dragged out: [fixed] stays put and [moving] follows the finger (raw ticks, from the start); [preview] is what
/// the engine would make of them (snapped, worded).
class _LoopDrag {
  const _LoopDrag(this.fixed, this.moving, this.preview);
  final double fixed, moving;
  final LoopRangeInfo preview;
}

/// The bar lines and, when a bar is split finer than whole bars and the steps are wide enough to tell apart, the steps of the
/// division, under the clips (so a 1/64 clip can be seen to sit on its step when zoomed in).
class _GridPainter extends CustomPainter {
  const _GridPainter({
    required this.perBar,
    required this.division,
    required this.bars,
  });
  final double perBar;
  final int division;
  final int bars;

  @override
  void paint(Canvas canvas, Size size) {
    final bar = Paint()
      ..color = kLine
      ..strokeWidth = 1;
    final step = Paint()
      ..color = kLine.withValues(alpha: 0.4)
      ..strokeWidth = 1;
    final stepPx = perBar / math.max(division, 1);
    final fine = division > 1 && stepPx >= 6 && bars * division <= 20000;
    for (var b = 0; b <= bars; b++) {
      final x = b * perBar;
      canvas.drawLine(Offset(x, 16), Offset(x, size.height), bar);
      if (fine && b < bars) {
        for (var k = 1; k < division; k++) {
          final sx = x + k * stepPx;
          canvas.drawLine(Offset(sx, 16), Offset(sx, size.height), step);
        }
      }
    }
  }

  @override
  bool shouldRepaint(_GridPainter old) =>
      old.perBar != perBar || old.division != division || old.bars != bars;
}
