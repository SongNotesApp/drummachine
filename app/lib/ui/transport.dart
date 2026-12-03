import 'package:material_ui/material_ui.dart';
import 'package:drummachine_app/backend.dart';

/// The compact transport bar: play, stop, record, undo, the tempo (tap the number to type one), and a menu for save and export.
class TransportBar extends StatelessWidget {
  const TransportBar({
    super.key,
    required this.snap,
    required this.onPlay,
    required this.onStop,
    required this.onRec,
    required this.onUndo,
    required this.onNudge,
    required this.onSetBpm,
    required this.onSave,
    required this.onExport,
  });
  final Snapshot snap;
  final VoidCallback onPlay, onStop, onRec, onUndo, onSave, onExport;
  final void Function(int) onNudge;
  final bool Function(String) onSetBpm;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 4, 4, 0),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(
            child: Wrap(
              crossAxisAlignment: WrapCrossAlignment.center,
              spacing: 4,
              runSpacing: 2,
              children: [
                IconButton.filledTonal(key: const Key('play'), onPressed: onPlay, icon: Icon(snap.playing ? Icons.pause : Icons.play_arrow), tooltip: snap.playing ? 'Pause' : 'Play'),
                IconButton.filledTonal(key: const Key('stop'), onPressed: onStop, icon: const Icon(Icons.stop), tooltip: 'Stop'),
                IconButton.filledTonal(
                  key: const Key('rec'),
                  onPressed: onRec,
                  icon: Icon(Icons.fiber_manual_record, color: snap.recording ? Colors.red : (snap.armed ? Colors.redAccent : null)),
                  tooltip: snap.armed ? 'Disarm' : 'Arm recording',
                ),
                IconButton.filledTonal(key: const Key('undo'), onPressed: onUndo, icon: const Icon(Icons.undo), tooltip: 'Undo pass'),
                // The tempo group wraps as one unit, so the minus, the number and the plus never split across lines.
                Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    IconButton(key: const Key('bpm-'), onPressed: () => onNudge(-1), icon: const Icon(Icons.remove), tooltip: 'Slower'),
                    InkWell(
                      key: const Key('bpm'),
                      onTap: () => _askBpm(context),
                      child: Padding(
                        padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 10),
                        child: Text('${_fmt(snap.bpm)} BPM', style: const TextStyle(fontSize: 18)),
                      ),
                    ),
                    IconButton(key: const Key('bpm+'), onPressed: () => onNudge(1), icon: const Icon(Icons.add), tooltip: 'Faster'),
                  ],
                ),
              ],
            ),
          ),
          PopupMenuButton<String>(
            key: const Key('menu'),
            onSelected: (v) => v == 'save' ? onSave() : onExport(),
            itemBuilder: (_) => const [
              PopupMenuItem(value: 'save', child: Text('Save project')),
              PopupMenuItem(value: 'export', child: Text('Export mix (WAV)')),
            ],
          ),
        ],
      ),
    );
  }

  static String _fmt(double bpm) => bpm == bpm.roundToDouble() ? bpm.toStringAsFixed(0) : bpm.toString();

  Future<void> _askBpm(BuildContext context) async {
    final text = await showDialog<String>(context: context, builder: (_) => _BpmDialog(initial: _fmt(snap.bpm)));
    if (text != null) onSetBpm(text);
  }
}

/// The tempo dialog. It owns its text controller, so the controller outlives the dialog's closing animation.
class _BpmDialog extends StatefulWidget {
  const _BpmDialog({required this.initial});
  final String initial;
  @override
  State<_BpmDialog> createState() => _BpmDialogState();
}

class _BpmDialogState extends State<_BpmDialog> {
  late final TextEditingController controller = TextEditingController(text: widget.initial);

  @override
  void dispose() {
    controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: const Text('Tempo'),
      content: TextField(
        key: const Key('bpm-field'),
        controller: controller,
        autofocus: true,
        keyboardType: const TextInputType.numberWithOptions(decimal: true),
        decoration: const InputDecoration(suffixText: 'BPM', helperText: '20 to 400'),
        onSubmitted: (t) => Navigator.of(context).pop(t),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.of(context).pop(), child: const Text('Cancel')),
        TextButton(key: const Key('bpm-apply'), onPressed: () => Navigator.of(context).pop(controller.text), child: const Text('Set')),
      ],
    );
  }
}
