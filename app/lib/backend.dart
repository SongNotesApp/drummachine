import 'package:drummachine_app/src/rust/api.dart' as api;
import 'package:drummachine_app/src/rust/api.dart' show Snapshot;

export 'package:drummachine_app/src/rust/api.dart' show PadInfo, Snapshot;

/// Everything the UI asks of the engine. The app uses [RustBackend]; widget tests use a fake. Dart holds no audio or project logic.
abstract class DrumBackend {
  Snapshot snapshot();
  void padDown(int pad);
  void padUp(int pad);
  void releaseAll();
  void togglePlay();
  void stop();
  void toggleArm();
  void undoPass();
  void nudgeBpm(int by);
  bool setBpmText(String text);
  void toggleStep(int pad, int step);
  void toggleGate(int pad);
  void toggleFollow(int pad);
  void saveProject();
  void exportMix(String path);
}

/// The real engine, through flutter_rust_bridge's synchronous calls.
class RustBackend implements DrumBackend {
  @override
  Snapshot snapshot() => api.snapshot();
  @override
  void padDown(int pad) => api.padDown(pad: pad);
  @override
  void padUp(int pad) => api.padUp(pad: pad);
  @override
  void releaseAll() => api.releaseAll();
  @override
  void togglePlay() => api.togglePlay();
  @override
  void stop() => api.stop();
  @override
  void toggleArm() => api.toggleArm();
  @override
  void undoPass() => api.undoPass();
  @override
  void nudgeBpm(int by) => api.nudgeBpm(by: by);
  @override
  bool setBpmText(String text) => api.setBpmText(text: text);
  @override
  void toggleStep(int pad, int step) => api.toggleStep(pad: pad, step: step);
  @override
  void toggleGate(int pad) => api.toggleGate(pad: pad);
  @override
  void toggleFollow(int pad) => api.toggleFollow(pad: pad);
  @override
  void saveProject() => api.saveProject();
  @override
  void exportMix(String path) => api.exportMix(path: path);
}
