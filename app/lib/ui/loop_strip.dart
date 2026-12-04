import 'package:drummachine_app/theme/theme.dart';
import 'package:drummachine_app/ui/scroll.dart';
import 'package:material_ui/material_ui.dart';
import 'package:drummachine_app/backend.dart';

/// The narrowest a step cell gets; a longer loop (more bars or finer steps) scrolls sideways inside the strip.
const double minCell = 14;

/// The step grid: a row per pad, a cell per step, a tap toggles it. The playhead is a line over the cells. Rows scroll when they do not
/// fit, and steps scroll sideways when a long loop would make them too narrow. [rowHeight] is smaller in the thin landscape strip.
class LoopStrip extends StatelessWidget {
  const LoopStrip({
    super.key,
    required this.snap,
    required this.onToggle,
    this.onClone,
    this.rowHeight = 34,
  });
  final Snapshot snap;
  final void Function(int pad, int step) onToggle;

  /// Clones a bar (from 0) into a new bar after it; the strip shows a clone button over each bar when set and the loop shows.
  final void Function(int bar)? onClone;
  final double rowHeight;

  @override
  Widget build(BuildContext context) {
    final steps = snap.steps;
    final pads = snap.pads.length;
    // a bar is four beats (a selected pass can be a different length from the loop)
    final perBar = snap.subdivision * 4;
    final strip = Container(
      margin: const EdgeInsets.fromLTRB(8, 4, 8, 4),
      padding: const EdgeInsets.all(6),
      decoration: BoxDecoration(
        color: kPanel,
        borderRadius: BorderRadius.circular(10),
      ),
      child: LayoutBuilder(
        builder: (context, box) {
          const labelW = 64.0;
          final fit = (box.maxWidth - labelW - 4) / (steps == 0 ? 1 : steps);
          final cell = fit < minCell ? minCell : fit;
          final cellsW = cell * steps;
          final rows = ThemedScroll(
            builder: (scroll) => ListView.builder(
              key: const Key('strip-rows'),
              controller: scroll,
              itemCount: pads,
              itemExtent: rowHeight,
              itemBuilder: (context, p) => Row(
                children: [
                  SizedBox(
                    width: labelW,
                    child: Text(
                      snap.pads[p].label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(fontSize: 12, color: kTextDim),
                    ),
                  ),
                  for (var s = 0; s < steps; s++)
                    SizedBox(
                      width: cell,
                      child: Listener(
                        key: Key('step-$p-$s'),
                        behavior: HitTestBehavior.opaque,
                        onPointerDown: (_) => onToggle(p, s),
                        child: Container(
                          margin: EdgeInsets.fromLTRB(
                            perBar > 0 && s % perBar == 0
                                ? 4
                                : (s % snap.subdivision == 0 ? 3 : 1),
                            3,
                            1,
                            3,
                          ),
                          decoration: BoxDecoration(
                            color: snap.grid[p * steps + s] ? kLit : kSurface,
                            borderRadius: BorderRadius.circular(3),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
          );
          // a row of clone buttons over the bars (not while the strip shows a selected pass)
          final bars = perBar > 0 ? steps ~/ perBar : 0;
          final clones =
              onClone != null &&
              snap.stripPass == 0 &&
              bars > 0 &&
              steps % perBar == 0;
          final full = bars >= 16;
          const cloneH = 20.0;
          final body = SizedBox(
            width: labelW + cellsW,
            height: box.maxHeight,
            child: Stack(
              children: [
                Positioned.fill(top: clones ? cloneH : 0, child: rows),
                if (clones)
                  for (var b = 0; b < bars; b++)
                    Positioned(
                      left: labelW + b * perBar * cell,
                      top: 0,
                      height: cloneH,
                      child: Tooltip(
                        message: full
                            ? 'Clone bar ${b + 1}: the loop is at its 16 bars'
                            : 'Clone bar ${b + 1}: a copy goes right after it',
                        child: InkWell(
                          key: Key('clone-bar-$b'),
                          onTap: full ? null : () => onClone!(b),
                          child: Padding(
                            padding: const EdgeInsets.symmetric(horizontal: 4),
                            child: Icon(
                              Icons.copy_all,
                              size: 16,
                              color: full ? kLine : kTextDim,
                            ),
                          ),
                        ),
                      ),
                    ),
                if (snap.playhead >= 0)
                  Positioned(
                    left: labelW + cellsW * snap.playhead,
                    top: 0,
                    bottom: 0,
                    child: IgnorePointer(
                      child: Container(
                        key: const Key('playhead'),
                        width: 2,
                        color: kJade,
                      ),
                    ),
                  ),
              ],
            ),
          );
          if (labelW + cellsW <= box.maxWidth) return body;
          return ThemedScroll(
            axis: Axis.horizontal,
            builder: (scroll) => SingleChildScrollView(
              key: const Key('strip-scroll'),
              controller: scroll,
              scrollDirection: Axis.horizontal,
              child: body,
            ),
          );
        },
      ),
    );
    if (snap.stripPass == 0) return strip;
    // A selected pass: its hits; a tap on a cell toggles one in the pass.
    return Column(
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(12, 4, 12, 0),
          child: Text(
            'Editing pass ${snap.stripPass}: taps change its hits; tap the pass on the timeline again to edit the loop',
            key: const Key('strip-pass'),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: const TextStyle(fontSize: 11, color: kJade),
          ),
        ),
        Expanded(child: strip),
      ],
    );
  }
}
