import 'package:drummachine_app/theme/theme.dart';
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
  });
  final List<SavedInfo> bank;
  final bool recording;
  final VoidCallback onSave;
  final void Function(int id) onTap, onArrange, onDelete;
  final void Function(int id, String name) onRename;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 4, 8, 0),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Row(children: [
          Expanded(child: Text(recording ? 'Loop bank · tap to put into the recording' : 'Loop bank', overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 12, color: kTextDim))),
          TextButton.icon(key: const Key('bank-save'), onPressed: onSave, icon: const Icon(Icons.save_alt, size: 16), label: const Text('Save loop')),
        ]),
        Expanded(
          flex: 3,
          child: bank.isEmpty
              ? const Center(child: Text('Save the loop strip here, then tap a saved loop to load it or to put it into a recording', textAlign: TextAlign.center, style: TextStyle(fontSize: 12, color: kTextDim)))
              : ListView(children: [
                  for (final s in bank)
                    SizedBox(
                      height: 36,
                      child: Row(children: [
                        Expanded(
                          child: InkWell(
                            key: Key('saved-${s.id}'),
                            onTap: () => onTap(s.id),
                            child: Container(
                              alignment: Alignment.centerLeft,
                              padding: const EdgeInsets.symmetric(horizontal: 8),
                              margin: const EdgeInsets.symmetric(vertical: 2),
                              decoration: BoxDecoration(color: recording ? kRecSurface : kSurface, borderRadius: BorderRadius.circular(6)),
                              child: Text('${s.name} · ${s.bars} bar${s.bars == 1 ? '' : 's'}', overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 13)),
                            ),
                          ),
                        ),
                        IconButton(
                          key: Key('saved-rename-${s.id}'),
                          tooltip: 'Rename',
                          onPressed: () async {
                            final t = await askValue(context, key: 'saved-name', title: 'Loop name', initial: s.name, helper: '1 to 32 characters', text: true);
                            if (t != null) onRename(s.id, t);
                          },
                          icon: const Icon(Icons.edit_outlined, size: 20),
                        ),
                        IconButton(key: Key('saved-arrange-${s.id}'), tooltip: 'Add to the end of the arrangement', onPressed: () => onArrange(s.id), icon: const Icon(Icons.playlist_add, size: 20)),
                        IconButton(key: Key('saved-delete-${s.id}'), tooltip: 'Remove from the bank (Undo brings it back)', onPressed: () => onDelete(s.id), icon: const Icon(Icons.delete_outline, size: 20)),
                      ]),
                    ),
                ]),
        ),
      ]),
    );
  }
}

/// The arrangement lane, at the top of the main layout (above the pads, the loop strip and the loop bank). A sideways drag moves a clip; a tap on one moves it a bar either way or removes it.
class ArrangementLane extends StatelessWidget {
  const ArrangementLane({
    super.key,
    required this.clips,
    required this.arrangementPlays,
    required this.onNudge,
    required this.onRemoveClip,
    required this.onPlayArrangement,
  });
  final List<ClipInfo> clips;
  final bool arrangementPlays;
  final VoidCallback onPlayArrangement;
  final void Function(int index, int by) onNudge;
  final void Function(int index) onRemoveClip;

  @override
  Widget build(BuildContext context) {
    final used = clips.fold<int>(0, (m, c) => c.bar + c.bars > m ? c.bar + c.bars : m);
    return Padding(
      key: const Key('arrangement-lane'),
      padding: const EdgeInsets.fromLTRB(8, 0, 8, 0),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        SizedBox(
          height: 20,
          child: Row(children: [
          Expanded(child: Text(clips.isEmpty ? 'Arrangement: empty' : 'Arrangement · $used bar${used == 1 ? '' : 's'}', overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 12, color: kTextDim))),
          TextButton.icon(
            key: const Key('play-arrangement'),
            style: TextButton.styleFrom(visualDensity: VisualDensity.compact, tapTargetSize: MaterialTapTargetSize.shrinkWrap),
            onPressed: clips.isEmpty ? null : onPlayArrangement,
            icon: Icon(arrangementPlays ? Icons.check : Icons.queue_music, size: 16),
            label: const Text('Plays'),
          ),
        ]),
        ),
        Expanded(
          child: LayoutBuilder(builder: (context, box) {
            const perBar = 44.0;
            final width = (used + 2) * perBar;
            return SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: SizedBox(
                width: width < box.maxWidth ? box.maxWidth : width,
                child: Stack(children: [
                  for (final c in clips)
                    Positioned(
                      left: c.bar * perBar,
                      width: c.bars * perBar - 3,
                      top: 2,
                      bottom: 2,
                      child: _Clip(clip: c, perBar: perBar, onTap: () => _clipActions(context, c), onMove: (by) => onNudge(c.index, by)),
                    ),
                ]),
              ),
            );
          }),
        ),
      ]),
    );
  }

  Future<void> _clipActions(BuildContext context, ClipInfo c) async {
    final v = await showModalBottomSheet<String>(
      context: context,
      builder: (_) => SafeArea(
        child: Column(mainAxisSize: MainAxisSize.min, children: [
          ListTile(title: Text('Clip ${c.index + 1}: ${c.name}, from bar ${c.bar + 1}')),
          ListTile(key: const Key('clip-left'), leading: const Icon(Icons.chevron_left), title: const Text('A bar earlier'), enabled: c.bar > 0, onTap: () => Navigator.pop(context, 'left')),
          ListTile(key: const Key('clip-right'), leading: const Icon(Icons.chevron_right), title: const Text('A bar later'), onTap: () => Navigator.pop(context, 'right')),
          ListTile(key: const Key('clip-remove'), leading: const Icon(Icons.delete_outline), title: const Text('Remove (Undo brings it back)'), onTap: () => Navigator.pop(context, 'remove')),
        ]),
      ),
    );
    if (v == 'left') onNudge(c.index, -1);
    if (v == 'right') onNudge(c.index, 1);
    if (v == 'remove') onRemoveClip(c.index);
  }
}

/// One clip on the arrangement lane: a tap opens its actions, a sideways drag moves it (it follows the finger, shows the bar it
/// will land on, and moves once on release: one Undo).
class _Clip extends StatefulWidget {
  const _Clip({required this.clip, required this.perBar, required this.onTap, required this.onMove});
  final ClipInfo clip;
  final double perBar;
  final VoidCallback onTap;
  final void Function(int bars) onMove;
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

  @override
  Widget build(BuildContext context) {
    final c = widget.clip;
    return Transform.translate(
      offset: Offset(dx, 0),
      child: GestureDetector(
        key: Key('clip-${c.index}'),
        dragStartBehavior: DragStartBehavior.down, // the clip follows the finger from where it touched
        onTap: widget.onTap,
        onHorizontalDragStart: (_) => setState(() => dragging = true),
        onHorizontalDragUpdate: (e) => setState(() => dx += e.delta.dx),
        onHorizontalDragCancel: () => setState(_reset),
        onHorizontalDragEnd: (_) {
          final move = by;
          setState(_reset);
          if (move != 0) widget.onMove(move);
        },
        child: Container(
          padding: const EdgeInsets.all(4),
          decoration: BoxDecoration(
            color: kClip,
            borderRadius: BorderRadius.circular(6),
            border: Border.all(color: dragging ? kJade : kLine, width: dragging ? 2 : 1),
          ),
          child: Text(dragging ? 'bar ${c.bar + by + 1}' : c.name, key: dragging ? const Key('clip-drag-target') : null, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 11)),
        ),
      ),
    );
  }
}
