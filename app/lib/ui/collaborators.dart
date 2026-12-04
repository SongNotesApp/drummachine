import 'package:drummachine_app/theme/theme.dart';
import 'package:material_ui/material_ui.dart';

/// The collaborators panel: who is in the session, with your monitor mix for each. On the phone the drum machine does not join
/// sessions yet, so the panel says so (from the engine) instead of showing an empty list as if nobody were there. Opened from the
/// people chip, never from a swipe at the screen edge (Android's back gesture lives there).
class CollaboratorsPanel extends StatelessWidget {
  const CollaboratorsPanel({super.key, required this.status, this.onClose});
  final String status;
  final VoidCallback? onClose;

  @override
  Widget build(BuildContext context) {
    return Material(
      key: const Key('collaborators'),
      color: kPanel,
      elevation: 12,
      child: SafeArea(
        left: false,
        child: Padding(
          padding: const EdgeInsets.all(12),
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            Row(children: [
              const Icon(Icons.people),
              const SizedBox(width: 8),
              const Expanded(child: Text('Collaborators', maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 18, fontWeight: FontWeight.w600))),
              if (onClose != null) IconButton(key: const Key('collaborators-close'), onPressed: onClose, icon: const Icon(Icons.close), tooltip: 'Close'),
            ]),
            const SizedBox(height: 8),
            Text(status, key: const Key('collab-status'), style: const TextStyle(color: kTextDim)),
            const SizedBox(height: 12),
            const Text(
              'In a session each collaborator gets a row here with their mode and delay, volume, mute, solo and trim for your own monitor mix. '
              'Roles, links and permissions stay in the collab app.',
              style: TextStyle(fontSize: 12, color: kTextDim),
            ),
          ]),
        ),
      ),
    );
  }
}
