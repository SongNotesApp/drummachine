import 'package:drummachine_app/theme/theme.dart';
import 'package:drummachine_app/ui/scroll.dart';
import 'package:material_ui/material_ui.dart';
import 'package:drummachine_app/backend.dart';
import 'package:drummachine_app/ui/fields.dart';

/// A pad's settings: its name (typed), the sound's waveform, gate and follow-tempo, the plugin chain as chips (add, move, bypass,
/// remove), and the chosen plugin's settings: a number is typed beside its slider, on and off is a switch, a fixed choice is a
/// list. Export sound writes the processed sound; Remove pad takes the pad out (Undo brings it back). Every change is a named
/// command to the engine. The sheet does not cover the whole screen, so the pads stay playable while it is open.
class PadSheet extends StatefulWidget {
  const PadSheet({
    super.key,
    required this.be,
    required this.pad,
    required this.detail,
    required this.act,
    required this.onClose,
    required this.exportDir,
    this.onExpand,
    this.expanded = false,
  });
  final DrumBackend be;
  final int pad;
  final PadDetail? detail;
  final void Function(void Function()) act;
  final VoidCallback onClose;
  final VoidCallback? onExpand;
  final bool expanded;
  final String exportDir;

  @override
  State<PadSheet> createState() => _PadSheetState();
}

class _PadSheetState extends State<PadSheet> {
  int plugin = 0;

  DrumBackend get be => widget.be;
  int get pad => widget.pad;

  /// A pad held for hearing is let go when the sheet closes or shows another pad.
  @override
  void didUpdateWidget(PadSheet old) {
    super.didUpdateWidget(old);
    if (old.pad != widget.pad && old.detail?.auditioning == true)
      be.setAudition(old.pad, false);
  }

  @override
  void dispose() {
    if (widget.detail?.auditioning == true) be.setAudition(pad, false);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.detail;
    return Material(
      key: const Key('pad-sheet'),
      color: kPanel,
      elevation: 8,
      borderRadius: BorderRadius.circular(14),
      child: d == null
          ? const Center(child: Text('This pad is gone'))
          : Column(
              children: [
                Semantics(
                  button: true,
                  label: widget.expanded
                      ? 'Shrink the sheet'
                      : 'Expand the sheet',
                  child: GestureDetector(
                    key: const Key('sheet-handle'),
                    onTap: widget.onExpand,
                    onVerticalDragEnd: (e) {
                      final up = (e.primaryVelocity ?? 0) < 0;
                      if (up != widget.expanded) widget.onExpand?.call();
                    },
                    child: Container(
                      height: 22,
                      alignment: Alignment.center,
                      child: Container(
                        width: 40,
                        height: 4,
                        decoration: BoxDecoration(
                          color: kLine,
                          borderRadius: BorderRadius.circular(2),
                        ),
                      ),
                    ),
                  ),
                ),
                Padding(
                  padding: const EdgeInsets.fromLTRB(12, 0, 4, 0),
                  child: Row(
                    children: [
                      Text(
                        'Pad ${pad + 1}',
                        style: const TextStyle(color: kTextDim),
                      ),
                      const SizedBox(width: 8),
                      Flexible(
                        child: TypedValue(
                          keyName: 'pad-name',
                          title: 'Pad name',
                          value: d.label,
                          text: true,
                          style: const TextStyle(
                            fontSize: 18,
                            fontWeight: FontWeight.w600,
                          ),
                          onTyped: (t) => widget.act(
                            () => be.typeValue('name', t, pad: pad),
                          ),
                        ),
                      ),
                      const Spacer(),
                      IconButton(
                        key: const Key('sheet-close'),
                        onPressed: widget.onClose,
                        icon: const Icon(Icons.close),
                        tooltip: 'Close',
                      ),
                    ],
                  ),
                ),
                Expanded(
                  child: ThemedScroll(
                    builder: (scroll) => ListView(
                      controller: scroll,
                      padding: const EdgeInsets.fromLTRB(12, 0, 12, 12),
                      children: [
                        SizedBox(
                          height: 48,
                          child: CustomPaint(
                            key: const Key('waveform'),
                            painter: _Wave(d.peaks.toList()),
                            size: Size.infinite,
                          ),
                        ),
                        if (!d.hasSound)
                          const Text(
                            'No sound on this pad. Loading sounds on the phone is not built yet.',
                            style: TextStyle(color: kTextDim),
                          ),
                        Wrap(
                          spacing: 8,
                          crossAxisAlignment: WrapCrossAlignment.center,
                          children: [
                            FilterChip(
                              key: const Key('sheet-gate'),
                              label: const Text('Gate'),
                              selected: d.gate,
                              onSelected: (_) =>
                                  widget.act(() => be.toggleGate(pad)),
                            ),
                            FilterChip(
                              key: const Key('sheet-follow'),
                              label: const Text('Follow tempo'),
                              selected: d.follows,
                              onSelected: (_) =>
                                  widget.act(() => be.toggleFollow(pad)),
                            ),
                            Tooltip(
                              message: 'Keeps the pad sounding while you change its plugins; each change plays it again',
                              child: FilterChip(
                                key: const Key('sheet-hold'),
                                avatar: const Icon(Icons.hearing, size: 18),
                                label: const Text('Hold pad'),
                                selected: d.auditioning,
                                onSelected: (on) =>
                                    widget.act(() => be.setAudition(pad, on)),
                              ),
                            ),
                            TextButton.icon(
                              key: const Key('sheet-export'),
                              onPressed: d.hasSound
                                  ? () => widget.act(
                                      () => be.exportPad(
                                        pad,
                                        '${widget.exportDir}/pad-${pad + 1}.wav',
                                      ),
                                    )
                                  : null,
                              icon: const Icon(Icons.ios_share),
                              label: const Text('Export sound'),
                            ),
                            TextButton.icon(
                              key: const Key('sheet-remove-pad'),
                              onPressed: () {
                                widget.act(() => be.removePad(pad));
                                widget.onClose();
                              },
                              icon: const Icon(Icons.delete_outline),
                              label: const Text('Remove pad'),
                            ),
                          ],
                        ),
                        const SizedBox(height: 8),
                        const Text(
                          'Plugins',
                          style: TextStyle(color: kTextDim),
                        ),
                        Wrap(
                          spacing: 6,
                          runSpacing: 4,
                          crossAxisAlignment: WrapCrossAlignment.center,
                          children: [
                            for (final (i, p) in d.plugins.indexed)
                              ChoiceChip(
                                key: Key('chip-$i'),
                                label: Text(
                                  p.bypass ? '${p.name} (off)' : p.name,
                                ),
                                selected: i == plugin,
                                onSelected: (_) => setState(() => plugin = i),
                              ),
                            PopupMenuButton<String>(
                              key: const Key('add-plugin'),
                              tooltip: 'Add a plugin',
                              onSelected: (id) {
                                widget.act(() => be.addPlugin(pad, id));
                                setState(() => plugin = d.plugins.length);
                              },
                              itemBuilder: (_) => [
                                for (final id in be.pluginIds())
                                  PopupMenuItem(
                                    key: Key('add-$id'),
                                    value: id,
                                    child: Text(id.split('.').last),
                                  ),
                              ],
                              child: const Chip(
                                avatar: Icon(Icons.add, size: 18),
                                label: Text('Add'),
                              ),
                            ),
                          ],
                        ),
                        if (d.plugins.isNotEmpty)
                          _plugin(d, plugin.clamp(0, d.plugins.length - 1)),
                      ],
                    ),
                  ),
                ),
              ],
            ),
    );
  }

  Widget _plugin(PadDetail d, int index) {
    final p = d.plugins[index];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Text(
              p.name,
              style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w600),
            ),
            const Spacer(),
            IconButton(
              key: const Key('plugin-left'),
              onPressed: index > 0 ? () => _move(index, index - 1) : null,
              icon: const Icon(Icons.chevron_left),
              tooltip: 'Earlier in the chain',
            ),
            IconButton(
              key: const Key('plugin-right'),
              onPressed: index + 1 < d.plugins.length
                  ? () => _move(index, index + 1)
                  : null,
              icon: const Icon(Icons.chevron_right),
              tooltip: 'Later in the chain',
            ),
            Semantics(
              label: 'Plugin on',
              child: Switch(
                key: const Key('plugin-on'),
                value: !p.bypass,
                onChanged: (_) => widget.act(() => be.toggleBypass(pad, index)),
              ),
            ),
            IconButton(
              key: const Key('plugin-remove'),
              onPressed: () {
                widget.act(() => be.removePlugin(pad, index));
                setState(() => plugin = index > 0 ? index - 1 : 0);
              },
              icon: const Icon(Icons.delete_outline),
              tooltip: 'Remove the plugin',
            ),
          ],
        ),
        for (final s in p.params) _setting(index, s),
      ],
    );
  }

  void _move(int from, int to) {
    widget.act(() => be.movePlugin(pad, from, to));
    setState(() => plugin = to);
  }

  Widget _setting(int index, ParamInfo s) {
    final label = SizedBox(
      width: 128,
      child: Text(
        s.unit.isEmpty ? s.name : '${s.name} (${s.unit})',
        style: const TextStyle(color: kTextDim),
      ),
    );
    switch (s.kind) {
      case 'bool':
        return Row(
          children: [
            label,
            Semantics(
              label: 'Turn ${s.name}',
              child: Switch(
                key: Key('param-${s.name}'),
                value: s.on_,
                onChanged: (v) =>
                    widget.act(() => be.setParamOn(pad, index, s.name, v)),
              ),
            ),
          ],
        );
      case 'choice':
        return Row(
          children: [
            label,
            DropdownButton<String>(
              key: Key('param-${s.name}'),
              value: s.choices.contains(s.choice) ? s.choice : null,
              items: [
                for (final c in s.choices)
                  DropdownMenuItem(value: c, child: Text(c)),
              ],
              onChanged: (c) {
                if (c != null)
                  widget.act(() => be.setParamChoice(pad, index, s.name, c));
              },
            ),
          ],
        );
      default:
        final range = s.max > s.min;
        return Row(
          children: [
            label,
            TypedValue(
              keyName: 'param-${s.name}',
              title: s.name,
              value: s.text,
              suffix: s.unit,
              signed: s.min < 0,
              helper: '${numberText(s.min)} to ${numberText(s.max)}',
              onTyped: (t) => widget.act(
                () => be.typeValue(
                  'param',
                  t,
                  pad: pad,
                  index: index,
                  name: s.name,
                ),
              ),
            ),
            if (range)
              Expanded(
                child: Slider(
                  key: Key('slider-${s.name}'),
                  min: s.min,
                  max: s.max,
                  value: s.number.clamp(s.min, s.max),
                  onChanged: (v) => widget.act(
                    () => be.setParamNumber(pad, index, s.name, v),
                  ),
                ),
              ),
          ],
        );
    }
  }
}

class _Wave extends CustomPainter {
  _Wave(this.peaks);
  final List<double> peaks;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = kJade
      ..strokeWidth = 2;
    final mid = size.height / 2;
    for (var i = 0; i < peaks.length; i++) {
      final x = size.width * (i + 0.5) / peaks.length;
      final h = peaks[i].clamp(0.0, 1.0) * mid;
      canvas.drawLine(Offset(x, mid - h), Offset(x, mid + h), paint);
    }
  }

  @override
  bool shouldRepaint(_Wave old) =>
      old.peaks.length != peaks.length || !_same(old.peaks, peaks);

  static bool _same(List<double> a, List<double> b) {
    for (var i = 0; i < a.length; i++) {
      if (a[i] != b[i]) return false;
    }
    return true;
  }
}
