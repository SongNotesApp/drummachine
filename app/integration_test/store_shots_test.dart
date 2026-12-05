// Store screenshots, driven through the real app and the real Rust engine with demo data only.
//   scripts/store-shots/android.sh   (headless emulator)      scripts/store-shots/ios.sh   (iOS Simulator)
// Shots are written by test_driver/integration_test.dart to $SHOTS_OUT. The same test runs on phones and tablets.
import 'dart:io';

import 'package:drummachine_app/main.dart' as app;
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';

void main() {
  final binding = IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  testWidgets('store screenshots', (tester) async {
    Future<void> wait([int ms = 500]) => tester.pump(Duration(milliseconds: ms));
    Future<void> shot(String name) async {
      await wait(500);
      await binding.takeScreenshot(name);
    }

    Finder key(String k) => find.byKey(Key(k));
    Future<void> tap(Finder f, [int ms = 400]) async {
      if (f.evaluate().isEmpty) return; // e.g. no Bank tab on a tablet: both pages show
      await tester.tap(f.first, warnIfMissed: false);
      await wait(ms);
    }

    Finder prefix(String p) => find.byWidgetPredicate((w) => w.key is ValueKey<String> && (w.key! as ValueKey<String>).value.startsWith(p));
    Finder pad(String name) {
      for (var i = 0; i < 32; i++) {
        final f = find.descendant(of: key('pad-$i'), matching: find.text(name));
        if (f.evaluate().isNotEmpty) return key('pad-$i');
      }
      throw StateError('no pad named $name');
    }

    Future<void> record(List<(String, int)> hits) async {
      await tap(key('rec'));
      await tap(key('play'), 200);
      for (final (name, gap) in hits) {
        await tester.tap(pad(name), warnIfMissed: false);
        await wait(gap);
      }
      await wait(1500);
      await tap(key('play'), 800); // pause: the pass is kept
      await tap(key('rec'));
      await tap(key('stop'), 800);
    }

    app.main();
    for (var i = 0; i < 80 && key('pad-0').evaluate().isEmpty; i++) {
      await wait();
    }
    if (!kIsWeb && Platform.isAndroid) await binding.convertFlutterSurfaceToImage();
    await wait(1000);

    // 1. the pads and the loop: 112 BPM, two bars
    for (var i = 0; i < 12; i++) {
      await tap(key('bpm+'), 120);
    }
    await tap(key('bars+'));
    await shot('01-pads-and-loop');

    // 2. two recorded passes on the timeline
    const beat = 480;
    await record([
      for (var b = 0; b < 2; b++) ...[('Kick', beat), ('Hat', beat), ('Snare', beat), ('Hat', beat)],
    ]);
    await record([
      for (var b = 0; b < 2; b++) ...[('Clap', beat * 2), ('Open hat', beat * 2)],
    ]);
    await shot('02-recorded-passes');

    // 3. a pass selected: the strip edits just that pass
    await tap(prefix('pass-').evaluate().isEmpty ? find.textContaining(' hits') : prefix('pass-'));
    await shot('03-pass-selected');
    await tap(find.textContaining('(selected)'));

    // 4. the pad sheet with a plugin
    await tester.longPress(pad('Snare'));
    await wait(900);
    await tap(key('add-plugin'));
    await tap(prefix('add-weirdnet.').evaluate().isEmpty ? find.text('pitch') : find.byKey(const Key('add-weirdnet.pitch')));
    await shot('04-pad-sheet');
    await tap(key('sheet-close'), 800);

    // 5. the bank and the arrangement
    await tap(find.text('Bank'));
    await tap(key('bank-save'));
    await tap(key('bars+'));
    await tap(key('bank-save'));
    await tap(prefix('saved-arrange-'));
    await tap(prefix('saved-arrange-').last);
    await shot('05-bank-and-arrangement');
  });
}
