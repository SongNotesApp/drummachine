import 'package:material_ui/material_ui.dart';
import 'package:drummachine_app/backend.dart';

/// The timeline page: the recorded passes as blocks along the song, in order. A tap on a pass selects it (it plays alone and
/// the loop strip shows its hits, view only; a tap on the selected pass clears it). A long press opens its actions (select, mute or
/// unmute, remove); Undo in the transport takes mute and remove back.
class TimelinePage extends StatelessWidget {
  const TimelinePage({super.key, required this.blocks, required this.onSelect, required this.onMute, required this.onRemove});
  final List<PassBlock> blocks;
  final void Function(int id) onSelect, onMute, onRemove;

  @override
  Widget build(BuildContext context) {
    return Container(
      key: const Key('timeline'),
      margin: const EdgeInsets.fromLTRB(8, 4, 8, 4),
      padding: const EdgeInsets.all(8),
      decoration: BoxDecoration(color: const Color(0xFF1D2026), borderRadius: BorderRadius.circular(10)),
      child: blocks.isEmpty
          ? const Center(child: Text('No passes yet: arm record and play to record one.', style: TextStyle(color: Colors.white54)))
          : LayoutBuilder(builder: (context, box) {
              final end = blocks.map((b) => b.start + b.beats).reduce((a, b) => a > b ? a : b);
              // A beat is at least 6 dp wide; a long song scrolls sideways.
              final perBeat = (box.maxWidth / (end == 0 ? 1 : end)).clamp(6.0, 200.0);
              final width = end * perBeat;
              return SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: SizedBox(
                  width: width < box.maxWidth ? box.maxWidth : width,
                  height: box.maxHeight,
                  child: Stack(children: [
                    for (final (n, b) in blocks.indexed)
                      Positioned(
                        left: b.start * perBeat,
                        width: (b.beats * perBeat - 3).clamp(8.0, double.infinity),
                        top: 4.0 + (n % 2) * 6,
                        bottom: 4.0 + ((n + 1) % 2) * 6,
                        child: InkWell(
                          key: Key('pass-${b.id}'),
                          onTap: () => onSelect(b.id),
                          onLongPress: () => _actions(context, b, n),
                          child: Container(
                            decoration: BoxDecoration(
                              color: b.muted ? const Color(0xFF2B303B) : const Color(0xFF3D6FB6),
                              borderRadius: BorderRadius.circular(6),
                              border: Border.all(color: b.selected ? const Color(0xFF5BC0EB) : Colors.white24, width: b.selected ? 2 : 1),
                            ),
                            padding: const EdgeInsets.all(4),
                            child: Text('${n + 1}${b.muted ? ' (muted)' : ''}${b.selected ? ' (selected)' : ''}\n${b.hits} hits', style: const TextStyle(fontSize: 11)),
                          ),
                        ),
                      ),
                  ]),
                ),
              );
            }),
    );
  }

  Future<void> _actions(BuildContext context, PassBlock b, int n) async {
    final v = await showModalBottomSheet<String>(
      context: context,
      builder: (_) => SafeArea(
        child: Column(mainAxisSize: MainAxisSize.min, children: [
          ListTile(title: Text('Pass ${n + 1}: ${b.hits} hits, ${b.beats.toStringAsFixed(0)} beats')),
          ListTile(key: const Key('pass-select'), leading: const Icon(Icons.headphones), title: Text(b.selected ? 'Deselect' : 'Select (plays alone, shows on the loop strip)'), onTap: () => Navigator.pop(context, 'select')),
          ListTile(key: const Key('pass-mute'), leading: Icon(b.muted ? Icons.volume_up : Icons.volume_off), title: Text(b.muted ? 'Unmute' : 'Mute'), onTap: () => Navigator.pop(context, 'mute')),
          ListTile(key: const Key('pass-remove'), leading: const Icon(Icons.delete_outline), title: const Text('Remove (Undo brings it back)'), onTap: () => Navigator.pop(context, 'remove')),
        ]),
      ),
    );
    if (v == 'select') onSelect(b.id);
    if (v == 'mute') onMute(b.id);
    if (v == 'remove') onRemove(b.id);
  }
}

/// The panel under the pads: the loop strip, the timeline and the loop bank (with the arrangement) as three pages with dots. Swiping works only inside the panel, so it
/// never competes with the pads. On a tablet both show at once instead ([both]).
class LoopPanel extends StatefulWidget {
  const LoopPanel({super.key, required this.strip, required this.timeline, required this.bank, this.both = false, this.horizontal = false});
  final Widget strip, timeline, bank;
  final bool both, horizontal;

  @override
  State<LoopPanel> createState() => _LoopPanelState();
}

class _LoopPanelState extends State<LoopPanel> {
  final controller = PageController();
  int page = 0;

  @override
  void dispose() {
    controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    if (widget.both) {
      final kids = [Expanded(flex: 3, child: widget.strip), Expanded(flex: 2, child: widget.timeline), Expanded(flex: 2, child: widget.bank)];
      return widget.horizontal ? Row(children: kids) : Column(children: kids);
    }
    return Column(children: [
      Expanded(
        child: PageView(
          key: const Key('loop-pages'),
          controller: controller,
          onPageChanged: (p) => setState(() => page = p),
          children: [widget.strip, widget.timeline, widget.bank],
        ),
      ),
      Row(mainAxisAlignment: MainAxisAlignment.center, children: [
        for (final (i, label) in [(0, 'Loop'), (1, 'Timeline'), (2, 'Bank')])
          GestureDetector(
            key: Key('page-$i'),
            onTap: () => controller.animateToPage(i, duration: const Duration(milliseconds: 200), curve: Curves.easeOut),
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 2),
              child: Row(children: [
                Icon(Icons.circle, size: 8, color: page == i ? Colors.white : Colors.white24),
                const SizedBox(width: 4),
                Text(label, style: TextStyle(fontSize: 11, color: page == i ? Colors.white : Colors.white38)),
              ]),
            ),
          ),
      ]),
    ]);
  }
}
