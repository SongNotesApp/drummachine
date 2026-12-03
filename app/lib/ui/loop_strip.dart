import 'package:material_ui/material_ui.dart';
import 'package:drummachine_app/backend.dart';

/// The step grid: a row per pad, a cell per step, a tap toggles it. The playhead is a line over the cells. Rows scroll when they do not
/// fit.
class LoopStrip extends StatelessWidget {
  const LoopStrip({super.key, required this.snap, required this.onToggle});
  final Snapshot snap;
  final void Function(int pad, int step) onToggle;

  @override
  Widget build(BuildContext context) {
    final steps = snap.steps;
    final pads = snap.pads.length;
    return Container(
      margin: const EdgeInsets.fromLTRB(8, 4, 8, 4),
      padding: const EdgeInsets.all(6),
      decoration: BoxDecoration(color: const Color(0xFF1D2026), borderRadius: BorderRadius.circular(10)),
      child: LayoutBuilder(builder: (context, box) {
        const labelW = 64.0;
        final cellsW = box.maxWidth - labelW - 4;
        return Stack(
          children: [
            ListView.builder(
              key: const Key('strip-rows'),
              itemCount: pads,
              itemExtent: 34,
              itemBuilder: (context, p) => Row(
                children: [
                  SizedBox(width: labelW, child: Text(snap.pads[p].label, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 12, color: Colors.white60))),
                  for (var s = 0; s < steps; s++)
                    Expanded(
                      child: Listener(
                        key: Key('step-$p-$s'),
                        behavior: HitTestBehavior.opaque,
                        onPointerDown: (_) => onToggle(p, s),
                        child: Container(
                          margin: EdgeInsets.fromLTRB(s % snap.subdivision == 0 ? 3 : 1, 3, 1, 3),
                          decoration: BoxDecoration(
                            color: snap.grid[p * steps + s] ? const Color(0xFFE6A23C) : const Color(0xFF2B303B),
                            borderRadius: BorderRadius.circular(3),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
            if (snap.playhead >= 0)
              Positioned(
                left: labelW + cellsW * snap.playhead,
                top: 0,
                bottom: 0,
                child: IgnorePointer(child: Container(key: const Key('playhead'), width: 2, color: const Color(0xFF5BC0EB))),
              ),
          ],
        );
      }),
    );
  }
}
