import 'dart:io' show Platform;

import 'package:flutter/semantics.dart';
import 'package:flutter/widgets.dart';
import 'package:drummachine_app/app.dart';
import 'package:drummachine_app/backend.dart';
import 'package:drummachine_app/src/rust/api.dart' as api;
import 'package:drummachine_app/src/rust/frb_generated.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart' show ExternalLibrary;
import 'package:path_provider/path_provider.dart';

/// Builds for the headless check (scripts/android/run-phone.sh) turn semantics on, so uiautomator can see the widgets.
const _semantics = bool.fromEnvironment('DM_SEMANTICS');

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  if (_semantics) SemanticsBinding.instance.ensureSemantics();
  // iOS links the Rust library into the app itself (-force_load in the pod), so its symbols are in the process; the default loader
  // looks for a dynamic framework that does not exist and the app would stop at start.
  await RustLib.init(externalLibrary: Platform.isIOS ? ExternalLibrary.process(iKnowHowToUseIt: true) : null);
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
