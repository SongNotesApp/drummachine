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
      setState(() => _pinching = true);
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
            child: Listener(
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
                            for (final c in clips)
                              Positioned(
                                left: c.at * perBar,
                                width: math.max(c.len * perBar - 3, 4),
                                top: 0,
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
                                left: (widget.playheadBeats / 4) * perBar - 11,
                                top: 0,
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
                                    child: Container(width: 2, color: kJade),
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
          ),
        ],
      ),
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
        padding: const EdgeInsets.symmetric(horizontal: 8),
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
          TextButton.icon(
            key: const Key('play-arrangement'),
            style: style,
            onPressed: clips.isEmpty ? null : widget.onPlayArrangement,
            icon: Icon(
              widget.arrangementPlays ? Icons.check : Icons.queue_music,
              size: 16,
            ),
            label: const Text('Plays'),
          ),
          TextButton(
            key: const Key('arrangement-clear'),
            style: style,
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
