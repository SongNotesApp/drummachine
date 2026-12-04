import 'package:drummachine_app/theme/theme.dart';
import 'package:material_ui/material_ui.dart';

/// A themed scrollbar that is visible while [child] overflows, and hidden when the content fits.
///
/// [builder] receives the controller that both the [Scrollbar] and the scroll view must share.
class ThemedScroll extends StatefulWidget {
  const ThemedScroll({
    super.key,
    required this.builder,
    this.axis = Axis.vertical,
    this.controller,
  });

  final Widget Function(ScrollController controller) builder;
  final Axis axis;
  final ScrollController? controller;

  @override
  State<ThemedScroll> createState() => _ThemedScrollState();
}

class _ThemedScrollState extends State<ThemedScroll> {
  ScrollController? _owned;

  ScrollController get _controller => widget.controller ?? _owned!;

  @override
  void initState() {
    super.initState();
    if (widget.controller == null) {
      _owned = ScrollController();
    }
  }

  @override
  void dispose() {
    _owned?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Scrollbar(
      controller: _controller,
      thumbVisibility: true,
      trackVisibility: true,
      // Visible when content overflows. Not a drag target on the phone, so it never covers a clip, a ruler or a step.
      interactive: false,
      thickness: 8,
      radius: const Radius.circular(4),
      scrollbarOrientation: widget.axis == Axis.horizontal
          ? ScrollbarOrientation.bottom
          : ScrollbarOrientation.right,
      child: widget.builder(_controller),
    );
  }
}
