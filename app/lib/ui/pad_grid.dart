import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:drummachine_app/backend.dart';

/// The pads. Each pad is its own `Listener`, so a finger belongs to the pad it went down on: sliding off does not release it early and does
/// not trigger a neighbour, and several fingers hold several pads. A cancelled touch releases like a lift. Pad 1 is the bottom left, like
/// the keys on the desktop.
class PadGrid extends StatelessWidget {
  const PadGrid({super.key, required this.backend, required this.snap, required this.columns});
  final DrumBackend backend;
  final Snapshot snap;
  final int columns;

  @override
  Widget build(BuildContext context) {
    final n = snap.pads.length;
    final rows = (n / columns).ceil().clamp(1, 64);
    return Padding(
      padding: const EdgeInsets.all(6),
      child: Column(
        children: [
          for (var r = 0; r < rows; r++)
            Expanded(
              child: Row(
                children: [
                  for (var c = 0; c < columns; c++) Expanded(child: _slot(rows - 1 - r, c)),
                ],
              ),
            ),
        ],
      ),
    );
  }

  Widget _slot(int fromBottom, int col) {
    final i = fromBottom * columns + col;
    if (i >= snap.pads.length) return const SizedBox.shrink();
    return Padding(padding: const EdgeInsets.all(4), child: PadButton(backend: backend, index: i, info: snap.pads[i]));
  }
}

class PadButton extends StatelessWidget {
  const PadButton({super.key, required this.backend, required this.index, required this.info});
  final DrumBackend backend;
  final int index;
  final PadInfo info;

  @override
  Widget build(BuildContext context) {
    final lit = info.lit;
    return Listener(
      key: Key('pad-$index'),
      behavior: HitTestBehavior.opaque,
      onPointerDown: (_) {
        backend.padDown(index);
        HapticFeedback.selectionClick();
      },
      onPointerUp: (_) => backend.padUp(index),
      onPointerCancel: (_) => backend.padUp(index),
      child: Container(
        constraints: const BoxConstraints(minHeight: 72, minWidth: 72),
        decoration: BoxDecoration(
          color: lit ? const Color(0xFFE6A23C) : const Color(0xFF2B303B),
          borderRadius: BorderRadius.circular(14),
          border: Border.all(color: info.gate ? const Color(0xFF3D6FB6) : const Color(0xFF3A404C), width: info.gate ? 3 : 1),
        ),
        alignment: Alignment.center,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(info.label, style: TextStyle(fontSize: 20, fontWeight: FontWeight.w600, color: lit ? Colors.black : Colors.white)),
            if (info.gate) Text('gate', style: TextStyle(fontSize: 12, color: lit ? Colors.black54 : Colors.white54)),
            if (!info.hasSound) Text('no sound', style: TextStyle(fontSize: 12, color: lit ? Colors.black54 : Colors.white38)),
          ],
        ),
      ),
    );
  }
}
