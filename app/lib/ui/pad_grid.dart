import 'package:drummachine_app/theme/theme.dart';
import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:drummachine_app/backend.dart';

/// How long a finger rests on a pad before its sheet opens (play mode, record not armed). A tunable assumption.
const Duration longPress = Duration(milliseconds: 400);

/// The pads. Each pad is its own `Listener`, so a finger belongs to the pad it went down on: sliding off does not release it early and does
/// not trigger a neighbour, and several fingers hold several pads. A cancelled touch releases like a lift. Pad 1 is the bottom left, like
/// the keys on the desktop. More pads than a bank holds are split into banks with tabs (A, B, ...); the grid itself never scrolls.
///
/// Play mode: a touch plays; resting 400 ms opens the pad sheet unless record is armed. Edit pads mode: a tap selects the pad (opens its
/// sheet) instead of playing, the gate badge toggles gate, and a last tile adds a pad.
class PadGrid extends StatefulWidget {
  const PadGrid({
    super.key,
    required this.backend,
    required this.snap,
    required this.columns,
    required this.perBank,
    required this.editMode,
    required this.selected,
    required this.onOpen,
    required this.onAdd,
    this.onAddStock,
    required this.act,
  });
  final DrumBackend backend;
  final Snapshot snap;
  final int columns, perBank;
  final bool editMode;
  final int? selected;
  final void Function(int pad) onOpen;
  final VoidCallback onAdd;
  final VoidCallback? onAddStock;
  final void Function(void Function()) act;

  @override
  State<PadGrid> createState() => _PadGridState();
}

class _PadGridState extends State<PadGrid> {
  int bank = 0;

  @override
  Widget build(BuildContext context) {
    final n = widget.snap.pads.length;
    if (n == 0 && !widget.editMode) {
      return Padding(
        padding: const EdgeInsets.all(12),
        child: Center(
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            const Text('No pads. Add a blank pad, a WAV, or a stock sound.', textAlign: TextAlign.center, style: TextStyle(color: kTextDim)),
            const SizedBox(height: 8),
            TextButton.icon(key: const Key('empty-add-pad'), onPressed: widget.onAdd, icon: const Icon(Icons.add), label: const Text('Add a pad')),
            if (widget.onAddStock != null)
              TextButton.icon(key: const Key('empty-add-stock'), onPressed: widget.onAddStock, icon: const Icon(Icons.library_music), label: const Text('Add a stock sound')),
          ]),
        ),
      );
    }
    final tiles = n + (widget.editMode && n < widget.snap.maxPads ? 1 : 0);
    final banks = (tiles / widget.perBank).ceil().clamp(1, 64);
    if (bank >= banks) bank = banks - 1;
    final first = bank * widget.perBank;
    final inBank = (tiles - first).clamp(0, widget.perBank);
    final columns = widget.columns;
    final rows = (inBank / columns).ceil().clamp(1, 64);
    return Padding(
      padding: const EdgeInsets.all(6),
      child: Column(
        children: [
          if (banks > 1)
            Row(children: [
              for (var b = 0; b < banks; b++)
                Padding(
                  padding: const EdgeInsets.only(right: 6, bottom: 4),
                  child: ChoiceChip(key: Key('bank-$b'), label: Text(String.fromCharCode(65 + b)), selected: b == bank, onSelected: (_) => setState(() => bank = b)),
                ),
            ]),
          for (var r = 0; r < rows; r++)
            Expanded(
              child: Row(
                children: [
                  for (var c = 0; c < columns; c++) Expanded(child: _slot(first + (rows - 1 - r) * columns + c, first + inBank)),
                ],
              ),
            ),
        ],
      ),
    );
  }

  Widget _slot(int i, int end) {
    if (i >= end) return const SizedBox.shrink();
    final n = widget.snap.pads.length;
    if (i == n) {
      return Padding(
        padding: const EdgeInsets.all(4),
        child: OutlinedButton.icon(key: const Key('add-pad'), onPressed: widget.onAdd, icon: const Icon(Icons.add), label: const Text('Pad')),
      );
    }
    return Padding(
      padding: const EdgeInsets.all(4),
      child: PadButton(
        backend: widget.backend,
        index: i,
        info: widget.snap.pads[i],
        armed: widget.snap.armed,
        editMode: widget.editMode,
        selected: widget.selected == i,
        onOpen: widget.onOpen,
        onGate: () => widget.act(() => widget.backend.toggleGate(i)),
      ),
    );
  }
}

class PadButton extends StatefulWidget {
  const PadButton({
    super.key,
    required this.backend,
    required this.index,
    required this.info,
    this.armed = false,
    this.editMode = false,
    this.selected = false,
    this.onOpen,
    this.onGate,
  });
  final DrumBackend backend;
  final int index;
  final PadInfo info;
  final bool armed, editMode, selected;
  final void Function(int pad)? onOpen;
  final VoidCallback? onGate;

  @override
  State<PadButton> createState() => _PadButtonState();
}

class _PadButtonState extends State<PadButton> {
  Timer? hold;
  int fingers = 0;

  @override
  void dispose() {
    hold?.cancel();
    super.dispose();
  }

  void _down() {
    // In Edit pads mode a tap selects (see build); nothing plays.
    if (widget.editMode) return;
    fingers++;
    widget.backend.padDown(widget.index);
    HapticFeedback.selectionClick();
    // The long press never opens the sheet while record is armed, so a resting finger cannot record a long stray hit and lose it.
    if (!widget.armed && fingers == 1 && widget.onOpen != null) {
      hold?.cancel();
      hold = Timer(longPress, () {
        HapticFeedback.mediumImpact();
        widget.onOpen?.call(widget.index);
      });
    }
  }

  void _up() {
    hold?.cancel();
    if (widget.editMode && fingers == 0) return;
    fingers = (fingers - 1).clamp(0, 10);
    widget.backend.padUp(widget.index);
  }

  @override
  Widget build(BuildContext context) {
    final info = widget.info;
    final lit = info.lit;
    final edge = widget.selected ? kText : (info.gate ? kCobalt : kLine);
    return Listener(
      key: Key('pad-${widget.index}'),
      behavior: HitTestBehavior.opaque,
      onPointerDown: (_) => _down(),
      onPointerUp: (_) => _up(),
      onPointerCancel: (_) => _up(),
      // A tap, not a touch, selects in Edit pads mode, so the gate badge inside can win its own tap.
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: widget.editMode ? () => widget.onOpen?.call(widget.index) : null,
        child: Container(
        constraints: const BoxConstraints(minHeight: 72, minWidth: 72),
        decoration: BoxDecoration(
          color: lit ? kLit : (info.gate ? kGate : kSurface),
          borderRadius: BorderRadius.circular(14),
          border: Border.all(color: widget.armed && !widget.editMode ? kMagenta : edge, width: info.gate || widget.selected ? 3 : 1),
        ),
        alignment: Alignment.center,
        child: Stack(
          children: [
            Center(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Text(info.label, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 20, fontWeight: FontWeight.w600, color: lit ? kTextOnBright : kText)),
                  if (!info.hasSound) Text('no sound', style: TextStyle(fontSize: 12, color: lit ? kTextOnBright : kTextDim)),
                  if (widget.editMode) const Text('tap to edit', style: TextStyle(fontSize: 11, color: kTextDim)),
                ],
              ),
            ),
            // The G badge shows gate or one-shot; it toggles only in Edit pads mode, so playing never changes it by accident.
            Positioned(
              right: 4,
              top: 4,
              child: GestureDetector(
                key: Key('gate-${widget.index}'),
                onTap: widget.editMode ? widget.onGate : null,
                child: Container(
                  padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                  decoration: BoxDecoration(
                    color: info.gate ? kCobalt : Colors.transparent,
                    border: Border.all(color: info.gate ? kCobalt : (widget.editMode ? kTextDim : Colors.transparent)),
                    borderRadius: BorderRadius.circular(6),
                  ),
                  child: Text(info.gate ? 'G' : (widget.editMode ? '1×' : ''), style: const TextStyle(fontSize: 12, color: kText)),
                ),
              ),
            ),
          ],
        ),
      ),
      ),
    );
  }
}
