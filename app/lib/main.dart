import 'package:flutter/widgets.dart';
import 'package:drummachine_app/app.dart';
import 'package:drummachine_app/backend.dart';
import 'package:drummachine_app/src/rust/api.dart' as api;
import 'package:drummachine_app/src/rust/frb_generated.dart';
import 'package:path_provider/path_provider.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  final dir = await getApplicationSupportDirectory();
  String audio;
  try {
    audio = api.startEngine(filesDir: dir.path, silent: false);
  } catch (e) {
    audio = 'ERROR $e';
  }
  // ignore: avoid_print
  print('DM engine: $audio');
  runApp(DrumApp(backend: RustBackend(), exportDir: dir.path));
}
