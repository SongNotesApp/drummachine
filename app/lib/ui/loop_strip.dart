import 'package:drummachine_app/theme/theme.dart';
import 'package:drummachine_app/ui/scroll.dart';
import 'package:material_ui/material_ui.dart';
import 'package:drummachine_app/backend.dart';

/// The narrowest a step cell gets; a longer loop (more bars or finer steps) scrolls sideways inside the strip.
const double minCell = 14;

/// An off cell in a picked bar: a cobalt tint, the colour of the picked bar numbers.
const Color kSectionCell = Color(0xFF183058);

/// The step grid: a row per pad, a cell per step, a tap toggles it. The playhead is a line over the cells. Rows scroll when they do not
/// fit, and steps scroll sideways when a long loop would make them too narrow. [rowHeight] is smaller in the thin landscape strip.
class LoopStrip extends StatelessWidget {
  const LoopStrip({
    super.key,
    required this.snap,
    required this.onToggle,
    this.onClone,
    this.onPickBar,
    this.onMoveSection,
    this.onSaveSection,
    this.onDeleteSection,
    this.onClearSection,
    this.onPickSteps,
    this.onSaveSteps,
    this.rowHeight = 34,
  });
  final Snapshot snap;
  final void Function(int pad, int step) onToggle;

  /// Clones a bar (from 0) onto the end of the loop; the strip shows a clone button over each bar when set and the loop shows.
  final void Function(int bar)? onClone;

  /// A tap on a bar's number picks it as the section (or lets go of it); a long press stretches the section to it ([extend]).
  final void Function(int bar, bool extend)? onPickBar;

  /// What the bar shown over a picked section does: move it [by] bars, save it to the bank, delete it, let go of it.
  final void Function(int by)? onMoveSection;
  final VoidCallback? onSaveSection;
  final VoidCallback? onDeleteSection;
  final VoidCallback? onClearSection;

  /// Picks the steps from one to another (from 0, through the loop, on the strip's Steps per bar grid): a tap or a long-press drag
  /// over the bar header.
  final void Function(int from, int to)? onPickSteps;

  /// Saves the picked steps to the bank as a shorter loop, exactly that long.
  final VoidCallback? onSaveSteps;
  final double rowHeight;

  /// Whether step [step] (from 0, through the loop) is in the picked steps.
  bool _stepPicked(int step) =>
      snap.stepSectionSteps > 0 &&
      step >= snap.stepSectionStart &&
      step < snap.stepSectionStart + snap.stepSectionSteps;

  /// The row over picked steps: where they are (named by the core, "Bar 2 beat 3 · 1/64 ×3") and saving them as a shorter loop.
  Widget _stepBar() {
    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 2, 8, 0),
      child: Row(
        children: [
          Expanded(
            child: Text(
              '${snap.stepSectionText} picked',
              key: const Key('steps-label'),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: const TextStyle(fontSize: 12, color: kCobalt),
            ),
          ),
          Tooltip(
            message: 'Save the picked steps to the bank as a shorter loop, exactly that long',
            child: InkWell(
              key: const Key('steps-save'),
              onTap: onSaveSteps,
              child: const Padding(
                padding: EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                child: Icon(
                  Icons.bookmark_add_outlined,
                  size: 20,
                  color: kText,
                ),
              ),
            ),
          ),
          Tooltip(
            message: 'Let go of the picked steps',
            child: InkWell(
              key: const Key('steps-clear'),
              onTap: onClearSection,
              child: const Padding(
                padding: EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                child: Icon(Icons.close, size: 20, color: kText),
              ),
            ),
          ),
        ],
      ),
    );
  }

  /// Whether bar [bar] (from 0) is in the picked section.
  bool _picked(int bar) =>
      snap.sectionBars > 0 &&
      bar >= snap.sectionStart &&
      bar < snap.sectionStart + snap.sectionBars;

  /// The row over a picked section: its bars and what can be done with them.
  Widget _sectionBar() {
    final start = snap.sectionStart, count = snap.sectionBars;
    final label = count == 1
        ? 'Bar ${start + 1} picked'
        : 'Bars ${start + 1}\u2013${start + count} picked';
    Widget act(String key, IconData icon, String tip, VoidCallback? onTap) =>
        Tooltip(
          message: tip,
          child: InkWell(
            key: Key(key),
            onTap: onTap,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
              child: Icon(icon, size: 20, color: onTap == null ? kLine : kText),
            ),
          ),
        );
    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 2, 8, 0),
      child: Row(
        children: [
          Expanded(
            child: Text(
              label,
              key: const Key('section-label'),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: const TextStyle(fontSize: 12, color: kCobalt),
            ),
          ),
          act(
            'section-earlier',
            Icons.chevron_left,
            'Move the picked bars one bar earlier',
            start > 0 ? () => onMoveSection?.call(-1) : null,
          ),
          act(
            'section-later',
            Icons.chevron_right,
            'Move the picked bars one bar later',
            start + count < snap.bars ? () => onMoveSection?.call(1) : null,
          ),
          act(
            'section-save',
            Icons.bookmark_add_outlined,
            'Save the picked bars to the bank as a loop of their own',
            onSaveSection,
          ),
          act(
            'section-delete',
            Icons.delete_outline,
            'Delete the picked bars (the loop gets shorter)',
            count < snap.bars ? onDeleteSection : null,
          ),
          act(
            'section-clear',
            Icons.close,
            'Let go of the picked bars',
            onClearSection,
          ),
        ],
      ),
    );
  }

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
                            color: snap.grid[p * steps + s]
                                ? kLit
                                : (perBar > 0 &&
                                          (_picked(s ~/ perBar) ||
                                              _stepPicked(s))
                                      ? kSectionCell
                                      : kSurface),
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
          // the header over the cells: step picking on any loop the strip shows (not a selected pass), bar numbers and clone buttons
          // over a loop of whole bars
          final picking =
              onPickSteps != null && snap.stripPass == 0 && steps > 0;
          final header = clones || picking;
          const cloneH = 20.0;
          final body = SizedBox(
            width: labelW + cellsW,
            height: box.maxHeight,
            child: Stack(
              children: [
                Positioned.fill(top: header ? cloneH : 0, child: rows),
                // under the bar numbers: a tap picks a step, a long-press drag picks a run of steps for a shorter loop
                if (picking)
                  Positioned(
                    left: labelW,
                    top: 0,
                    width: cellsW,
                    height: cloneH,
                    child: Builder(
                      builder: (context) {
                        int stepAt(double dx) =>
                            (dx / cell).floor().clamp(0, steps - 1);
                        void pick(int from, int to) {
                          final start = from < to ? from : to;
                          final count = (from - to).abs() + 1;
                          if (from != to &&
                              start == snap.stepSectionStart &&
                              count == snap.stepSectionSteps) {
                            return;
                          }
                          onPickSteps!(from, to);
                        }

                        return GestureDetector(
                          key: const Key('step-header'),
                          behavior: HitTestBehavior.opaque,
                          onTapUp: (d) {
                            final s = stepAt(d.localPosition.dx);
                            onPickSteps!(s, s);
                          },
                          onLongPressStart: (d) {
                            final s = stepAt(d.localPosition.dx);
                            pick(s, s);
                          },
                          onLongPressMoveUpdate: (d) {
                            final from = stepAt(
                              d.localPosition.dx - d.localOffsetFromOrigin.dx,
                            );
                            final to = stepAt(d.localPosition.dx);
                            if (from == to) return;
                            pick(from, to);
                          },
                          child: Row(
                            children: [
                              for (var s = 0; s < steps; s++)
                                Container(
                                  width: cell,
                                  margin: const EdgeInsets.symmetric(
                                    vertical: 2,
                                  ),
                                  color: _stepPicked(s)
                                      ? kSectionCell
                                      : Colors.transparent,
                                ),
                            ],
                          ),
                        );
                      },
                    ),
                  ),
                if (clones)
                  for (var b = 0; b < bars; b++)
                    Positioned(
                      left: labelW + b * perBar * cell,
                      top: 0,
                      height: cloneH,
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          if (onPickBar != null)
                            Tooltip(
                              message:
                                  'Bar ${b + 1}: tap to pick it, long-press to stretch the picked bars to it',
                              child: InkWell(
                                key: Key('pick-bar-$b'),
                                onTap: () => onPickBar!(b, false),
                                onLongPress: () => onPickBar!(b, true),
                                child: Container(
                                  margin: const EdgeInsets.only(left: 4),
                                  padding: const EdgeInsets.symmetric(
                                    horizontal: 5,
                                  ),
                                  decoration: BoxDecoration(
                                    color: _picked(b) ? kCobalt : kSurface,
                                    borderRadius: BorderRadius.circular(4),
                                  ),
                                  child: Text(
                                    '${b + 1}',
                                    style: TextStyle(
                                      fontSize: 11,
                                      color: _picked(b) ? kText : kTextDim,
                                    ),
                                  ),
                                ),
                              ),
                            ),
                          Tooltip(
                            message: full
                                ? 'Clone bar ${b + 1}: the loop is at its 16 bars'
                                : 'Clone bar ${b + 1}: a copy goes on the end',
                            child: InkWell(
                              key: Key('clone-bar-$b'),
                              onTap: full ? null : () => onClone!(b),
                              child: Padding(
                                padding: const EdgeInsets.symmetric(
                                  horizontal: 4,
                                ),
                                child: Icon(
                                  Icons.copy_all,
                                  size: 16,
                                  color: full ? kLine : kTextDim,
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
    if (snap.stripPass == 0) {
      // Always a Column with the strip under a key, so a pick row appearing over it does not rebuild the strip (a long-press drag
      // over the header keeps going when the row slides in).
      final Widget? bar = snap.stepSectionSteps > 0 && onPickSteps != null
          ? _stepBar()
          : (snap.sectionBars > 0 && onPickBar != null ? _sectionBar() : null);
      return Column(
        children: [
          ?bar,
          Expanded(key: const ValueKey('strip-body'), child: strip),
        ],
      );
    }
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
