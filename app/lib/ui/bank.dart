import 'package:material_ui/material_ui.dart';
import 'package:drummachine_app/backend.dart';
import 'package:drummachine_app/ui/fields.dart';

/// The loop bank and the arrangement (R2b), the third page under the pads. Save loop copies the loop strip into the bank. A tap on
/// a saved loop loads it onto the strip, or, while recording, puts it into the recording from the next bar (mixed with what
/// plays). + lines it up at the end of the arrangement; a tap on a clip moves it a bar either way or removes it. Every change
/// can be undone and is saved with the project.
class BankPage extends StatelessWidget {
  const BankPage({
    super.key,
    required this.bank,
    required this.clips,
    required this.recording,
    required this.arrangementPlays,
    required this.onSave,
    required this.onTap,
    required this.onArrange,
    required this.onDelete,
    required this.onRename,
    required this.onNudge,
    required this.onRemoveClip,
    required this.onPlayArrangement,
  });
  final List<SavedInfo> bank;
  final List<ClipInfo> clips;
  final bool recording, arrangementPlays;
  final VoidCallback onSave, onPlayArrangement;
  final void Function(int id) onTap, onArrange, onDelete;
  final void Function(int id, String name) onRename;
  final void Function(int index, int by) onNudge;
  final void Function(int index) onRemoveClip;

  @override
  Widget build(BuildContext context) {
    final used = clips.fold<int>(0, (m, c) => c.bar + c.bars > m ? c.bar + c.bars : m);
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 4, 8, 0),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Row(children: [
          Expanded(child: Text(recording ? 'Loop bank · tap to put into the recording' : 'Loop bank', overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 12, color: Colors.white70))),
          TextButton.icon(key: const Key('bank-save'), onPressed: onSave, icon: const Icon(Icons.save_alt, size: 16), label: const Text('Save loop')),
        ]),
        Expanded(
          flex: 3,
          child: bank.isEmpty
              ? const Center(child: Text('Save the loop strip here, then tap a saved loop to load it or to put it into a recording', textAlign: TextAlign.center, style: TextStyle(fontSize: 12, color: Colors.white38)))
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
                              decoration: BoxDecoration(color: recording ? const Color(0xFF5A2A2A) : const Color(0xFF2B303B), borderRadius: BorderRadius.circular(6)),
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
        Row(children: [
          Expanded(child: Text(clips.isEmpty ? 'Arrangement: empty' : 'Arrangement · $used bar${used == 1 ? '' : 's'}', overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 12, color: Colors.white70))),
          TextButton.icon(
            key: const Key('play-arrangement'),
            onPressed: clips.isEmpty ? null : onPlayArrangement,
            icon: Icon(arrangementPlays ? Icons.check : Icons.queue_music, size: 16),
            label: const Text('Plays'),
          ),
        ]),
        SizedBox(
          height: 40,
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
                      child: InkWell(
                        key: Key('clip-${c.index}'),
                        onTap: () => _clipActions(context, c),
                        child: Container(
                          padding: const EdgeInsets.all(4),
                          decoration: BoxDecoration(color: const Color(0xFF6A4FB0), borderRadius: BorderRadius.circular(6), border: Border.all(color: Colors.white24)),
                          child: Text(c.name, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 11)),
                        ),
                      ),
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
