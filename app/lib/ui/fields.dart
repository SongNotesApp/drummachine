import 'package:drummachine_app/theme/theme.dart';
import 'package:material_ui/material_ui.dart';

/// Asks for a typed value in a dialog that starts with [initial]. Returns the text on Set or Enter, null on Cancel. The engine
/// checks the text and limits it to its range (the status line says so), so Dart holds no rules here. Keys: '$key-field' and
/// '$key-apply'.
Future<String?> askValue(
  BuildContext context, {
  required String key,
  required String title,
  required String initial,
  String suffix = '',
  String helper = '',
  bool text = false,
  bool signed = false,
}) {
  return showDialog<String>(
    context: context,
    builder: (_) => _ValueDialog(keyName: key, title: title, initial: initial, suffix: suffix, helper: helper, text: text, signed: signed),
  );
}

/// A value shown as tappable text: a tap asks for a typed value (see [askValue]).
class TypedValue extends StatelessWidget {
  const TypedValue({
    super.key,
    required this.keyName,
    required this.title,
    required this.value,
    required this.onTyped,
    this.suffix = '',
    this.helper = '',
    this.text = false,
    this.signed = false,
    this.style,
    this.enabled = true,
  });
  final String keyName, title, value, suffix, helper;
  final bool text, signed, enabled;
  final TextStyle? style;
  final void Function(String) onTyped;

  @override
  Widget build(BuildContext context) {
    return InkWell(
      key: Key(keyName),
      onTap: enabled
          ? () async {
              final t = await askValue(context, key: keyName, title: title, initial: value, suffix: suffix, helper: helper, text: text, signed: signed);
              if (t != null) onTyped(t);
            }
          : null,
      borderRadius: BorderRadius.circular(6),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
        decoration: BoxDecoration(border: Border.all(color: kLine), borderRadius: BorderRadius.circular(6)),
        child: Tooltip(
          message: suffix.isEmpty ? value : '$value $suffix',
          child: Text(suffix.isEmpty ? value : '$value $suffix', overflow: TextOverflow.ellipsis, style: style ?? const TextStyle(fontSize: 16)),
        ),
      ),
    );
  }
}

/// The dialog owns its text controller, so the controller outlives the dialog's closing animation.
class _ValueDialog extends StatefulWidget {
  const _ValueDialog({required this.keyName, required this.title, required this.initial, required this.suffix, required this.helper, required this.text, required this.signed});
  final String keyName, title, initial, suffix, helper;
  final bool text, signed;
  @override
  State<_ValueDialog> createState() => _ValueDialogState();
}

class _ValueDialogState extends State<_ValueDialog> {
  late final TextEditingController controller = TextEditingController(text: widget.initial);

  @override
  void dispose() {
    controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      title: Text(widget.title),
      content: SizedBox(
        width: 360,
        child: TextField(
        key: Key('${widget.keyName}-field'),
        controller: controller,
        autofocus: true,
        keyboardType: widget.text ? TextInputType.text : TextInputType.numberWithOptions(decimal: true, signed: widget.signed),
        decoration: InputDecoration(suffixText: widget.suffix.isEmpty ? null : widget.suffix, helperText: widget.helper.isEmpty ? null : widget.helper),
        onSubmitted: (t) => Navigator.of(context).pop(t),
        ),
      ),
      actions: [
        TextButton(onPressed: () => Navigator.of(context).pop(), child: const Text('Cancel')),
        TextButton(key: Key('${widget.keyName}-apply'), onPressed: () => Navigator.of(context).pop(controller.text), child: const Text('Set')),
      ],
    );
  }
}

/// A short number for a field: whole numbers without a point, others as they are.
String numberText(double v) => v == v.roundToDouble() ? v.toStringAsFixed(0) : v.toString();
