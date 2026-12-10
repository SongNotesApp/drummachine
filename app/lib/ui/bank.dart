import 'dart:math' as math;

import 'package:drummachine_app/theme/theme.dart';
import 'package:drummachine_app/ui/scroll.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/gestures.dart' show DragStartBehavior;
import 'package:drummachine_app/backend.dart';
import 'package:drummachine_app/ui/fields.dart';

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

/// The arrangement lane, at the top of the main layout (above the pads, the loop strip and the loop bank). A sideways drag moves a clip; a tap on one moves it a bar either way or removes it.
class ArrangementLane extends StatefulWidget {
  const ArrangementLane({
    super.key,
    required this.clips,
    required this.arrangementPlays,
    required this.onNudge,
    required this.onRemoveClip,
    required this.onPlayArrangement,
    required this.onClear,
    this.playheadBeats = -1,
    required this.onSeek,
  });
  final List<ClipInfo> clips;
  final bool arrangementPlays;
  final VoidCallback onPlayArrangement, onClear;
  final void Function(int index, int by) onNudge;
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

  @override
  void didUpdateWidget(covariant ArrangementLane old) {
    super.didUpdateWidget(old);
    if (widget.playheadBeats >= 0 &&
        widget.playheadBeats != old.playheadBeats) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _followPlayhead());
    }
  }

  void _followPlayhead() {
    if (!_scroll.hasClients) return;
    const perBar = 44.0;
    final x = (widget.playheadBeats / 4) * perBar;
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
          _header(clips, used),
          Expanded(
            child: LayoutBuilder(
              builder: (context, box) {
                const perBar = 44.0;
                final width = math.max(extent * perBar, box.maxWidth);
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
                    child: SizedBox(
                      width: width,
                      child: Stack(
                        clipBehavior: Clip.hardEdge,
                        children: [
                          Positioned.fill(
                            child: GestureDetector(
                              key: const Key('arrangement-ruler'),
                              behavior: HitTestBehavior.opaque,
                              onTapDown: (e) => seekAt(e.localPosition),
                              onHorizontalDragUpdate: (e) =>
                                  seekAt(e.localPosition),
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
                                            b % (extent > 64 ? 4 : 1) == 0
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
                                selected: _selected == c.index,
                                onTap: () =>
                                    setState(() => _selected = c.index),
                                onMove: (by) => widget.onNudge(c.index, by),
                                onPreview: (end) =>
                                    setState(() => _dragEnd = end),
                              ),
                            ),
                          if (widget.playheadBeats >= 0)
                            Positioned(
                              left: (widget.playheadBeats / 4) * perBar - 5,
                              top: 0,
                              bottom: 0,
                              width: 10,
                              child: GestureDetector(
                                key: const Key('arrangement-playhead'),
                                behavior: HitTestBehavior.translucent,
                                onHorizontalDragUpdate: (e) => widget.onSeek(
                                  widget.playheadBeats +
                                      (e.delta.dx / perBar) * 4,
                                ),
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
        ],
      ),
    );
  }

  Widget _header(List<ClipInfo> clips, int used) {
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
              label: 'A bar earlier',
              excludeSemantics: true,
              child: TextButton(
                key: const Key('clip-left'),
                style: style,
                onPressed: c.bar > 0 ? () => widget.onNudge(c.index, -1) : null,
                child: const Text('‹'),
              ),
            ),
            Semantics(
              button: true,
              label: 'A bar later',
              excludeSemantics: true,
              child: TextButton(
                key: const Key('clip-right'),
                style: style,
                onPressed: () => widget.onNudge(c.index, 1),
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
                  : 'Arrangement · $used bar${used == 1 ? '' : 's'}',
              overflow: TextOverflow.ellipsis,
              style: const TextStyle(fontSize: 12, color: kTextDim),
            ),
          ),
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
    required this.selected,
    required this.onTap,
    required this.onMove,
    required this.onPreview,
  });
  final ClipInfo clip;
  final double perBar;
  final bool selected;
  final VoidCallback onTap;
  final void Function(int bars) onMove;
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

  int get by {
    final to = ((widget.clip.bar * widget.perBar + dx) / widget.perBar).round();
    return (to < 0 ? 0 : to) - widget.clip.bar;
  }

  void _preview() {
    final end = widget.clip.bar + by + widget.clip.bars;
    widget.onPreview(end < 0 ? 0 : end);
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
            final move = by;
            widget.onPreview(null);
            setState(_reset);
            if (move != 0) widget.onMove(move);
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
              dragging ? 'bar ${c.bar + by + 1}' : c.name,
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
