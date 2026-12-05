import 'package:drummachine_app/theme/theme.dart';
import 'package:drummachine_app/ui/scroll.dart';
import 'package:material_ui/material_ui.dart';
import 'package:drummachine_app/backend.dart';
import 'package:drummachine_app/ui/fields.dart';

/// The compact transport: play, stop, record, undo, panic, the tempo and the loop's bars (tap the number to type one, or − and +),
/// the steps per bar, the people chip and a menu. A bar across the top in portrait and on tablets, a rail on the left in landscape.
/// While the screen is locked only Panic and Unlock answer (the pads stay live).
class TransportBar extends StatelessWidget {
  const TransportBar({
    super.key,
    required this.be,
    required this.snap,
    required this.act,
    required this.onExport,
    required this.onSave,
    required this.onOpen,
    required this.editPads,
    required this.onEditPads,
    required this.onPeople,
    required this.locked,
    required this.onLock,
    this.vertical = false,
  });
  final DrumBackend be;
  final Snapshot snap;

  /// Runs a command and redraws.
  final void Function(void Function()) act;
  final VoidCallback onExport, onEditPads, onPeople;

  /// Save project and Open project go through the system file picker.
  final Future<void> Function() onSave, onOpen;
  final bool editPads, locked, vertical;
  final void Function(bool) onLock;

  @override
  Widget build(BuildContext context) {
    final controls = <Widget>[
      IconButton.filledTonal(
        key: const Key('play'),
        onPressed: () => act(be.togglePlay),
        icon: Icon(snap.playing ? Icons.pause : Icons.play_arrow),
        tooltip: snap.playing ? 'Pause' : 'Play',
      ),
      IconButton.filledTonal(
        key: const Key('stop'),
        onPressed: () => act(be.stop),
        icon: const Icon(Icons.stop),
        tooltip: 'Stop',
      ),
      IconButton.filledTonal(
        key: const Key('rec'),
        onPressed: () => act(be.toggleArm),
        icon: Icon(
          Icons.fiber_manual_record,
          color: snap.recording ? kRec : (snap.armed ? kMagenta : null),
        ),
        tooltip: snap.armed ? 'Disarm' : 'Arm recording',
      ),
      IconButton.filledTonal(
        key: const Key('undo'),
        onPressed: snap.undoLabel.isEmpty ? null : () => act(() => be.undo()),
        icon: const Icon(Icons.undo),
        tooltip: snap.undoLabel.isEmpty
            ? 'Nothing to undo'
            : 'Undo ${snap.undoLabel}',
      ),
      // Each group wraps as one unit, so the minus, the number and the plus never split across lines.
      _group([
        IconButton(
          key: const Key('bpm-'),
          onPressed: () => act(() => be.nudgeBpm(-1)),
          icon: const Icon(Icons.remove),
          tooltip: 'Slower',
        ),
        TypedValue(
          keyName: 'bpm',
          title: 'Tempo',
          value: numberText(snap.bpm),
          suffix: 'BPM',
          helper: '20 to 400',
          style: TextStyle(fontSize: vertical ? 15 : 18),
          onTyped: (t) => act(() => be.setBpmText(t)),
        ),
        IconButton(
          key: const Key('bpm+'),
          onPressed: () => act(() => be.nudgeBpm(1)),
          icon: const Icon(Icons.add),
          tooltip: 'Faster',
        ),
      ]),
      _group([
        IconButton(
          key: const Key('bars-'),
          onPressed: () => act(() => be.nudgeBars(-1)),
          icon: const Icon(Icons.remove),
          tooltip: 'One bar fewer',
        ),
        TypedValue(
          keyName: 'bars',
          title: 'Loop length',
          value: '${snap.bars}',
          suffix: snap.bars == 1 ? 'bar' : 'bars',
          helper: '1 to 16 bars',
          onTyped: (t) => act(() => be.typeValue('bars', t)),
        ),
        IconButton(
          key: const Key('bars+'),
          onPressed: () => act(() => be.nudgeBars(1)),
          icon: const Icon(Icons.add),
          tooltip: 'One bar more',
        ),
      ]),
      PopupMenuButton<String>(
        key: const Key('resolution'),
        tooltip: 'Steps per bar',
        initialValue: snap.resolution,
        onSelected: (g) => act(() => be.setResolution(g)),
        itemBuilder: (_) => [
          for (final g in be.resolutions())
            PopupMenuItem(key: Key('resolution-$g'), value: g, child: Text(g)),
        ],
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 10),
          child: Text(
            '${snap.resolution.isEmpty ? 'steps' : snap.resolution} ▾',
            style: const TextStyle(fontSize: 16),
          ),
        ),
      ),
      if (!vertical)
        ActionChip(
          key: const Key('people'),
          avatar: const Icon(Icons.people, size: 18),
          label: const Text('People'),
          onPressed: onPeople,
        ),
      if (editPads)
        InputChip(
          key: const Key('editing'),
          label: const Text('Editing pads'),
          onDeleted: onEditPads,
        ),
    ];
    // On the rail the people button sits up top with Panic and the menu, where it is always in reach.
    final always = <Widget>[
      if (vertical)
        IconButton(
          key: const Key('people'),
          onPressed: onPeople,
          icon: const Icon(Icons.people),
          tooltip: 'Collaborators',
        ),
      IconButton.filled(
        key: const Key('panic'),
        onPressed: () => act(() {
          be.releaseAll();
          be.stop();
        }),
        icon: const Icon(Icons.volume_off),
        tooltip: 'Panic: all sound off',
      ),
      if (locked)
        IconButton.filledTonal(
          key: const Key('unlock'),
          onPressed: () => onLock(false),
          icon: const Icon(Icons.lock),
          tooltip: 'Unlock',
        )
      else
        PopupMenuButton<String>(
          key: const Key('menu'),
          onSelected: (v) => _menu(context, v),
          itemBuilder: (_) => _items(),
        ),
    ];
    final wrap = AbsorbPointer(
      absorbing: locked,
      child: Opacity(
        opacity: locked ? 0.4 : 1,
        child: Wrap(
          direction: vertical ? Axis.vertical : Axis.horizontal,
          crossAxisAlignment: WrapCrossAlignment.center,
          spacing: 4,
          runSpacing: 2,
          children: controls,
        ),
      ),
    );
    if (vertical) {
      return SizedBox(
        width: 188,
        child: Column(
          children: [
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: always,
            ),
            Expanded(
              child: ThemedScroll(
                builder: (scroll) => SingleChildScrollView(
                  controller: scroll,
                  child: Padding(
                    padding: const EdgeInsets.only(left: 4),
                    child: wrap,
                  ),
                ),
              ),
            ),
          ],
        ),
      );
    }
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 4, 4, 0),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Expanded(child: wrap),
          ...always,
        ],
      ),
    );
  }

  static Widget _group(List<Widget> children) =>
      Row(mainAxisSize: MainAxisSize.min, children: children);

  List<PopupMenuEntry<String>> _items() => [
    const PopupMenuItem(
      key: Key('menu-new'),
      value: 'new',
      child: Text('New project'),
    ),
    const PopupMenuItem(
      key: Key('menu-open'),
      value: 'open',
      child: Text('Open project…'),
    ),
    const PopupMenuItem(
      key: Key('menu-save'),
      value: 'save',
      child: Text('Save project…'),
    ),
    const PopupMenuItem(
      key: Key('menu-export'),
      value: 'export',
      child: Text('Export mix (WAV)…'),
    ),
    const PopupMenuDivider(),
    CheckedPopupMenuItem(
      key: const Key('menu-edit'),
      value: 'edit',
      checked: editPads,
      child: const Text('Edit pads'),
    ),
    PopupMenuItem(
      key: const Key('menu-add-pad'),
      value: 'add',
      enabled: snap.pads.length < snap.maxPads,
      child: const Text('Add a pad'),
    ),
    PopupMenuItem(
      key: const Key('menu-add-stock'),
      value: 'stock',
      enabled: snap.pads.length < snap.maxPads,
      child: const Text('Add a stock sound'),
    ),
    const PopupMenuItem(
      key: Key('menu-clear-arrangement'),
      value: 'clear-arrangement',
      child: Text('Clear arrangement'),
    ),
    const PopupMenuItem(
      key: Key('menu-clear-bank'),
      value: 'clear-bank',
      child: Text('Clear loop bank'),
    ),
    PopupMenuItem(
      key: const Key('menu-pads'),
      value: 'pads',
      child: Text('Pad count (${snap.pads.length})…'),
    ),
    PopupMenuItem(
      key: const Key('menu-latency'),
      value: 'latency',
      child: Text('Recording delay (${numberText(snap.latencyMs)} ms)…'),
    ),
    const PopupMenuDivider(),
    for (final (v, label) in [
      ('loop', 'Play the loop'),
      ('newest', 'Play the newest pass'),
      ('song', 'Play the song'),
      ('arrangement', 'Play the arrangement'),
    ])
      CheckedPopupMenuItem(
        value: 'view-$v',
        checked: snap.view == v,
        child: Text(label),
      ),
    const PopupMenuDivider(),
    const PopupMenuItem(
      key: Key('menu-lock'),
      value: 'lock',
      child: Text('Lock screen (pads and Panic stay live)'),
    ),
  ];

  Future<void> _menu(BuildContext context, String v) async {
    switch (v) {
      case 'save':
        await onSave();
      case 'open':
        await onOpen();
      case 'export':
        onExport();
      case 'edit':
        onEditPads();
      case 'add':
        act(() => be.addPad());
      case 'new':
        if (snap.dirty) {
          final ok = await showDialog<bool>(
            context: context,
            builder: (_) => AlertDialog(
              title: const Text('Start a new project?'),
              content: const Text('The current project has unsaved changes.'),
              actions: [
                TextButton(
                  onPressed: () => Navigator.pop(context, false),
                  child: const Text('Cancel'),
                ),
                TextButton(
                  key: const Key('confirm-new'),
                  onPressed: () => Navigator.pop(context, true),
                  child: const Text('Start new'),
                ),
              ],
            ),
          );
          if (ok != true) return;
        }
        act(be.newProject);
      case 'stock':
        final names = be.stockNames();
        final name = await showDialog<String>(
          context: context,
          builder: (_) => SimpleDialog(
            title: const Text('Stock sound'),
            children: [
              for (final n in names)
                SimpleDialogOption(
                  key: Key('stock-$n'),
                  onPressed: () => Navigator.pop(context, n),
                  child: Text(n),
                ),
            ],
          ),
        );
        if (name != null) act(() => be.addStockPad(name));
      case 'clear-arrangement':
        final ok = await showDialog<bool>(
          context: context,
          builder: (_) => AlertDialog(
            title: const Text('Clear the arrangement?'),
            content: const Text(
              'Every clip is removed. Undo brings them back.',
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(context, false),
                child: const Text('Cancel'),
              ),
              TextButton(
                key: const Key('confirm-clear-arrangement'),
                onPressed: () => Navigator.pop(context, true),
                child: const Text('Clear arrangement'),
              ),
            ],
          ),
        );
        if (ok == true) act(be.clearArrangement);
      case 'clear-bank':
        final okBank = await showDialog<bool>(
          context: context,
          builder: (_) => AlertDialog(
            title: const Text('Clear the loop bank?'),
            content: const Text(
              'This also clears the arrangement (every saved loop and every clip). Undo brings them back.',
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(context, false),
                child: const Text('Cancel'),
              ),
              TextButton(
                key: const Key('confirm-clear-bank'),
                onPressed: () => Navigator.pop(context, true),
                child: const Text('Clear bank'),
              ),
            ],
          ),
        );
        if (okBank == true) act(be.clearBank);
      case 'lock':
        onLock(true);
      case 'pads':
        final t = await askValue(
          context,
          key: 'pads',
          title: 'Pad count',
          initial: '${snap.pads.length}',
          helper:
              '0 to ${snap.maxPads}; fewer removes pads from the end (Undo brings them back)',
        );
        if (t != null) act(() => be.typeValue('pads', t));
      case 'latency':
        final t = await askValue(
          context,
          key: 'latency',
          title: 'Recording delay',
          initial: numberText(snap.latencyMs),
          suffix: 'ms',
          helper: '0 to 500 ms, taken off each recorded press',
        );
        if (t != null) act(() => be.typeValue('latency', t));
      default:
        if (v.startsWith('view-')) act(() => be.setView(v.substring(5)));
    }
  }
}
