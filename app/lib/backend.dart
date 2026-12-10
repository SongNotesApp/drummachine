import 'dart:typed_data';

import 'package:drummachine_app/src/rust/api.dart' as api;
import 'package:drummachine_app/src/rust/api.dart'
    show
        ArrangementInfo,
        ClipInfo,
        LoopRangeInfo,
        PadDetail,
        PassBlock,
        SavedInfo,
        Snapshot;

export 'package:drummachine_app/src/rust/api.dart'
    show
        ArrangementInfo,
        ClipInfo,
        DivisionInfo,
        LoopRangeInfo,
        PadDetail,
        PadInfo,
        ParamInfo,
        PassBlock,
        PluginInfo,
        SavedInfo,
        Snapshot;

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

  /// Clones bar [bar] (from 0) onto the end as a new last bar (Bars grows by one, up to 16; undoable).
  void cloneBar(int bar);

  /// Picks bar [bar] (from 0) as the section, or lets go of it; with [extend] the section stretches to it from the bar picked first.
  void pickBar(int bar, {bool extend = false});

  /// Moves the picked section [by] bars (negative is earlier); it stays picked (undoable).
  void moveBarSection(int by);

  /// Saves the picked section to the bank as a loop of its own (undoable).
  void saveBarSection();

  /// Deletes the picked section; later bars move up (undoable).
  void deleteBarSection();

  /// Lets go of the picked section.
  void clearBarSection();

  /// Picks the steps from [from] to [to] (from 0, through the loop, on the strip's grid) for a shorter loop; the one picked step
  /// again lets go.
  void pickSteps(int from, int to);

  /// Saves the picked steps to the bank as a shorter loop, exactly that long (undoable).
  void saveStepSection();
  void toggleGate(int pad);
  void toggleFollow(int pad);

  /// Holds pad [pad] on (or lets it go) to hear it while its plugins are edited; a plugin change on a held pad retriggers it.
  void setAudition(int pad, bool on);
  void saveProject();

  /// The file name the save picker offers: `<project>.songnotes` for "project", `<project>.wav` for "wav", or `<pad>.wav` with [pad].
  String suggestedFileName(String kind, {int? pad});

  /// The project as one `.songnotes` file's bytes; empty when it cannot be made (the message says why).
  Uint8List projectFile();

  /// Opens a `.songnotes` file's bytes in place of the project. False, and nothing changed, when it is not one (the message says why).
  bool openProjectFile(Uint8List bytes, String name);

  /// The mix, or pad [pad]'s processed sound, as WAV bytes; empty when it cannot be rendered.
  Uint8List exportBytes({int? pad});

  /// Shows [text] as the message.
  void showMessage(String text);

  // The phone panels (P7).

  /// Takes back the newest change of any kind; false when there is nothing to undo.
  bool undo();
  void nudgeBars(int by);
  List<String> resolutions();
  void setResolution(String name);

  /// Types a value into `field` ("tempo", "bars", "latency", "pads", "name" for pad [pad], "param" for setting [name] of the plugin
  /// at [index] on pad [pad]). False when the text is not a value; the message says why.
  bool typeValue(
    String field,
    String text, {
    int pad = 0,
    int index = 0,
    String name = '',
  });
  int? addPad();
  void removePad(int pad);
  PadDetail? padDetail(int pad);
  List<String> pluginIds();
  void addPlugin(int pad, String id);
  void removePlugin(int pad, int index);
  void movePlugin(int pad, int from, int to);
  void toggleBypass(int pad, int index);
  void setParamNumber(int pad, int index, String name, double value);
  void setParamOn(int pad, int index, String name, bool on);
  void setParamChoice(int pad, int index, String name, String choice);
  List<PassBlock> timeline();
  void togglePassMuted(int id);
  void deletePass(int id);

  /// Selects a pass (it plays alone and the loop strip shows it and edits it); the selected one again, or null, clears it.
  void selectPass(int? id);

  /// What plays: "loop", "newest", "song" or "arrangement".
  void setView(String view);

  // The loop bank and the arrangement (R2b).
  List<SavedInfo> bank();

  /// Saves the loop strip to the bank (an empty name gets "Loop N").
  void saveLoop(String name);
  void renameSaved(int id, String name);
  void deleteSaved(int id);

  /// A tap on a saved loop: while recording it goes into the recording from the next bar, else it loads onto the loop strip.
  void clickSaved(int id);
  void arrangeSaved(int id);
  List<ClipInfo> arrangement();

  /// How clips snap (steps per bar), the divisions to choose from, and the arrangement's exact length as words.
  ArrangementInfo arrangementInfo();

  /// Sets the steps per bar clips snap to (1 is whole bars).
  void setArrangementDivision(int steps);

  /// What a loop range dragged from [start] to [end] ticks (3840 a bar, any order) would be: snapped to the division, with the
  /// desktop's words for it ("Loop bar 2 to bar 2 + 1/12"). Changes nothing.
  LoopRangeInfo arrangementLoopPreview(int start, int end);

  /// Sets the arrangement's loop range (snapped to the division) and turns it on.
  void setArrangementLoop(int start, int end);

  /// Turns the arrangement's loop on or off, keeping its range (with none set, four bars from the playhead's bar).
  void toggleArrangementLoop();

  /// Takes the arrangement's loop range away.
  void clearArrangementLoop();

  /// Moves clip [index] to start [at] ticks in (3840 a bar); the engine snaps it to the division.
  void moveClipTo(int index, int at);

  /// Moves clip [index] by [steps] of the division (left when negative).
  void nudgeClipSteps(int index, int steps);
  void nudgeClip(int index, int bars);
  void removeClip(int index);
  void newProject();
  List<String> stockNames();
  int? addStockPad(String name);
  int? addPadFromPath(String path);
  void clearArrangement();
  void clearBank();

  /// Moves the saved loop [id] so it sits at index [to] in the bank (0 is first).
  void moveSaved(int id, int to);

  /// Seeks the playhead to [beats] from the start of what is playing, snapped to a beat, or to a bar when [toBar].
  void seekBeats(double beats, {bool toBar = false});
  String collabStatus();

  /// The small version text (`v1.0.1 · 1a2b3c4`) and its About text, stamped when the Rust side was built.
  String versionLabel();
  String versionAbout();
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
  void cloneBar(int bar) => api.cloneBar(bar: bar);
  @override
  void pickBar(int bar, {bool extend = false}) =>
      api.pickBar(bar: bar, extend: extend);
  @override
  void moveBarSection(int by) => api.moveBarSection(by: by);
  @override
  void saveBarSection() => api.saveBarSection();
  @override
  void deleteBarSection() => api.deleteBarSection();
  @override
  void clearBarSection() => api.clearBarSection();
  @override
  void pickSteps(int from, int to) => api.pickSteps(from: from, to: to);
  @override
  void saveStepSection() => api.saveStepSection();
  @override
  void toggleGate(int pad) => api.toggleGate(pad: pad);
  @override
  void toggleFollow(int pad) => api.toggleFollow(pad: pad);
  @override
  void setAudition(int pad, bool on) => api.setAudition(pad: pad, held: on);
  @override
  void saveProject() => api.saveProject();
  @override
  String suggestedFileName(String kind, {int? pad}) =>
      api.suggestedFileName(kind: kind, pad: pad);
  @override
  Uint8List projectFile() => api.projectFile();
  @override
  bool openProjectFile(Uint8List bytes, String name) =>
      api.openProjectFile(bytes: bytes, name: name);
  @override
  Uint8List exportBytes({int? pad}) => api.exportBytes(pad: pad);
  @override
  void showMessage(String text) => api.showMessage(text: text);
  @override
  bool undo() => api.undo();
  @override
  void nudgeBars(int by) => api.nudgeBars(by: by);
  @override
  List<String> resolutions() => api.resolutions();
  @override
  void setResolution(String name) => api.setResolution(name: name);
  @override
  bool typeValue(
    String field,
    String text, {
    int pad = 0,
    int index = 0,
    String name = '',
  }) => api.typeValue(
    field: field,
    pad: pad,
    index: index,
    name: name,
    text: text,
  );
  @override
  int? addPad() => api.addPad();
  @override
  void removePad(int pad) => api.removePad(pad: pad);
  @override
  PadDetail? padDetail(int pad) => api.padDetail(pad: pad);
  @override
  List<String> pluginIds() => api.pluginIds();
  @override
  void addPlugin(int pad, String id) => api.addPlugin(pad: pad, id: id);
  @override
  void removePlugin(int pad, int index) =>
      api.removePlugin(pad: pad, index: index);
  @override
  void movePlugin(int pad, int from, int to) =>
      api.movePlugin(pad: pad, from: from, to: to);
  @override
  void toggleBypass(int pad, int index) =>
      api.toggleBypass(pad: pad, index: index);
  @override
  void setParamNumber(int pad, int index, String name, double value) =>
      api.setParamNumber(pad: pad, index: index, name: name, value: value);
  @override
  void setParamOn(int pad, int index, String name, bool on) =>
      api.setParamOn(pad: pad, index: index, name: name, on_: on);
  @override
  void setParamChoice(int pad, int index, String name, String choice) =>
      api.setParamChoice(pad: pad, index: index, name: name, choice: choice);
  @override
  List<PassBlock> timeline() => api.timeline();
  @override
  void togglePassMuted(int id) => api.togglePassMuted(id: id);
  @override
  void deletePass(int id) => api.deletePass(id: id);
  @override
  void selectPass(int? id) => api.selectPass(id: id);
  @override
  void setView(String view) => api.setView(view: view);
  @override
  String collabStatus() => api.collabStatus();
  @override
  String versionLabel() => api.versionLabel();
  @override
  String versionAbout() => api.versionAbout();
  @override
  List<SavedInfo> bank() => api.bank();
  @override
  void saveLoop(String name) => api.saveLoop(name: name);
  @override
  void renameSaved(int id, String name) => api.renameSaved(id: id, name: name);
  @override
  void deleteSaved(int id) => api.deleteSaved(id: id);
  @override
  void clickSaved(int id) => api.clickSaved(id: id);
  @override
  void arrangeSaved(int id) => api.arrangeSaved(id: id);
  @override
  List<ClipInfo> arrangement() => api.arrangement();
  @override
  ArrangementInfo arrangementInfo() => api.arrangementInfo();
  @override
  void setArrangementDivision(int steps) =>
      api.setArrangementDivision(steps: steps);
  @override
  LoopRangeInfo arrangementLoopPreview(int start, int end) =>
      api.arrangementLoopPreview(start: start, end: end);
  @override
  void setArrangementLoop(int start, int end) =>
      api.setArrangementLoop(start: start, end: end);
  @override
  void toggleArrangementLoop() => api.toggleArrangementLoop();
  @override
  void clearArrangementLoop() => api.clearArrangementLoop();
  @override
  void moveClipTo(int index, int at) => api.moveClipTo(index: index, at: at);
  @override
  void nudgeClipSteps(int index, int steps) =>
      api.nudgeClipSteps(index: index, steps: steps);
  @override
  void nudgeClip(int index, int bars) =>
      api.nudgeClip(index: index, bars: bars);
  @override
  void removeClip(int index) => api.removeClip(index: index);
  @override
  void newProject() => api.newProject();
  @override
  List<String> stockNames() => api.stockNames();
  @override
  int? addStockPad(String name) => api.addStockPad(name: name);
  @override
  int? addPadFromPath(String path) => api.addPadFromPath(path: path);
  @override
  void clearArrangement() => api.clearArrangement();
  @override
  void clearBank() => api.clearBank();
  @override
  void moveSaved(int id, int to) => api.moveSaved(id: id, to: to);
  @override
  void seekBeats(double beats, {bool toBar = false}) =>
      api.seekBeats(beats: beats, toBar: toBar);
}
