# Handoff

Running notes, newest first.

## 2026-12-10: the phone's arrangement loop range

- Ask (m3talsmith, "please add it"): a loop range control on the phone's arrangement lane, matching the desktop: set a range, move both edges, clear it, turn arrangement looping on and off; snapped to the arrangement's Grid (down to 1/64 and triplets), worded the way the desktop words it, easy to grab, no clash with one-finger scroll or two-finger zoom.
- Session (`loop_range.rs`): the loop range calls took the view that was showing, which on the phone is the loop view most of the time, so the phone could not use them. New calls act on the arrangement's range whatever view plays: `arrangement_loop_range`, `arrangement_loop_preview(start, end)` (what a drag would make: snapped to the division, either order, at least a step, plus its words; changes nothing), `set_arrangement_loop_ticks`, `toggle_arrangement_loop`, `clear_arrangement_loop`; and `clear_loop_range` for the view showing. The snapping is the one the desktop uses (`range_step_in`: the division's step when finer than a bar, else a beat). `loop_range_text(start, end)` is the one place the words "Loop bar 2 to bar 2 + 1/12" are made (the Loop message, the phone's label). A range plays only while the arrangement does, as before.
- Bridge: `ArrangementInfo.loop_range: LoopRangeInfo { set, on, start, end, label }` (ticks, 3840 a bar), `arrangement_loop_preview`, `set_arrangement_loop`, `toggle_arrangement_loop`, `clear_arrangement_loop`. Bindings regenerated (frb 2.13.0).
- Desktop: a × next to the typed loop ends clears the range (it had no clear). Undo brings it back.
- Phone lane (`app/lib/ui/bank.dart`): a 26 dp loop bar over the clips, where the bar numbers are. A drag on it draws a range (from where the finger went down); the range is a band with a grip at each edge. Each edge has a handle 28 dp wide **outside** the edge (and up to 10 dp inside), so a one-step range at any zoom keeps two separate handles and nothing overlaps; dragging inside the band draws a new range. A handle keeps its distance from the finger, can go past the other edge (they swap), and the range is never shorter than a step. While dragging, the label and band come from `arrangement_loop_preview`, so they show what will be set, and the range is set once when the finger lifts (one Undo). Header: a Loop switch (the repeat icon; with no range it makes four bars from the playhead's bar, as on the desktop) and, with a range, a clear. The words ("Loop bar 2 + 1/12 to bar 3", with "· off" when it is off) sit over the right of the loop bar, so they cost no height.
- No clashes: only the loop bar and the handles take a drag, so one finger on the clips, the empty lane or the playhead handle scrolls, drags a clip or scrubs as before; a tap on the loop bar still seeks. A second finger turns whatever the first was doing on the bar or a handle into a zoom and sets nothing. Zoom (spread in, pinch out, `kPinchZoomsIn = false`) works with a range set. Handle widths are in dp, not bars, so they are the same at 0.5x and 64x.
- Layout change (needed): a portrait phone gives the two lanes about 65 dp, which has no room for a loop bar. The lanes now have natural heights (timeline 36, arrangement 76: `kTimelineLaneH`, `kArrangementLaneH` in `lane_math.dart`); with less room than 112 dp they scroll in their window (`lanes-scroll`), which opens on the arrangement, so the timeline is one swipe down. With the room (tablets, tall screens) both show, as before. The arrangement header lost the "Plays" word (it is the queue icon, with a tooltip) and Grid, Loop and Clear are tighter to leave room for the loop buttons.
- Checked: cargo fmt, build, clippy `-D warnings`, `cargo test --workspace`; new session test `the_arrangements_loop_range_is_set_dragged_cleared_and_toggled_from_any_view`, bridge `panels.rs` (set, preview, toggle, clear in 1/64 and 1/8T while another view plays). flutter test: 19 new widget tests in `the arrangement loop range` (the lanes layout on a short and a tall screen; set a range at 1/8T and right to left; label while dragging; 1/64 zoomed right in; each edge, swap, edge snapping, edges at 64x and 0.5x; handle sizes; Loop switch and clear; one-finger scroll with a range set; the bar does not scroll; pinch over the bar; a second finger cancels an edge drag; tap seeks and clip drags still work). flutter analyze: the same 8 older issues as before.
- Limits: not run on a real phone or an emulator (none on the box), only Flutter's gesture tests. An edge at the very start of the lane (bar 1) with a range under a few dp wide has only its inner side to grab, so it needs a little zoom. A drag does not scroll the lane at its edges; zoom out to reach farther. The timeline lane is hidden at first on a portrait phone (a swipe brings it back).

## 2026-12-10: arrangement zoom (desktop buttons and Ctrl+wheel, phone pinch), grid-snapped phone clip moves, exact header length, division-snapped loop range

- Ask (m3talsmith): "Yeah tidy those please. As far as zoom goes, a button for zoom on desktop or Ctrl + wheel should do. For phone, allow pinch for zoom and spread for zoom out." That covers the rough edges from the last entry: the phone moved clips by whole bars, the header rounded the length up, the loop range snapped only to beats, and 1/64 clips were slivers you could not zoom in on.
- Zoom range: the arrangement lane zooms from 0.5x to 64x (`layout::ARRANGEMENT_ZOOM_RANGE` and `zoom_range(timeline)`; the timeline keeps its old range). At 64x a 1/64 clip is about 48 px wide on desktop (48 px a bar x 64 / 64) and 44 px on the phone. Zoom is still saved per project (`LaneZoom`).
- Desktop: the zoom − and + buttons zoom by 1.5x around the middle of the view, and Ctrl (or Cmd) with the wheel over the lane zooms around the pointer. A plain wheel still scrolls sideways. `DrumMachine::zoom_lane(timeline, factor, anchor_x, scrolled_by_wheel)` does the anchoring. GPUI's inner scroll view takes the wheel as a sideways scroll before the lane's `on_scroll` handler runs, so the zoom subtracts that scroll first, and at the end of the range Ctrl+wheel neither zooms nor scrolls. A clip drag keeps the distance between the clip's start and where it was picked up (`clip_grab`, in ticks, measured at the press). Before, the clip jumped so its start sat under the pointer, which was a visible step off at high zoom. The backing waveform paints only the columns in view, so 64x stays cheap.
- Phone: pinch zoom on the arrangement lane, read from raw pointers by a `Listener`, so one finger still scrolls, drags clips and taps. The lane locks its scrolling only while two fingers are down. **Direction: a spread (fingers apart) zooms IN and a pinch (fingers together) zooms OUT** (first shipped the other way round, as the first ask was read literally; Michael corrected it the same day). It is one flag, `kPinchZoomsIn` in `app/lib/ui/lane_math.dart`, now false; set it to true for pinch-in. The zoom anchors on the gesture's focal point. Behaviour change: a drag on an empty part of the lane now scrolls it. Tapping the ruler or lane still seeks, and the playhead has a 22 px handle to scrub.
- Phone clip moves: drops snap to the arrangement's Steps per bar (`snapClipTicks`, through the bridge's `move_clip_to(index, ticks)`), and ◀/▶ nudge by one division step (`nudge_clip_steps`). Both go down to 1/64 and the triplet grids, the same as desktop. A Grid menu on the lane header sets the division (`set_arrangement_division`). `arrangement_info()` returns the division, the choices, the exact length text and the length in ticks. The lane draws the division grid. Bindings were regenerated with frb 2.13.0.
- Header length: exact, from `bars_length_text` in core, e.g. "1 bar + 11 × 1/64", "2 bars", "empty" (`Session::arrangement_length_text`). It is the same on both platforms.
- Loop range: drags snap to the arrangement's current division (`Session::loop_range_drag_step`), including sub-beat and triplets, e.g. "Loop bar 2 to bar 2 + 1/12" at 1/8T. At Bar · 1 it is whole bars, and Alt still gives beats. The snapping lives in the session, so any loop-range control on the phone would pick it up. The phone's control came in the entry above.
- Checked: cargo fmt --check, build, clippy `-D warnings` and `cargo test --workspace` (378 passed). New tests: core `an_arrangement_length_reads_exactly_in_bars_and_what_is_left`; session `the_loop_range_and_clip_moves_snap_to_sixty_fourths_and_triplets_and_the_drag_step_follows`, `the_arrangement_header_length_is_exact` and the 64/0.5 zoom clamps; bridge `panels.rs`. flutter test (49 passed) covers pinch zooms in, spread zooms out, the flag both ways, the clamp, scroll during a one-finger drag, grid-snapped drops and step nudges. flutter analyze shows only older infos and one older warning, none in these files. On a virtual screen, `scripts/virtual/drive-zoom-64.sh` all passed: Ctrl+wheel to 64x, select a 1/64 clip, nudge one step, drag two steps onto 1/8, three − presses and three + presses (1.5x each and back), the loop range in 64ths and in triplets, and a plain wheel that scrolls without zooming. Screenshots are in /workspace/songnotes-sin20-shots/zoom/.
- Limits: the pinch was tested with Flutter's gesture tests, not on a real phone. If it ever feels backwards, flip `kPinchZoomsIn`. The desktop zooms by buttons and Ctrl+wheel only, with no trackpad pinch (GPUI's PinchEvent is not wired up). The phone loop range came in the next entry. `drive-bank.sh` and the old `drive-zoom.sh` still use stale coordinates from an earlier layout.

## 2026-12-10: the arrangement ends exactly where its last clip does

- Ask (m3talsmith, "tighten that to fit in the arrangement"): the arrangement as a whole played to the end of the bar its last clip ended in, and Add to arrangement placed a clip after the last whole bar, so short clips left gaps.
- Core: `Project::arrangement_ticks()` is the exact end (the latest `clip_end`); `arrangement_bars()` is that rounded up and is now only the lane's width. `arrangement_hits()` returns the hits and the exact span, and `looping_scene`, `LoopSource::Arrangement`, `Target::Arrangement` (WAV export) and the loop length of the arrangement take that span, so it plays, loops and exports to the exact tick. `arrange_at(None)` (Add to arrangement) is `arrangement_ticks()` (capped at 65535 bars), so the next clip starts right after the last one's end: 1/64 clips sit back to back, a 1/16T clip follows a bar at 3840 ticks. Session `clip_span` uses the exact length. `SavedLoop::length_label()` ("1 bar", "3 × 1/64") is in the bank row and, through the bridge, on the phone.
- Desktop: lane clips use exact x and width (4 px minimum, so a 1/64 clip is a sliver at normal zoom), clip edges, repeat ghosts and the tooltip work in ticks (`clip_edges` and `repeat_ghosts` take the length in ticks), the saved-loop row reads "name · length". Phone: bridge `ClipInfo.at/len/length` and `SavedInfo.length` (bindings regenerated, frb 2.13.0); the lane in `bank.dart` positions clips by exact bar fractions; a widget test covers a 3 × 1/64 clip at bar 2 (narrow, tooltip "starts at bar 2").
- Compatibility: no file format change. Whole-bar content (every old project that only has whole-bar loops at whole-bar starts) plays, loops and exports exactly as before. A project whose saved loops are not whole bars, or whose clips start off a bar line, now ends at its last clip's exact end instead of the bar line after it (there is no legacy switch).
- Checked: core tests (`tests/render.rs`: one 1/64 step appended four times is seamless and the WAV is exactly 4 x 60 ticks long; a bar then a 1/16T clip is 3840 + 160 ticks; a whole-bar arrangement ends where it did (same ticks, same export frames, file written without `ticks`); `tests/bank.rs` spans now in ticks), session test (short clips added with Add to arrangement sit back to back and play to the exact end of the last), flutter test 40/40, analyze (the same 8 old findings), fmt, clippy `-D warnings`, workspace tests. Virtual X server on the box: new `DRIVER=drive-arrangement-exact.sh` 10 of 10 (a bar, then three 3 x 1/64 clips: "at bar 2", "at bar 2 + 3/64 of a bar", "at bar 2 + 3/32 of a bar", and it plays), `drive-sub-beat.sh` 13 of 13, `drive-bars.sh` 14 of 14. `drive-bank.sh` fails on its first click: its coordinates (bank-coords.sh) predate the layout change that moved the loop bank, so it clicks Clear bank; not run again, the new driver covers the bank and arrangement path with current coordinates. Not run on a phone or emulator.
- Limits: the phone moves clips by whole bars only; the lane keeps whole-bar widths so 1/64 clips are slivers at normal zoom (the arrangement's Steps per bar grid still snaps drags); the loop range snaps to the arrangement division or a beat; the "N bars" label in the arrangement header is the rounded-up width.

## 2026-12-10: loop lengths down to one step (1/64 or 1/16T)

- Ask (m3talsmith): "Let's record the smallest measurement available": no whole-beat floor on saved loops; a pick on the strip can be one 1/64 step.
- Unit: ticks (960 a beat), the unit hits, clip starts and the timeline already use. A 1/64 step is 60 ticks, 1/32 120, 1/16T 160, 1/8T 320, so every offered grid's steps are whole ticks; a "1/64 step" unit could not hold a triplet step (160 / 60 is not whole). `Loop`, `SavedLoop` and `Pass` now carry `length: Tick` (was `beats` / `loop_beats: u16`); `beats()` is the beats a length reaches into (rounded up), `whole_beats()` / `whole_bars()` are Some only when exact. A length must be more than 0, at most 64 beats, and whole steps of its own grid (`Loop::check_length`); a grid that does not fit the loop's length is refused (a 2-step 1/16T loop refuses 1/16 and 1/64). `append_pass` and `LoopSource::Hits` take ticks.
- Files: each length is still written as `beats` (rounded up) and gets `ticks` (`loop_ticks` on a pass) only when it is not whole beats. Older files read exactly as whole beats, whole-beat lengths are written byte for byte as before (golden tests unchanged), and an older build opening a newer file with a short loop reads it as the beats it reaches into (it ignores `ticks`). Tested in `tests/bank.rs`; the roundtrip test now makes saved loops and passes of any 1/64 length.
- Picks: `Project::save_steps(start, count, name)` saves any run of steps of the strip's grid at its exact length (`save_beats` and `save_bars` go through it); names from `bars::steps_text`: whole bars "Bars 2–3", whole beats "Bar 2 beats 1–2", otherwise the first step and the grid, "Bar 2 beat 3 · 1/64", "Bar 2 beat 3 step 5 · 1/64 ×3", "Bar 1 beat 2 step 2 · 1/16T ×2". `model::length_text` names lengths in messages ("3 × 1/64", "1 beat + 1/16T"). Session: `pick_steps`, `step_section`, `step_in_section`, `step_section_text`, `save_step_section` ("saving the steps"); a pick remembers its grid and goes when the grid changes. Bars + on a loop that is not whole bars goes to the bar it reaches into (a 3-step loop becomes 1 bar, the steps repeated).
- Desktop: the header over the strip has one target per step (no gaps, so every pixel picks; it is within a pixel of its cell), on every loop the strip shows, not only whole bars: click picks a step, drag stretches, Shift extends. Bar numbers and ⧉ stay on loops of whole bars. The pick row reads "Bar 2 beat 3 · 1/64 ×3 picked" or "Bar 2 beats 2–3 (2 beats) picked" with Save to bank and ×. The playhead uses the exact length.
- Phone: bridge `pick_steps`, `save_step_section`, snapshot `step_section_start/steps/text` (bindings regenerated, frb 2.13.0). The strip header is on any loop the strip shows (bar numbers only on whole bars); a tap picks one cell, a long-press drag a run, on the strip's grid.
- Arrangement: a clip ends exactly at its length (`clip_end`), so 1/64 clips sit back to back at a 1/64 division; the arrangement as a whole still plays to the end of the bar its last clip ends in, and Add to arrangement still puts a clip after the last whole bar.
- Checked: core tests (one 1/64 step saved, loaded, looped four times at 60 ticks each, four clips on the arrangement and its render, WAV export length, file roundtrip; a 2-step 1/16T pick off the beat at 320 ticks, looped and arranged at 1/8T; names; old-file reads), session tests (step picks at 1/16 and 1/64, the one-step loop, Bars +), bridge `panels`, flutter test 39/39 and analyze (the same 8 old findings), fmt, clippy `-D warnings`, workspace tests. Virtual X server on the box: `DRIVER=drive-sub-beat.sh` 13 of 13 (new: 1/64 drag and click, the one-step loop picking, Bars +, 1/16T drag) and `DRIVER=drive-bars.sh` 14 of 14 (its drag now names steps). Not run on a phone or emulator.

## 2026-12-10: 1/64 steps, and shorter loops from picked beats

- Ask (m3talsmith): "Where we have the timestamp add 1/64"; save a run of steps shorter than a bar (a beat) to the bank as its own loop. Worked on a fresh clone on the agent's box while the dev box was offline.
- 1/64: `Grid::SixtyFourth` (16 steps a beat, 60 ticks a step) in `Grid::ALL`, so it is in the Snap menu, the loop strip's and the arrangement's Steps per bar (`Arrangement::DIVISIONS` has 64), and the phone's resolution list. Playback, snapping, recording, export and the bar edits work on 60-tick steps; the bar limit stays 16 (1024 steps a loop). The desktop strip keeps its 10 px minimum cell and scrolls sideways; step element ids are now `pad * 4096 + step` (1000 collided past 999 steps). Compatibility: older files open unchanged; a project saved with 1/64 picked is not readable by builds before this one (serde enum variant).
- Short loops: `Project::save_beats(start, count, name)` saves any run of whole beats (any loop length) as a saved loop that many beats long, named "Bar 2 beat 3", "Bar 2 beats 1–2" or "Bars 1.3–2.2" (whole bars keep "Bars 2–3"); `save_bars` now goes through it. A saved loop is whole beats by format (`beats: u16`), so picks are whole beats, not single steps. Short loops already play, load, loop, arrange (clip length is its ticks; the arrangement still plays whole bars) and export; a test renders a one-beat loop on the strip and twice on the arrangement.
- Picking beats: `Session::pick_beats(from, to)` (a single picked beat again lets go), `beat_section`, `save_beat_section` ("saving the beats" for Undo). Beats and bars take each other's place. Desktop: drag over the bar header (the row with the bar numbers and ⧉; Shift+drag stretches) tints the beats and the cells; the row above the strip then reads "Bar 2 beats 2–3 picked · 2 beats" with Save to bank and ×. That row is now always there (a hint when nothing is picked), so the strip no longer jumps when a pick starts.
- Phone: the bridge snapshot has `beat_section_start`/`beat_section_beats`, with `pick_beats` and `save_beat_section` (bindings regenerated with flutter_rust_bridge 2.13.0). On the loop strip a tap on a beat under the bar numbers picks it, and a long press dragged along the header picks a run; a row above the strip reads "Bar 2 beats 2–3 · 2 beats" with Save to bank and ×. The strip sits under a keyed `Expanded` in an always-there Column, so the row sliding in does not rebuild the strip mid-drag. 1/64 shows in the phone's Steps per bar from the shared resolution list. Checked with the bridge `panels` test and a widget test (tap, long-press drag, save, clear) plus `flutter analyze` (the same 8 old findings); not run on a phone or emulator.
- Checked: core tests (quantize 1/64, resolution list, bar edits at 1/64 and the limit, `save_beats` names and ranges, one-beat render and arrangement), session tests (1/64 strip and a recorded press on the 1/64 grid, beat picking and saving with Undo), fmt, clippy `-D warnings`, workspace tests (`follow_net` failed once under load, passed 3 of 3 alone), `DRIVER=drive-bars.sh` 15 of 15 in the virtual X server on the box (coordinates updated for the always-there row).

## 2026-12-08: bars: clones go on the end, sections move, save and delete

- Ask (m3talsmith): "Duplicating a bar should put it at the end of the bars", reposition bar sections, "save section of bars as a saved bar", delete sections of bars.
- Clone (⧉): `Project::clone_bar` now appends the copy as the new last bar (the other bars stay put; still up to 16, still "cloning the bar" for Undo). This replaces the 2026-12-03 decision below (copy right after the bar).
- Sections: `drummachine_core::bars` has `move_bars(start, count, to)`, `delete_bars(start, count)` (a loop keeps one bar) and `save_bars(start, count, name)`. Only the step loop changes; a bar's hits move by whole bars with their `raw_at` and gate length, so they stay on the same steps. Passes, the timeline, pads, sounds and the tempo are untouched. All need a loop of whole bars. No file format change.
- "Saved bar" = a loop in the bank (the bank is where saved things live, and a saved loop is already N bars of steps at a grid). The section is saved as its own loop, its bars from the start, named "Bars 3–4" (or "Bar 2"; " (2)" when taken), and can be loaded, compared or arranged like any saved loop. The strip is unchanged.
- Picking (`session/bars.rs`): window state like the pass selection (not saved, not undone, not sent). The bar numbers over the strip pick a bar; Shift+click stretches from the bar picked first; the picked bar again lets go. Hidden while a pass is selected or the loop is not whole bars. Desktop: picked numbers and cells take a cobalt tint, and a row under the controls has Earlier, Later (a bar at a time, stops at the ends, the section follows), Save to bank, Delete and ×. Undo labels: "moving the bars", "saving the bars", "deleting the bars".
- Phone: the bar numbers sit beside the clone icon over each bar; a tap picks, a long press stretches. A row over the strip shows "Bars 2–3 picked" with ‹ › (move), save to bank, delete and ×. Bridge: `pick_bar(bar, extend)`, `move_bar_section(by)`, `save_bar_section()`, `delete_bar_section()`, `clear_bar_section()`, `Snapshot.section_start` / `section_bars` (bindings regenerated; `sameSnapshot` compares them).
- Checked: core `tests/bars.rs` (8), session tests (6), the bridge panels test, a widget test (pick, stretch, move, save, delete, let go, hidden with a pass selected), fmt, clippy `-D warnings`, workspace tests, flutter analyze (the 8 old findings only) and flutter test. `DRIVER=drive-bars.sh scripts/virtual/run-app.sh` (virtual X server only) 12 of 12: clone to the end, Undo, pick, Shift+click, Earlier, Save to bank, Delete, Undo (`bars-coords.sh` updated for the two-row strip header). Not run: a real phone or the emulator check.

## 2026-12-05: the desktop opens and writes .songnotes files

- Ask: open the phone's `.songnotes` files on the desktop, and write them, so a project moves both ways ("Yes please").
- Open (Ctrl+O) is now a file dialog (GPUI's portal dialog picks files or folders, not both, and takes no filter): a `.songnotes` file opens into `bundle::folder_beside` (a new folder named after the file beside it, `Beat 2/` and on when taken; nothing existing is touched) through `Session::open_bundle`, with the same checks, and Save writes there; a `project.json` opens its folder; anything else is refused with a message. A **More ▾** menu after the format chip (kept to one header row so the drivers' coordinates hold) has Open folder (Ctrl+Shift+O, the old folder dialog) and Save .songnotes (Ctrl+Shift+E, `Session::save_bundle`, adds the extension, a copy: folder and unsaved state stay). Menu items queue a command (`queued`) that runs right after the pick, since dialogs need the context. Open and Open folder both ask over unsaved changes.
- `drummachine FILE.songnotes` unpacks beside the file and opens it; `drummachine DIR` opens a folder. Linux packaging: `packaging/linux/drummachine-mime.xml` (`application/x-songnotes`, `*.songnotes`) in the archive, deb/rpm (nfpm) and Arch (`share/` is copied whole); the desktop entry has `Exec=drummachine %f` and the MIME type; `install.sh` runs update-mime-database and update-desktop-database when present. The Nix package copies only `share/applications` and `share/icons`; add `share/mime` there once a release carries it.
- Checked: `bundle` tests (free folder names, the extension in any case, atomic write), a session test taking a project with a backing track, arrangement and arrangement loop range phone → `.songnotes` → desktop folder → edited → `.songnotes` → phone, the shortcut test, and `drive-files.sh` 12/12 (adds More › Save .songnotes, Ctrl+Shift+E, Open of the file into `Phone/`, and a start with its path into `Phone 2/`).

## 2026-12-05: file pickers for Save, Export and Open

- Ask: "Both save and export should pop up a file picker for where I want them saved" and "There's no load or open". The desktop already had dialogs for Open, Save and Export; the phone app had none (Save wrote the app's private folder, Export wrote `mix.wav` there, out of reach) and no Open.
- `drummachine-core::bundle`: a project as one `.songnotes` file, a zip (crate `zip`, deflate through zlib-rs, WAVs stored) of `project.json` and `audio/<hash>.wav`. Unpacking checks the rules and every audio hash before writing anything, and reads only the names it expects. `Session::{bundle, open_bundle}`; `open_bundle` opens from `<dir>.incoming`, then swaps it in for the app's project folder.
- Bridge: `project_file`, `open_project_file(bytes, name)`, `export_bytes(pad)`, `suggested_file_name`, `show_message`. Phone (`lib/files.dart`, `file_picker` 13): Save project… writes the bundle through the save picker and saves the app's own copy; Open project… asks (Cancel, Save first, Open), picks any file (phones know no MIME type for `.songnotes`) and the engine refuses what is not one; Export mix and Export sound write WAVs through the save picker. The picker pauses the app, which still autosaves.
- Desktop: Save as (button, Ctrl+Shift+S, `Command::SaveAs`); Open confirms over unsaved changes (`Confirm::Open`); dialogs start in the last pick's folder (GPUI's folder dialog takes no start folder, so Open still starts where GTK chooses); Export suggests `<project folder>.<ext>`; a dialog error shows in the status line instead of nothing.
- Checked: bundle tests (round trip, changed audio, junk), a session test (open over an existing app folder, junk changes nothing), the shortcut test, 2 widget tests (save, export, open, Save first, cancels), and `DRIVER=drive-files.sh scripts/virtual/run-app.sh OUT` (8/8: real GTK portal dialogs in the private session, Save, Export, Save again, Save as, Open dialog, cancel, the ask over unsaved changes). Not checked on a phone: the Android and iOS pickers need a device build.

## 2026-12-05: store screenshots, and the iOS fixes they needed

- `scripts/store-shots/` (see its README): Play phone, 7-inch and 10-inch sets from the headless emulator, App Store 6.9-inch iPhone and 13-inch iPad sets from the iOS Simulator, captioned versions, feature graphic and icon, in fastlane's layout. Raw captures are in `store-shots/raw/`.
- The iOS Simulator build failed in `signalsmith-stretch`'s build script (bindgen gives clang `arm64-apple-ios-sim`, which clang rejects). `rust_lib_drummachine.podspec` now sets `BINDGEN_EXTRA_CLANG_ARGS_aarch64_apple_ios_sim=--target=arm64-apple-ios-simulator` for the Rust build phase (only that target sees it).
- The iOS app stopped at start: frb's default loader looks for `drummachine_bridge.framework`, but the Rust library is linked into the app (-force_load). `main.dart` now loads it from the process on iOS (`ExternalLibrary.process`). Builds made before this commit crash on launch on iOS: rebuild them before TestFlight.

## 2026-12-04: the iOS app

- `app/ios` (Flutter 3.50), bundle id com.weirdbrains.songnotes.drummachine (app.songnotes.* is held by a free personal team), team VN3DD67MWN with automatic signing. `app/rust_builder/ios` builds the bridge crate with cargokit as a static library (frameworks AudioToolbox, AVFoundation, CoreAudio, Security, SystemConfiguration and libc++).
- `scripts/dist-ios.sh [export|upload]`: unsigned archive, then an App Store export that signs it (no registered device needed). Upload needs the App Store Connect app record. The simulator build fails in signalsmith-stretch's bindgen (the `ios-sim` triple), device builds work.

## 2026-12-04: the instruments scroll both ways

- Ask: "You should be able to scroll horizontally and vertically on the instruments." Both instrument areas now do, with the themed overlay scrollbars (`scroll_xy` in `app/scroll.rs`, shown per axis only when it overflows; a plain wheel goes sideways when only that axis overflows; Shift+wheel and trackpads sideways).
- Pad columns (`pads-scroll`): the columns row had no width of its own, so it was squeezed to the pane and sideways scrolling never worked; it now has an explicit min width. Columns also scroll up and down when the pane is short.
- Loop strip rows (`loop-rows-scroll`): the cells grid has a min width (10 px per step), the names column stays fixed (moved by the vertical offset; a wheel over it scrolls the rows), and the ruler, clone row and playhead slide by the horizontal offset. Drag and drop, the label column grip, rename pop-ups and the pad BPM button are unchanged.
- Layout: the content never fit 830 px (the status line was cut off), so the default window is 1100x890; same positions as before, so the drive scripts' coordinates hold. Shorter windows squeeze pads (min 140) and strip rows (min 48), which scroll. drive-backing, drive-loop-backing (tempo notice + backing panel) and drive-audition (plugin panel) run past 890 px, so they resize the window to 1100x1100 for the natural layout their coordinates assume; the virtual screen is 1280x1200.
- Checked: `drive-scroll.sh` (24 pads, 8 bars of 1/32 at 1100x720 and 900x640, pixel diffs for sideways and vertical scrolls, names fixed), drive-app 54/54 and the other drivers. `drive-bank.sh` and `drive-passes.sh` fail the same way with the pre-change build (stale coordinates from earlier layout changes), not touched here.

## 2026-12-04: the version shows in the app

- Ask: "There should also be a version that shows on the app, to help us know what version is installed." The desktop title bar has `v1.0.1 · d85f23f` small after the title, with an About tooltip (`About: SongNotes drum machine 1.0.1 · build d85f23f`); the phone's status line ends with it (long-press for About). `--version` prints `drummachine 1.0.1 (d85f23f)`.
- `build.rs` in drummachine-desktop and drummachine-bridge stamps `SONGNOTES_VERSION_LABEL`, `_LONG`, `_ABOUT` (`src/version.rs`): the Cargo version, the short hash from git only when the crate's Cargo.toml is tracked by the checkout around it, `-dirty` for uncommitted tracked changes, `dev` for a debug build. A source tarball (or one unpacked inside a packaging repository) gets the plain version; `SONGNOTES_GIT_HASH` overrides. It reruns on a commit, checkout, stage or an edit under `src` or `crates/`.
- Checked: 6 tests per crate (labels, the archive fallback, a tarball nested in another repo), a widget test, a release build of a copied tree inside another git repo (`drummachine 1.0.1`), `drive-version.sh` on a virtual display. The same stamp went into controller, monitor and collab.

## 2026-12-04: the backing track under the loop strip

- Ask: hear the loop strip and the WAV together, in step. In the Loop and Newest pass views the backing track now plays with the loop (Backing **On**, the default when there is a track; volume and mute are the track's). It starts from where the playhead last stood in the Arrangement or Song view (a seek there, or the spot it was playing when you left), shown as "from bar N".
- Default **Runs on**: the scene holds as many trips around the loop as the rest of the track takes, with the loop's hits in each trip (`looping_scene_full`, `UnderLoop`, at most 2048 trips), so the track plays continuously, the hits sit on the same tick-to-frame map as the track (no drift, the same 50 ms pieces), and at the track's end it starts over from the chosen bar. **Repeat section** plays the same loop-length stretch under every trip. While recording is armed it repeats, so a recorded pass stays one loop long. The loop strip's playhead wraps per loop; the header's bar counter counts trips of the run.
- Checked: 3 core tests (run-on frame-exact across trips, repeat, trips counted, muted or past the end), 1 session test (start from the arrangement playhead, repeat, armed, off, muted), `drive-loop-backing.sh` (6 of 6) and `drive-backing.sh`.

## 2026-12-04: Replace finds the tempo again; Detect BPM buttons

- Report: "the bpm analyzer works the first time … it doesn't analyze if you replace and there's no way to force it to". There was no cache or guard: Replace and a pad's Load already ran detection (tests now prove it), but a track whose beat came out under 15% sure said nothing at all, which looks like no analysis.
- Now: a backing track (load or Replace) always reports: any tempo found is shown in the notice however unsure (not applied under 40%), else "No beat found in X" or "X is too short". New **Detect BPM** button in the backing controls (shows "128 BPM ↻" once found) and a **BPM** button on each pad with a sound run detection on demand and bring the notice back even after it was closed; a Detect that finds nothing leaves the current notice alone. Pad imports keep the quiet rule (no notice for a drum hit).
- Checked: 4 new session tests (replace backing, replace pad sound, Detect after close, no beat / too short), `drive-backing.sh` (close, Detect, Replace with a 140 BPM track, pad BPM).

## 2026-12-04: everything in a project saves (audit)

- Report: "the timeline wasn't saved". It was: the arrangement is on its own tab next to Timeline. His saved file has its 13 clips and 4 saved loops. No tab changes made.
- Audit: `Project` (tempo, pads and their names, sounds, chains, hot keys, triggers, follow tempo, the loop, passes, the timeline, snap, the bank in its order with names, the arrangement, the backing track) is all serialized; open replaces the project whole. Panel sizes are kept in the user settings (all projects), pad keys per project folder in the settings, the playhead and the open tab are not saved (window state).
- Real gap fixed: serde_json parsed floats with its fast, inexact parser, so plugin settings (and any float) could come back one bit off and drift on every save. The workspace now enables serde_json's `float_roundtrip`.
- Checked: `tests/roundtrip.rs` (300 random projects through JSON and save/open, compared whole; a project with every part set; a 1.0.1-shaped file without the backing key and with a reordered bank), a session test that builds bank, arrangement, typed tempo and backing, saves, opens in a fresh session and compares.

## 2026-12-04: a backing track to listen to while laying out loops

- What changed: a WAV can be the project's **backing track**: the Arrangement panel's **Backing track…** button (Replace… once there is one) loads it, runs the same tempo detection as any imported WAV (same notice, editable value, Back, Use; the tempo moves to the track, the track is never stretched) and shows the Arrangement view. It plays in the Arrangement view (and the Song view) in step with the transport: Play, Stop and moving the playhead (click the ruler or the waveform) all seek it. Controls: Volume (typed percent, 0 to 200), Mute, Start (typed ms, minus allowed, ◀ ▶ nudge 10 ms) to line the downbeat up with a bar, **In export: No/Yes**, Replace…, Remove. The waveform sits on the same bars as the clips. Saved with the project (`project.backing`, audio in the project's content store), each change one Undo (quick volume or start changes merge).
- How it plays: `drummachine_core::backing` cuts the track into 50 ms scene pieces (`Prepared`, cached in `Live`), because weirdnet-audio-engine has no streaming voice and no seek-into-a-sound: a `Locate` lands on the piece that covers the spot, so a seek is exact to 50 ms. The loop is lengthened to the whole bar that covers the track. It is not played in Loop or Newest pass.
- Export: Export WAV leaves the backing track out unless **In export** is Yes (then it is mixed in whole, for the Arrangement and Song exports only); the status line says "with" or "without the backing track". A project followed from another machine, without the audio, plays without it.
- Android: shared session and `Live` carry it, but the Flutter app has no screen to load or draw one; not added.
- Checked: 8 core tests (seek, offset both ways, volume, mute, export, file round trip, limits), 7 session tests, `scripts/virtual/drive-backing.sh` on a virtual display. Not done: separate play/pause or a loop region for the track, stretching, the track in the Loop view, a waveform at Song view.

## 2026-12-04: tempo from an imported WAV

- What changed: `drummachine_core::tempo` finds the BPM of a sound (spectral-flux onset envelope, autocorrelation, comb over beat multiples, fold into 70 to 180 BPM with a double-tempo check, loop-length snap; pure Rust, no new crates) with a confidence. `Session::add_pad(Some(path))` and `load_sound_file` call it (`session/tempo_import.rs`): a clear beat (confidence 0.4 and up) sets the tempo as its own undo step ("the tempo taken from the WAV"), an unsure one (0.15 to 0.4) is only offered, less says nothing; sounds under 2 s are never analysed. The desktop shows a notice bar (`Field::NoticeTempo` is its typed value, Back to the old tempo, Use, close). The header tempo shows decimals.
- Android: `add_pad_from_path` goes through the same session code, but the Flutter app has no sound import screen yet (docs/android.md), so there is no notice to draw; nothing was added to the bridge.
- Checked: 13 detection tests on synthetic click tracks and drum patterns (90, 120, 128, 174 BPM, decimals, the ends of the range, half and double traps, noise, a drum hit), 6 session tests, `scripts/virtual/drive-tempo.sh` (6 of 6) on a virtual display. Not checked: real recorded music (none on the box), only synthetic beats, a 60 s speech clip (confidence 0.01) and an earlier export of the starter beat (100 BPM, found 100.0).

## 2026-12-04: Windows and macOS builds

- What changed: the desktop window now builds and draws without a system title bar on Windows (x86_64) and macOS (Apple Silicon), with its own window controls (upper right on Windows, upper left on macOS; the system traffic lights are moved off the window). PipeWire stays Linux only. New `scripts/dist-windows.ps1`, `scripts/dist-macos.sh` and the Release workflow (`windows-2022` and `macos-15` runners) make the zip, exe, dmg and tar.gz; `release.toml` lists them. Release is 1.0.1 because 1.0.0 was tagged before this work.
- Checked: macOS aarch64 `cargo check` on a real Mac build host, Windows `cargo check` for the gnu target on Linux, fmt, clippy `-D warnings`. Not tested: the window on real Windows or macOS (title bar drag, controls, hidden traffic lights); only the release workflow's `--version` smoke runs there.
- Not done: no Authenticode or Developer ID signing and no notarization (no credentials; docs/packaging.md lists what is needed), no WiX installer, no Windows arm64.

## 2026-12-04: release packaging for 1.0.0

- Linux packaging: `scripts/dist-linux.sh`, `dist-linux-container.sh`, `package-smoke.sh`, `sign-dist.sh` and `post-release.sh`, nfpm configs and the desktop entry in `packaging/`, the Arch recipe in `packaging/arch`. Android: release signing in `app/android` (key from `SONGNOTES_ANDROID_*`, never in git) and `scripts/dist-android.sh`.
- `release.toml` has the platform matrix, GitHub files and TAUR package; the homepage is https://songnotes.weirdbrains.com everywhere; README and `docs/packaging.md` rewritten for users; host names, scratch paths and personal names removed from docs.
- Checked: fmt, clippy `-D warnings`, workspace tests, `run validate`.

## 2026-12-04: streaming moved to weirdnet-streaming

- `drummachine-live` no longer holds `align`, `along`, `bus`, `clocked`, `follow`, `listen` and `stage`; they are in weirdnet-streaming 0.1.0 (`follow` is its `transport`) and `lib.rs` re-exports them under the old names, so the window and the tests are unchanged apart from imports. `rtrb` left with `bus`. weirdnet-audio-record is 0.3 (uses the same stream types).
- Checked: fmt, clippy `-D warnings`, workspace tests (30 result lines, no failures); virtual display `run-app.sh` (drive-app.sh): 53 of 53, no panics or audio errors in the app log.

## 2026-12-04: timeline and arrangement at the top

- Desktop: in `render`, the timeline / arrangement slot moves to just under the header, above the pad columns and the loop bank. Tabs, pass editing, clip dragging and Undo are unchanged.
- Phone: `TimelinePage` and `ArrangementLane` sit in a top band above the pads; `LoopPanel` is Loop and Bank only (two pages, both at once on a tablet). Bank page keeps Save / load / + / rename / delete. A height budget keeps pads at least 72 dp (grid padding included) and leaves the panel enough room for the strip; the lanes shrink first on a short screen.
- Drivers: `app-coords.sh` and the other virtual coord files, plus `run-phone.sh` (no Timeline page tap; the pass is already visible at the top). Widget tests cover "timeline and arrangement above the pads".

## 2026-12-04: per-app launcher icon (drum machine)

- `branding/icon.svg` is this app's icon (ink rounded square, logo F's smooth jade `#00C8A0` to cobalt `#0A5FD0` ring with a magenta `#FF1070` inner stripe, a 2x2 pad grid in magenta and yellow `#FFE600`). `logo-white.svg` / `logo-black.svg` keep the shared note-in-the-ring mark, now drawn with the same F ring.
- Android: `scripts/branding/apply-icon.sh` writes `mipmap-*/ic_launcher.png` from the plate, `mipmap-*/ic_launcher_foreground.png` from `icon-foreground.svg` (108 dp, safe-zone scaled), `values/ic_launcher_background.xml` (ink `#0A0D14`), and `mipmap-anydpi-v26/ic_launcher.xml` plus `ic_launcher_round.xml`. The manifest has `android:roundIcon`.
- Linux: `scripts/dist-linux.sh` already installs `branding/icon.svg` and renders 48/128/256 from it.
- The title bar already embeds `branding/icon.svg`. `scripts/theme/sync.sh` does not touch branding: each repo keeps its own icon.

## 2026-12-03: the SongNotes theme and the logo slot (drum machine)

- Tokens: `crates/songnotes-theme` (no dependencies) is the one place: palette (jade `#00C8A0`, cobalt `#0A5FD0`, teal-blue `#0594B8` between them, magenta `#FF1070`, yellow `#FFE600`), ink surfaces, text, roles (`LIT`, `ACCENT_ON`, `REC`, `PLAYHEAD`, `CLIP`, `WARN`, …), radii, spacing, text sizes. `text_on(fill)` picks ink or white. Tests check WCAG 2: text 4.5:1 on every surface it sits on, controls 3:1 against their neighbours; white on magenta is only 3.8:1, so magenta, yellow and jade fills carry ink text, and magenta is text only on the background, bar, panels and fields. Table in `docs/theme.md`.
- Dart: `app/lib/theme/tokens.dart` is generated (`cargo run -p songnotes-theme --example dart`); the crate test fails when it is stale. `app/lib/theme/theme.dart` builds the Material theme from it (tonal buttons on the plain surface so the magenta Rec icon shows). `scripts/theme/sync.sh ../controller ../monitor ../collab` writes this Dart, copies the crate to each repo's `vendor/songnotes-theme`, and collab's Dart and `theme.dart`.
- Desktop: the named colours in `app.rs` now point at tokens; on buttons take `text_on`, the open field has the jade focus border, clips are cobalt. Phone: every literal colour replaced by a token; gate pads get the teal `GATE` fill like the desktop. No layout change, so every driver's positions still hold.
- Logo slot: `branding/icon.svg` (README there). The desktop title bar draws it (GPUI `img` of the embedded SVG, 18 px), `dist-linux.sh` installs it and renders 48/128/256 PNGs, `scripts/branding/apply-icon.sh` renders the Android launcher icons (done). Working logo: a loop ring with a note, `logo-white.svg` (current) and `logo-black.svg`. `packaging/linux/drummachine.svg` (the pad-grid placeholder) is removed.
- Checked: theme tests (4); fmt, clippy, workspace tests; 29 widget tests; virtual display (debug build, null sink): `drive-app.sh` 53 of 53, `drive-bank.sh`, `drive-passes.sh`, `drive-audition.sh` all pass; `run-phone.sh` 48 of 48 on the headless emulator. Screenshots in `~/logs/theme/desk-*` and `~/logs/theme/phone`.

## 2026-12-03: drift corrections that miss the hits

- Looked at first: the engine's `Locate` only moves the scene cursor (`SceneRenderer::locate`); voices keep their own position, so a correction does not click a sustained sound (the P6e note below guessed it would). What a jump does: back, the frames between target and here play again (a hit there sounds twice, a flam); forward, they are skipped (a hit there is lost).
- `Follower::step_with(o, events)`: when a correction is due it works out the jump window for the block the Locate lands in, and if a hit starts in it the correction waits for a later block, at most `MAX_DEFER_NS` (500 ms) and only while the error is under `MAX_DEFER_ERROR` (4) times the tolerance; then it corrects anyway. `step` is `step_with(o, &[])`. `Live::event_frames` keeps the scene's sorted hit frames from `set_source`; `FollowRun::tick` (the window, collab and the headless instances) passes them. Counted in `Follower::deferrals` and in the follower example's done line.
- Checked: the simulated two-instance test with a hit every 300 frames and ±200 ppm over 60 s: blind, 2 of 6 corrections land on a hit; aware, none do, both still correct, and they stay within 736 frames of each other; `any_in` wrap test; `run-follow.sh` at ±200 and ±400 ppm still corrects (4 and 2) with the same agreement (max 7.2 ms; the starter is sparse, so nothing waited).
- Not done: resampling (no jumps at all). That needs a varispeed in weirdnet-audio-engine, which is not changed from this repo.

## 2026-12-03: drive-app.sh fixed

- 38 of 53 checks were failing on old positions and controls. Positions now live in `scripts/virtual/app-coords.sh` (pad 1, Undo, Key chip, Follow tempo, the tempo field, Export, the format list, the strip grip). Undo expects "Undid the recorded pass" then "Nothing to undo"; the format is picked from the list (`FORMAT_STEP` 26 px per line); the strip is dragged up 70 and down 60 so the grip stays in the window for the double click.
- Changed checks: presses measured at least 3 (the probe only counts a press when the poll comes within 1.5 blocks: 5 of 30 here, idle box); the stretch check no longer needs to see it pending (0 lines here: it finishes between logs) but needs nothing left pending and a stretched peak different from the plain one (10423 against 11098).
- Run: `CARGO_TARGET_DIR=$CARGO_TARGET_DIR scripts/virtual/run-app.sh ~/logs/app2`, 53 of 53. Run it with nothing heavy alongside (the emulator made the latency numbers worse).

## 2026-12-03: the window applies Tempo messages

- Before: `Incoming::Transport` with a `Tempo` only logged "this window keeps its project's tempo". Now `Session::transport_tempo(bpm)` sets it (held to 20 to 400, a recording in progress discarded as for any tempo change, the scene resynced) without the read-only refusal and without an undo entry: a follower's project belongs to the host, and the host's next project carries its tempo anyway. The collab path (`suite::Step::Tempo`) uses it too instead of `set_bpm`, so a session tempo is no longer an undo step in the window.
- `drummachine_live::master::Master::set_tempo(entries, bpm)` and `--tempo BPM` on the master example, sent before Prepare so the windows say ready with the new loop length.
- Checked: session test (taken while read only, no undo entry, same tempo is no change, held to the range, NaN refused); `run-follow-desktop.sh` with `--tempo 120`: both windows log "tempo 120 from the session" and show the message (17 of 17 in `~/logs/tempo`).
- The headless follower (`headless.rs`) still only logs a Tempo message: it plays its own project.

## 2026-12-03: dragging clips on the phone

- `app/lib/ui/bank.dart`: each clip is a `_Clip` with a horizontal drag (`DragStartBehavior.down`, so it follows the finger from the touch). The target bar is `round((bar * 44 + dx) / 44)`, at least 0; release calls `nudge_clip(index, target - bar)`, so no new bridge call and one Undo. The clip label shows "bar N" while dragging. The inner drag wins over the lane's horizontal scroll and the page swipe.
- Checked: widget test (follows, nothing moves until release, held at bar 1); `run-phone.sh` drags "Loop 1" two bars right with `input swipe` (`drag_label`, one bar is 44 dp at the emulator's density) and sees "Clip 1 starts on bar 4" (48 of 48 in `~/logs/drag/phone`).

## 2026-12-03: renaming a saved loop

- `Field::SavedName { id }` (text, 1 to 32 characters) works like `PadName`: desktop key by key through `begin_typing`, the phone as a whole text through `apply_typed`; the commit calls `rename_saved` (one undo, "Undid renaming the saved loop"). Bridge: `type_value("saved", …)` with the saved loop's id in the `pad` argument, so no new bridge call.
- Desktop: ✎ on each bank row; the bank panel went from 210 to 240 px and the name no longer wraps (it clips with an ellipsis). `RENAME1` in `bank-coords.sh`. Phone: `saved-rename-{id}` pencil opening the same value dialog as the other typed fields.
- Checked: session test (typed, whole text, empty refused, Escape, undo, missing id), widget test, `drive-bank.sh` (rename with ✎, typed, Enter, Ctrl+Z; 23 of 23 in `~/logs/rn1`) and `run-phone.sh` (rename and Undo; 47 of 47 in `~/logs/rn`).
- Still open from the list: drag clips on the phone, the window applying Tempo messages, `drive-app.sh`, drift-correction clicks, the theme.

## 2026-12-03: hearing a pad while editing its plugins

- Chosen: **retrigger**, not live apply. `weirdnet-audio-engine` plays a scene of sounds that were rendered through each pad's plugin chain ahead of time (`Live::set_source` builds a scene and swaps it in; the old scene only tails off), so a setting cannot reach a voice that is already sounding.
- `session/audition.rs`: `set_audition(pad, on)` holds a pad on without a hand; `is_held` is key, mouse, finger or audition. The plugin edits in `ops.rs` (`add_plugin`, `remove_plugin`, `move_plugin`, `toggle_bypass`, `nudge_param`, `set_param`) call `plugin_changed`; if the pad is held, `poll` releases and presses it again once the last retrigger is 100 ms old. `begin_typing` no longer calls `focus_lost`, so a held pad survives typing; `key_up` is no longer dropped while typing, and the repeat of a held pad key is not typed. Audition ends on `focus_lost`, the bridge `release_all` (background), pad changes (`rebuild_keys`) and panel Close or Remove (desktop) or the sheet closing (phone).
- UI: desktop plugin panel `Hold pad` (also under Add); phone pad sheet `Hold pad` chip (`sheet-hold`); bridge `set_audition(pad, held)`, `PadDetail.auditioning`.
- Checked: 3 new session tests (held gate pad retriggered, peak falls with a -60 dB gain; audition and typing a value while it sounds; an unheld pad is not retriggered) and the pad-keys-while-typing test rewritten (a held pad stays held); widget test for the chip. `DRIVER=drive-audition.sh` on the private PipeWire records the null sink (pw-record, ffmpeg volumedetect): nothing held, 3 gain clicks, -91 dB (silent); Hold pad on, -33.6 dB; key V held and -12 typed, -28.8 dB (7 of 7 in `~/logs/aud1`); emulator: all 44 checks, including Hold pad (`~/logs/aud`).
- Not covered: undo of a plugin change does not retrigger; a live change of a plugin on a pad playing in the song does not alter that playback until the next scene.
- Emulator check `run-phone.sh` now taps Hold pad, changes a setting while it is held, and lets go.

## 2026-12-03: (Q33) editing a selected pass

- m3talsmith answered Q33: edit the pass. `Project::toggle_pass_step(pass, key, step)` toggles a cell of the pass (a cell is one step of the loop's grid over the pass's own length; off removes every hit of the key inside it, on adds one at the cell start). `Session::click_strip` calls it through `edit("the pass edit")`, so it is undoable, resyncs the engine, and is in the project that followers get. The step loop is untouched. The "view only" message, strip label and phone banner are replaced by "Editing pass N". Earlier HANDOFF entries below still say view only: they are history.
- Checked: core test `a_pass_cell_toggles_inside_the_pass_only`; session tests (edit not the loop, undo, play source, export differs with the edit, follower and file round trip, bad step); widget test (tap on a cell reaches the engine); `drive-passes.sh` 14 of 14 on a private display; the emulator check.
- Next, by m3talsmith: audition a held pad while editing plugins; rename saved loops in the UIs; drag clips on the phone; the window applying Tempo messages; fix `drive-app.sh`; fewer drift-correction clicks; then a shared theme and a logo slot.

## 2026-12-03: the output warning (low priority, after R2b)

- `drummachine_desktop::output_watch`: a thread runs `wpctl get-volume` and `wpctl inspect` on `@DEFAULT_AUDIO_SINK@` every 2 s, read only. It warns when the sink is muted, at zero volume, or its `node.name` differs from the one seen first. The title bar shows the warning in amber with Dismiss (hidden until the text changes). The watch runs only for device outputs, and `DRUMMACHINE_OUTPUT_WATCH=0` turns it off. With `DRUMMACHINE_LOG` it prints `output warning: ...`.
- Checked: 3 unit tests (parsers and the warning rules), and `DRIVER=drive-output.sh` on the private PipeWire (6 of 6: mute, unmute, a second private sink made default, Dismiss). It never ran against the live session.
- Not covered: hosts without PipeWire or `wpctl` (no warning), and a stream that does not follow the new default (the warning says only that it changed).

## 2026-12-03: (R2b) the loop bank and the arrangement

- Core (`bank.rs`): `SavedLoop` (a name and a copy of the strip: beats, steps per beat, hits), `Clip` (a saved loop on a bar), `Arrangement` (one lane; clips may overlap and then mix). Limits: 64 saved loops, 256 clips, bar 999, 40-char names. `LoopSource::Arrangement` and `Target::Arrangement`. Both are project fields skipped in the file when empty, so older files are unchanged. Removing a pad drops its hits from saved loops (and Undo brings them back).
- Session (`session/bank.rs`): `save_loop`, `rename_saved`, `delete_saved` (takes its clips too), `click_saved`, `arrange_saved`, `move_clip`, `nudge_clip`, `remove_clip`, `clip_blocks`, and `View::Arrangement` (refused while the arrangement is empty). All are undoable.
- Record-in: `click_saved` during a recording shifts the saved loop to the next bar the listener hears and adds it to the recorder (`Recorder::add`). It counts as recorded, so a trip with only that in it is a pass. It plays at once (`LoopSource::Hits` of the base plus what was put in) and is cut at the trip's end. Clicked in the last bar, it is held (`pending_saved`) and starts the next trip from bar 1 while armed.
- Sync: live sessions publish the whole encoded project when it changes, so the bank and arrangement reach followers and collab members with no new message. `drummachine-live/tests/loopback.rs` now checks they arrive over a real loopback session.
- Desktop (`app/bank.rs`): the Loop bank sits to the right of the pads, and the panel under the strip has Timeline and Arrangement tabs (there is no room in 830 px for both lanes). A clip drag shows its target bar and moves it on release as one undo. A clicked clip shows ◀ ▶ Remove. Plays › Arrangement.
- Phone: a third page, Bank (`ui/bank.dart`). Tap to load or record in, icons to add to the arrangement or remove, and a clip's sheet moves it a bar or removes it. Plays plays the arrangement. On a tablet all three panes show at once.
- Checked:
  - Workspace tests: 245 passing, including 5 new session tests (load, rename, delete and undo; record-in from the next bar and held into the next trip; arrange, move, remove and the view; the arrangement export; follow) and the loopback test.
  - 29 Flutter widget tests.
  - Private virtual display: `DRIVER=drive-bank.sh`, 18 of 18 checks (`~/logs/r2b/desktop`).
  - The emulator check: 41 of 41 (`~/r2b-phone`).
- Also fixed: the positions in `drive-passes.sh` (12 of 12 now) and `drive-steps-pads.sh` (8 of 8) had gone stale with the clone row and the + Pad move. `drive-app.sh` is still stale: 38 of its 53 checks fail on old positions and controls (the Format chip became a list in B, the Undo pass button, the key chip). It needs its own pass.
- Not built then: dragging clips on the phone (done since). Record-in on the phone is not in the emulator check, because uiautomator cannot read the screen while it plays. The session tests and the desktop driver cover it.
- Next: the muted-output warning (low priority).

## 2026-12-03: (R2a) pass selection; Bars copies the last bar; clone a bar

- Pass selection (R2a):
  - Session (`session/selection.rs`): `select_pass` toggles the selection, and it is refused while a recording is open. The selected pass is the loop source (`LoopSource::Pass`), so it plays alone even when muted. The strip reads `strip_steps`, `strip_beats` and `strip_is_on`, and `click_strip` refuses an edit with a message while a pass is selected (question 33 is open).
  - The selection is per window: not saved, not undone, not synced. Choosing a view, arming a recording, or removing the pass ends it.
  - Desktop: click a pass to select it, click again to clear. A right click selects it and opens its menu. The timeline header becomes "Pass N ▾" (Mute or Unmute, Remove) and Deselect. The strip label reads "Pass N, view only", and Plays highlights no view.
  - Phone: a tap selects, a long press opens the sheet (Select, Mute, Remove), and the strip shows a "Pass N, view only" line.
- Bars (m3talsmith's bug report): a longer loop copied the first bar (`tile`). Now `extend_last_bar` copies the last bar into every new bar, and the newest pass laid over a longer loop (Pass view and the next recording's base) does the same.
- Clone a bar (m3talsmith's request): a ⧉ button above each bar of the loop strip, with a tooltip. Decision: the copy is inserted right after that bar, later bars move one bar later, and Bars grows by one, up to 16; at 16 it is refused with a message. Undo takes it back ("cloning the bar"). Hidden while a pass is selected. It is on the phone too, as an icon above each bar.
- Checked:
  - Workspace tests, 236 passing, including the session tests `a_selected_pass_plays_alone…`, `arming_a_recording_ends_the_selection…` and `cloning_a_bar…`, the core tests `growing_the_loop_copies_the_last_bar_not_the_first` and `a_bar_is_cloned_into_a_new_bar_right_after_it`, and the bridge panels test.
  - 28 Flutter widget tests.
  - Private virtual display: `DRIVER=drive-passes.sh` (11 checks) and `DRIVER=drive-bars.sh` (5 checks), all passing.
  - `scripts/android/run-phone.sh`: 33 of 33 checks on the headless emulator (`~/logs/r2a/phone3`).
- Found: on the phone, Disarm then pause leaves the recording open (it ends at the loop end or with Stop), and a pass cannot be selected until then. The message says to stop.
- Next: R2b (the loop bank and the arrangement timeline), then the muted-output warning (low priority).

## 2026-12-03: (P7) the phone panels

- What changed:
  - Bridge (`crates/drummachine-bridge/src/api/mod.rs`): undo, bars, steps per bar, `type_value` over the session's typed fields (`Session::field_text` is now public), add and remove pads, `pad_detail` with the plugin chain and its settings, plugin add, remove, move, bypass and set, the timeline (`PassBlock`), pass mute and delete, `collab_status`. `Snapshot` gained bars, resolution, undo label, latency, read-only and max pads. Bindings regenerated.
  - Flutter (`app/lib`): `ui/pad_sheet.dart`, `ui/timeline.dart` (Loop and Timeline pages), `ui/collaborators.dart`, `ui/fields.dart` (typed values), and new `transport.dart`, `pad_grid.dart` (long press, Edit pads, banks, add tile), `loop_strip.dart` (scrolls sideways) and `app.dart` (phone portrait, landscape rail, tablet). `refresh` skips a rebuild when nothing changed (`sameSnapshot`, `sameDetail`), which also lets uiautomator read the screen. `main.dart` turns semantics on with `--dart-define=DM_SEMANTICS=true`.
  - `scripts/android/run-phone.sh` + `ui.sh`: the emulator (or USB phone) check. The emulator runs under `env -i` with a private `XDG_RUNTIME_DIR`. On exit it stops the qemu it started (matched by AVD and port), because `emu kill` can answer OK and leave qemu running.
- Checked: 27 widget tests; bridge tests `api.rs` and `panels.rs`; `run-phone.sh` on the headless emulator, 27 of 27 passing (`~/logs/p7b/run8`), with screenshots there.
- Not built on the phone: collab sessions (the slide-over says so), loading sounds, export other than WAV. Real-phone latency is still m3talsmith's to check.
- Next: R2 (pass selection; loop bank and arrangement timeline). Queued, low priority: a plain warning in the desktop when the default output is muted or has changed (a reported silent start turned out to be a muted output, not a bug).

## 2026-12-03: (B) every shown value editable, drum machine desktop

- The brief said the plugin sliders stay. The desktop had no sliders: plugin numbers had − and + only. Those stay, and a click-or-drag slider (21 stops) is now beside each one.
- What changed:
  - Session: `Field::{Latency, Pads, Param{pad,index,name}, PadName{pad}}` join Tempo and Bars. Numbers are held to range with a message, a plugin number takes a minus sign and a point, and a name takes text. Also `set_param`, `set_export_format`, `MAX_LATENCY_MS` and `number_text`.
  - Undo: quick changes merge only within one setting of one plugin (`history::setting`). Before, any two settings changed within 1.5 s were one undo.
  - Desktop: `typed_box` and `number_field` (generic ids), plus `dropdown` (a deferred, anchored list; one open at a time, closed by a pick or a click elsewhere) and `slider`. Dropdowns: the snap grid (was a cycling chip), the export format (was a Format cycling button) and plugin choices. Bools are On and Off. Typed: the delay, the pad count, plugin numbers and pad names.
  - Read-only by design: the playhead, the waveform, the record state, the session status and pass hit counts.
- Checked:
  - Session tests `a_plugin_number_is_typed_with_a_minus…` and `the_recording_delay_the_pad_count_and_a_pad_name_are_typed`. The workspace has 230 tests, all passing.
  - In the private virtual display: target_db typed -6.5, a slider click set pan to -0.8, a drag set ceiling_db to -45, and one undo took back only the last setting. Delay typed 12 ms, pad 1 renamed Boom, the pad count typed 10, and the target list picked rms, the format list FLAC and the grid list 1/32.
- Next: B in the controller, monitor and collab apps, then P7.

## 2026-12-03: (A) loop length in bars; the one-bar export report

- The report: a one-bar loop at 160 BPM, several trips recorded, and an export of 1.5 s.
  - I could not reproduce it. Headless, three trips gave three passes and a 4.5 s Song export. In the GUI (virtual display), four trips gave four passes on the timeline. The bridge uses the same `export_mix`.
  - Song export already covers every pass in turn. Export follows what plays, though: in **Loop** or **Newest pass** view it is one loop (1.5 s at 160 BPM, one bar). That is the likely cause. Each trip is one bar, so to get longer passes the loop has to be longer.
- What changed:
  - Core: `Project::set_loop_bars(n)` (1 to `Loop::MAX_BARS`, 16) and `Loop::bars()`. `tile(hits, from, to)` repeats a pattern into a longer loop or cuts it.
  - Session: a typed-field mechanism, `Field::{Tempo, Bars}`, with `begin_typing`, `typing_key`, `apply_typed`, `cancel_typing` and `typed`. The old `bpm_edit` calls wrap it, and it is ready for B's plugin fields.
  - Session: `set_bars`, `nudge_bars` and `bars`. In Pass view the newest pass is tiled to the loop length for play and for the next recording.
  - Desktop: the loop strip has **Bars** [−][field][+] before Steps per bar. The field is `number_field`, which the tempo field now shares too. A click elsewhere cancels typing.
- Checked:
  - Session tests `bars_are_typed_or_nudged…`, `a_two_bar_loop_at_160_bpm_records_two_bar_passes_and_the_song_export_has_every_trip` (3 passes of 8 beats, export 9.0 to 9.6 s), `after_a_length_change_the_newest_pass_repeats…`, and core `tiling_repeats…` and `the_loop_length_is_set_in_bars`. The workspace has 228 tests, all passing.
  - GUI in the private virtual display (DISPLAY=:99, private XDG_RUNTIME_DIR, null sink): Bars typed to 2 at 160 BPM, the pattern repeated into bar 2, and two two-bar passes recorded (bars 1–2 and 3–4).
- Next: B (editable values everywhere), then the P7 phone panels (with a phone Bars control), then R2.

## 2026-12-03: CA in the drum machine: following the session, and who may listen

- What changed:
  - `CollabMode` (drummachine-live) keeps the host and its addresses from the local view. Each tick it:
    - syncs the session transport every `SYNC_MS` on the engine clock (`set_clock`);
    - sends `control` (gated by `transport.control`);
    - refreshes a `PeerGate` for `route.connect` every `RE_AUTH_MS`, retrying after 1 s on an error.
  - `Session::{set_external_transport, take_transport_request, show_playing}`: Play and Stop become requests. The display follows the session, and an armed recording starts or ends with it.
  - The desktop's `Collab::follow_session` runs every poll (4 ms), with `SuiteFollow` moving the engine.
  - `route_link send --collab PROJECT [--registry DIR] [--transport collab]`.
- Checks:
  - `tests/collab.rs`: against a stand-in collab app and a real transport host under the host's key, the follower syncs and the gate allows the allowed peer and refuses the others. `control(Start)` rolls the host's transport.
  - A session test covers the external transport.
  - The workspace passes fmt, clippy and tests.

## 2026-12-03: route_link names and a simulated device latency (for the monitor, S1b)

- What changed: `route_link send --name NAME` publishes `NAME/out` (default `dm`), so two instances can be heard side by side. `--device-latency FRAMES` delays the output by that much, as a device with that output latency would play it (a preallocated delay line, nothing allocated while rendering), and writes `latency=FRAMES` after the address in the link file as the port's reported latency record. `sink --from NODE` picks the sender's node (default `dm`).
- Used by the monitor's S1b check (see the monitor's HANDOFF): two instances following the session transport, the second with 1024 frames, lined up by its latency record to within 0.12 ms.
- Checks: fmt, clippy `-D warnings`; the example only (no library change).

## 2026-12-03: following the session transport (S4)

- What changed: weirdnet-songnotes 0.10 (its `transport` module: a session host's plan of beats on session time, with starts and tempo changes on bars). New `drummachine_live::suite::SuiteFollow` turns each segment of the plan into a P6e follow `Start` on this engine's clock, and asks the caller to set the project's tempo first when a segment changes it. `route_link send --transport LINKFILE` follows a transport host (weirdnet-songnotes' `metronome host`) instead of playing at once.
- Measured (one machine, four processes: metronome host 100 bpm then 120 from a bar, `route_link send --transport`, the controller's `click_source --transport --hold 25`, the controller's `mix --check click:dm`, 20 s takes spanning the change): aligned at 80 ms, dm minus click median −0.81 ms and −0.71 ms (10th to 90th percentile within −1.02 to −0.46); unaligned −26.79 ms. The drum machine took the tempo at the bar; follower error 0 to 1 frames once started.
- New test `tests/suite.rs`: a host on a clock 3 s ahead, in-process syncs; start, the session tempo, a tempo change at a bar and a stop, follower within 256 frames.
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace`, CI.
- Not tested: two physical machines; the collab app as the transport host (it will host `/songnotes/transport` in CA).

## 2026-12-03: weirdnet-audio-stream 0.3

- What changed: `route_link` and the desktop use weirdnet-audio-stream 0.3 (0.3.1). Its sender stamps `epoch_ns` on the frame it reads, no longer a block early, and re-sends it every second. The controller's S3 proof aligns this stream with another to within about 2 ms (see the controller's HANDOFF).
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace`.

## 2026-12-03: the drum machine's output routed to another process (S2)

- What changed: weirdnet-audio-engine 0.5 (the router) and weirdnet-audio-stream 0.2 with feature `route` (the remote executor). New example `drummachine-live --example route_link`, with two roles:
  - `send`: the starter project playing into a 48 kHz router source `dm/out` on a clocked device, sent to the nodes the graph routes it to. Only peers listed in an allow file may listen, standing in for the collab project granting `route.connect`.
  - `sink`: a 44.1 kHz router on a clocked device with optional drift. It receives `dm/out` into a tap, prints the link's numbers every second, and writes what it heard to a WAV.
- Measured (one machine, two sink processes, loopback TCP; sink device 150 ppm fast; 30 s):
  - Whole delay 38.9 to 47.0 ms: transit 3.2 to 4.1 ms plus a 35 to 42 ms playout buffer against a 40 ms target.
  - Clock offset 2001.50 ms ±6 µs (the difference between the two processes' clock starts). Clock drift within ±1.2 ppm (the same clock underneath).
  - The audio drift read by the trim is +900 ppm in the first 3 s while the start settles. It crosses zero at 12 s and holds at −132 to −169 ppm from 15 s, against a true −150 (the sender runs 150 ppm slow against the sink).
  - 4096 samples are missing at the start, before the buffer fills; none after that.
  - The heard WAV is 30 s, rms 0.107.
  - A sink not in the allow file is `Denied("no route.connect for this peer")`, hears silence, and exits with 3.
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace`, CI.
- Not tested: two physical machines (the example takes `--listen` and a copied link file for that); the collab app as the authoriser. weirdnet-audio-record still depends on weirdnet-audio-stream 0.1, so both versions are in the lock.

## 2026-12-03: steps per bar, adding and removing pads, undo for every change

m3talsmith asked for both before S1.
- What changed:
  - Core: `Grid::{ALL, steps_per_beat, from_steps_per_beat, name}`, `Loop::{resolution, steps_per_bar}`, `BEATS_PER_BAR`.
    - `Project::set_resolution` sets the subdivision and the snap grid and returns `Resnapped`. A finer grid keeps every step; a coarser one moves off-grid loop steps to the nearest new step, merging duplicates per pad. Passes keep their ticks.
    - `Project::add_pad` and `remove_pad` (returning `RemovedPad`): steps, pass hits, and an instrument no other pad uses.
    - File format: no change and no migration needed. `subdivision` was always stored, so old files open as 1/16 (test `a_file_from_before_the_step_resolution_loads_at_sixteen_steps_a_bar`).
  - Session: `set_resolution`, `add_pad(Option<&Path>)` and `remove_pad(i)`.
    - Before a pad change, the current keys are filed by key id (`remember_project`), so the remaining pads keep theirs. A new pad gets the first free default key.
    - `session/history.rs` is a snapshot undo of the project. It covers every `edit` plus the snap and grid settings, recorded passes, and pass delete, mute, re-snap and commit.
      - It is capped at `MAX_UNDO` = 100. Quick tempo or setting nudges merge.
      - Pad changes also restore the filed keys; a plain rebind is not undone.
      - `open` and `follow` clear it.
    - Ctrl+Z calls `undo()`. `undo_pass` stays for the phone bridge (P7 can switch it to `undo`).
  - Desktop: the Steps per bar row and + Pad / + Pad from WAV in the loop strip header, alternate beat shading with a 3 px gap at each bar, a ✕ on each pad, and the header's Undo. A panel left open on a pad that undo took away closes.
- Checks:
  - Core: unit tests plus `render.rs` `steps_at_every_resolution_render_on_their_exact_frames`.
  - Session: six new tests:
    - steps per bar and its undo;
    - a press snapping to 1/32;
    - add, also from a WAV, with Load still working;
    - remove, with keys kept and undo;
    - undo coverage, merging and the cap;
    - a follower taking the pad and steps changes.
  - Workspace tests: 221 passed.
  - `DRIVER=drive-steps-pads.sh scripts/virtual/run-app.sh OUT` passed every check in a virtual X server with a private PipeWire (screenshots: 32 cells a bar, 1/8T, 9 pads, pad 2 removed).
- Limits:
  - The phone has no buttons for these yet. The bridge's snapshot already sends `steps`, so its strip follows the resolution.
  - With 64 beats at 1/32 (512 cells), the strip is wider than the window.
  - No redo.

## 2026-12-03: C6 ducking under talkback

- What changed:
  - `drummachine-live::collab::CollabMode` asks the collab app `Talking` every 100 ms (`TALK_POLL_MS`, through `weirdnet_songnotes::local::talking`) and exposes `talking()`.
  - The desktop in collab mode runs a `Ducker`: the master gain drops by `DRUMMACHINE_DUCK_DB` (default 6, 0 is off) with an 80 ms attack and a 500 ms release, and the strip shows "talkback: music ducked".
  - weirdnet-audio-engine 0.4.1 ramps gain changes across one block, so ducking does not click. weirdnet-songnotes is now 0.9.
  - `scripts/virtual/drive-collab.sh`: the host's Editor button moved below the collab app's new talkback controls (25/25 again).
- Checks: `tests/collab.rs` sees `talking()` follow the collab app. The collab repo's `scripts/virtual/run-talk.sh OUT DRUMMACHINE_BIN` runs this drum machine in collab mode on a private PipeWire, and it logs `duck gain 0.507 talking true` while the host talks. Workspace tests: 209 passed.

## 2026-12-03: C5 collab mode (the drum machine as a stage app)

- What changed:
  - `drummachine-live::collab::CollabMode`. Every `RE_AUTH_MS` it asks the collab app on this machine (found in the owner-only local registry) for the fresh view and the host's certificate, using weirdnet-songnotes 0.8 `local::view_from`. The collab app reports the drum machine's presence to the host. `gate(permission)` decides from the fresh view, else from the stored certificate until it expires (the collab app closed), else locked. `open(panel)` asks the running collab app, else starts `$DRUMMACHINE_COLLAB` (default `collab`) with the deep link, else returns the link to copy. The certificate is stored in `songnotes/drummachine/stage.json` under the data folder (`DRUMMACHINE_STAGE_STORE` overrides).
  - Desktop: `--collab PROJECT` (an id or a `weirdnet-songnotes://collab/…` link). It cannot be combined with `--share`/`--join`. The live row becomes the strip: Open in Collab, Why read only? (opens Settings), the people with roles and apps, and the status line. Edits are read only with the host's reason while `project.edit` is not allowed. Another read-only reason (the project lock, following a live host) is left alone. Starting a stream or dry out needs `stream.publish`, Share take needs `stream.record`, and Listen and play-along need `stream.subscribe`. Stopping is always allowed.
  - `instance::Registry::default_dir` reads `SONGNOTES_REGISTRY` first, so the drum machine and the collab app share one folder.
  - The drum machine never holds the user's key. It runs under its own instance key and is trusted because it is listed in the registry.
- Checks:
  - `tests/collab.rs`: a stand-in collab app on loopback covers the view, the gates, the strip, Open, and the stored certificate after the app is gone. An edited certificate file is refused.
  - `scripts/virtual/run-collab.sh` passes 25/25 in a virtual X server (env -i, a private runtime folder, no inherited DISPLAY or WAYLAND_DISPLAY). It runs a host and a guest collab app, each with its own registry, and the guest's drum machine in collab mode:
    - viewer → read only, with the host's reason;
    - Open in Collab and Why read only? open the guest's collab app at the right panel;
    - the host makes the guest an editor → edits allowed;
    - the guest closes the collab app → the stored record keeps deciding;
    - a drum machine started with the collab app closed restores editor from the certificate;
    - no `/songnotes/collab` client in the drum machine, and `--collab` with `--share` is refused.
- Limits: in collab mode the P6b live session (following the host's project, listen-along) is not offered yet. It still runs under the drum machine's own key, and joining it through the collab project comes with S1. After the collab app closes, the host shows the drum machine as present until its presence expires.

## 2026-12-03: P6e several instances, follow-transport and the headless recorder

- What changed (in `drummachine-live`, with a thin desktop layer):
  - `instance`: instance ids (`dm-…`, or `--instance NAME`) and instance-qualified port ids (`drummachine.<id>/dry`, `/out`, weirdnet-audio-route `PortId`); a project lock file (`.drummachine.lock`: instance, process, time; a lock left by a process that ended is taken over); the output destination (`device`, `none`, `both`); a local registry, one JSON file per running instance or master in `$XDG_RUNTIME_DIR/songnotes/instances` (owner-only; `DRUMMACHINE_REGISTRY` overrides). Only the user's own processes can write there, so the transport service and the stream server trust exactly the peers listed in it (a person's own instances on one identity, as the policy allows).
  - `follow`: the messages `Prepare`, `Ready`, `Start`, `Stop`, `Locate`, `Tempo`, `Beacon` on `/drummachine/transport/1`. Every process keeps its own monotonic clock; the master's is the session clock and each instance learns its offset from the master's messages (the largest master-minus-local time seen: the true offset less the smallest one-way delay). `Start` says which transport frame plays at which session time. Engine commands land at the next block, so the follower works out which block that is from the engine timing and starts or locates on the exact frame due then; when the device clock drifts it locates again once the error passes its tolerance (half a block). A beacon repeats the plan, so an instance that missed `Start` joins mid-loop on the right frame, with its loops counted from the plan.
  - `bus` and `along`: a device-output tap after the listen mix (exactly what goes to the device), streamed as `out` and stamped where it is heard (position plus the instance's output latency).
  - `clocked`: a manual sink on its own clock with injectable drift (used for output `none` and in tests). `headless`: `FollowRun` (the window's transport posting and following) and a whole windowless instance. `master`: finds instances, prepares, starts on one session time, beacons, records each instance's dry stem and device output into a weirdnet-audio-record take with a latency record per source; `take_of` builds the manifest.
  - Examples: `follower` (a headless instance), `master` (the headless recorder: one WAV per source, `mix.wav` as the sum of the dry stems, `manifest.json`), `starter` (saves the starter project).
  - Desktop: `--instance`, `--follow`, `DRUMMACHINE_OUTPUT`, `DRUMMACHINE_OUTPUT_LATENCY` (default the device buffer); a project open in another live instance opens read only; the status strip shows the instance, its output and the follow error. The transport unwrap no longer mistakes a small locate back for a loop end. Core: `Live::locate`, `Live::play_from`.
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace`. Follower on a simulated manual sink (256 and 480-frame blocks, ±80 ppm, different clock zeros, 0.2–0.5 ms delivery): both start 0.22 ms after the session time and stay within 320 frames over a minute. `tests/follow_net.rs` on real engines and nodes: two instances on clocked sinks (256 and 480-frame blocks, ±1000 ppm, output latencies 0 and 1024) start 2–11 frames apart and stay within 260 frames (one block is 480), the 256-frame one corrects once; the take's four sources are equal in length, the mix equals the sum of the stems to 1e-6, the manifest holds latency 1024 and offset 1024 for the late device output, and each device output lines up with its dry stem at lag 0 once aligned. Lock, registry and unwrap unit tests. Virtual display (`scripts/virtual/run-follow-desktop.sh`): two windows on one project (output both on a private PipeWire null sink, and output none), the second opens it read only, the master starts, follows and records both: 14 of 14. The P6b–P6d virtual runs still pass.
- Measured (two follower processes and the master as separate processes on the dev machine, loopback, `scripts/virtual/run-follow.sh`, 10 s, ±200 ppm, latency 1024 on one): positions compared on the wall clock every 100 ms: first difference 2.1 frames (0.04 ms); largest 192 frames (4.0 ms), which is the two instances drifting apart up to their tolerances (128 and 240 frames) with no locate needed in 10 s; the two clock offsets agree to 25 µs; `Start` round trip 0.42 ms; the take: four sources of 480 256 frames, no gaps or duplicates. Stated tolerance: each instance stays within half its block of the session time, so two instances within one block of each other.
- Not done or not verified: drift is corrected by locating (a jump, audible as a click on a sustained sound), not by resampling; `Tempo` reaches the window, which keeps its project's tempo (changing it from the master is not built); the output latency is the device buffer as reported, not measured with a loopback; the device-output tap is the block sent to the device, not a capture of what the speaker played; one machine only (the session clock across machines is the same offset method, untested over a real network); no master window (the master is a command); the lock is advisory and a crashed instance's lock and registry entry stay until the next instance finds the process gone.
- Next: C5 (collab-app-managed sessions).

## 2026-12-03: P6d record-along (recorded first, then live)

- What changed (all in `drummachine-live` and the desktop shell):
  - `stage`: SongNotes stream metadata (`StageStreamMeta`: app, project, tempo, bars, loop ticks, Dry or Mix, lineage, the take's start) and sample-exact loop markers in frame metadata (send time, loop index, the sender's frame in its loop and its loop length; a listener at another rate places it by ratio). `take_stream` turns a dry take into a stamped recorded stream.
  - `align`: the stream input's aligner. Recorded, exact (the whole take is fetched first and plays at its stamped place every loop); live, bar-aligned (the same place on your loop a whole number of bars later; the bar delay is the smallest that covers measured delay plus jitter, and only grows); live, immediate with a trim. A live frame that misses its slot is dropped and counted, never played elsewhere. Per-source gain and mute.
  - `bus`: the render wrapper now carries the transport (posted by the window from the engine timing, unwrapped across loop ends), a dry tap with each block's loop position, and four input slots fed by commands from the network side; buffers the audio thread is done with go back to be freed off the audio thread.
  - `along` and `LiveNet`: your dry stream (`dry`), your last loop as a stamped take (`dry-take`), and `play_along(user, mode)` for a take or live playing. Members serve their dry stream to the people in the host's feed, so streams go both ways.
  - `consent::may_record`: recording a stream needs `stream.record` in your role and consent from every owner in its lineage (weirdnet-songnotes `can_audio`); your own audio is always yours.
  - Desktop: a record-along row (Dry out, Share take, Take …id and Live …id for each person online); stats in the log every 2 s.
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace`. Unit tests for the aligner (exact take placement and wrap, live one bar later with jitter, late frames dropped and never misplaced, bar choice, immediate prebuffer and trim, mute and gain) and the loop offset. Integration: a take at 48 kHz lands on a 44.1 kHz listener's own beats exactly; live frames with 150 frames of delay and 60 of jitter land one bar later with none misplaced; the permission and lineage cases. Two real nodes on loopback with independent transports: A's take lands exactly on B's frames 0 and 12 000; A's live playing lands exactly one bar later (24 000 and 36 000) with 0 late. Virtual display (`scripts/virtual/run-along.sh`, two instances, null sink): 10 of 10.
- Measured (two processes on the build machine, loopback, direct): the whole take arrives (115 200 frames); live: 583 frames, one-way delay mean 0.36 ms, jitter 1.63 ms, bar delay 1, 0 late.
- Not done or not verified: the collaborators panel beyond the per-person Take and Live buttons (gain, mute and solo exist in the API, not in the window); record-arm monitoring options; a take render with the monitor mix baked in (the `may_record` check exists for it; takes stay events plus dry audio); a sample-accurate audio measurement of the alignment through the real engine and device (the exact placement is proven with simulated audio threads; the window's transport is read every 4 ms from the engine timing); resampling and drift correction between devices; two real devices, a relayed path and a recorded jam (only the build machine is in reach).
- Next: P6e (instance ids, project lock, output destination, follow-transport, headless recorder on weirdnet-audio-record).

## 2026-12-03: P6b live sessions and P6c listen-along

- What changed:
  - `drummachine-session`: read-only follow mode (`set_read_only`, `follow`, `missing_sounds`, `put_sound`, `sound`). While following, edits, snap, grid, undo, delete and arming are refused with "Read only: …"; pads and play still work.
  - `drummachine-live` (new crate, no window, no audio device): a weirdnet-net node running the `/songnotes/live` protocol from weirdnet-songnotes 0.6 (standalone host mode: the drum machine hosts with its own identity, members join by a `weirdnet-songnotes://` link). The session state is the project as JSON; the sounds go separately over `/drummachine/sounds/1`, served only to members and checked by hash. A member is let in by the host, follows the project read-only, and takes over as host when the host leaves (signed handover) or is lost (the standby handover, after 6 s). Kick ends the member's session. Identity key: `identity.key` next to the settings file (`DRUMMACHINE_IDENTITY` overrides), mode 0600.
  - Listen-along (P6c): `bus::wrap` puts a tap and a mix around the engine's render callback (rtrb rings, no locks or allocation on the audio thread). The host streams its master out as raw PCM f32, 10 ms frames, over weirdnet-audio-stream 0.1 (stream `master`; stream metadata names the app, class and project; each frame carries the sender's wall-clock time in its metadata so a listener on agreeing clocks measures the one-way delay). Only session members may subscribe. Members mix it in after a 40 ms prebuffer. The take (up to 120 s) stays as the recorded, seekable stream `master-take` when streaming stops.
  - Desktop: a session row in the header (Share copies the link; Let in; Stream for the host, Listen for members; who is online; Leave), `--share` and `--join LINK`, leave on quit and on `DRUMMACHINE_EXIT_AFTER_MS`. `DRUMMACHINE_LOG` prints `live: …` lines, including listen statistics every 2 s.
  - The workspace carries the vendored libp2p-swarm patch (see `vendor/README.md`), the same as the collab app, so GPUI and weirdnet-net share one lock file.
  - CI: frees runner disk space and uses line-table debug info (the first run with weirdnet-net passed every check but its cache save ran out of disk).
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace`. drummachine-live loopback tests on real nodes: join, approval, project and all 8 sounds arrive, a host change arrives, graceful handover, a lost host replaced by the standby, kick; listen-along: a member hears the tone, a member that subscribes and never reads costs the other nothing (0 missed), a stranger is refused, the take plays from 1 s in. Virtual display (`scripts/virtual/run-live.sh`, two instances, private PipeWire null sink): 17 of 17 checks.
- Measured (two processes on the build machine over loopback, direct path, 6.7 s of stream): one-way network delay mean 0.42 ms, min 0.34, max 0.73; jitter 1.94 ms; 0 gaps, 0 underruns, 0 dropped. What a listener hears is that plus the 40 ms prebuffer plus its device buffer.
- Not measured or not done: a relayed path (no relay is reachable from the build machine's test setup; the stats line reports `path=direct|relayed`); two separate machines; a member re-listening automatically after a host change (they press Listen again); kick and approve-one-person in the window (Let in admits everyone waiting); collab-app-managed sessions (C5).
- Next: P6d record-along (recorded streams first), then P6e.

## 2026-12-02: P7, the Android app (emulator-verified); P8 packages verified

- What changed:
  - `drummachine-session` (new crate): the Session and layout moved out of the desktop crate so the GPUI shell and the phone share them. The desktop re-exports both. Added a multi-finger touch API (`touch_down`, `touch_up`, `release_touches`) next to the single-mouse path.
  - `drummachine_bridge` (new crate, flutter_rust_bridge 2.13): a control thread owns the non-Send Session; the API is a thin command and snapshot layer. The package name has an underscore on purpose (cargokit looks for `lib<package>.so`; with a hyphen the library built but never reached the APK, and the app died at `System.loadLibrary`).
  - `app/` (Flutter): pad grid with a `Listener` per pad (multitouch), loop strip, transport with typed tempo, save and WAV export, lifecycle release and save, rotation. 12 widget tests with a fake backend. `docs/android.md` has the facts and the commands.
  - Package verification (P8 follow-up): nfpm 2.49.0 pinned under `$TOOLS`; the deb, rpm and Arch packages build in an Ubuntu 24.04 container (`scripts/dist-linux-container.sh`) and install and run in throwaway containers (`scripts/package-smoke.sh`: debian:stable, fedora:latest, archlinux:latest). Finding: a build on the build machine (glibc 2.44) fails on Debian stable with `GLIBC_2.43 not found`; the container build (glibc 2.39) works on all three. See `docs/packaging.md`.
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace` (with ffmpeg required), `flutter test` (12), release validate. Headless emulator (x86_64 debug build): the app starts, AAudio opens at 48 kHz, a held pad lights, play moves the playhead, a step toggles, a typed tempo of 140 applies, Save and Export write files, the project returns after a force stop, landscape lays out. An arm64 release APK builds (22.2 MB).
- Not verified: sound and latency on a real phone (the emulator has no audio); real multi-finger input on hardware; whether the Flutter pointer path is tight enough or a native touch view is needed (the `DrumBackend` seam keeps that change in `pad_grid.dart`); signing and a store channel; export formats other than WAV on mobile (ffmpeg is never bundled); aarch64 Linux packages, Nix flake, Arch recipe, real icon art, CI jobs for the container packaging.
- Decision for m3talsmith: is a first `--pre alpha` release wanted? None has been cut. Try the phone build: `docs/android.md` (build the arm64 release APK, `adb install`).
- Next: P6 and later stop at the collaboration boundary; nothing else on the plan is pending without m3talsmith.

## 2026-12-02: P8, export formats and Linux packaging; typed tempo and loop strip resize (m3talsmith's requests)

- What changed:
  - Export: `ExportFormat` and `export::encode` in core (WAV in Rust; FLAC 24-bit, MP3 LAME VBR q2, Opus 160 kbit/s through the media crate's ffmpeg runner). The window picks the format from the file name; a Format chip sets the suggested extension; a missing ffmpeg is a message that names `DRUMMACHINE_FFMPEG` and says WAV works. CI installs ffmpeg and sets `DRUMMACHINE_REQUIRE_FFMPEG=1` so the real-ffmpeg tests cannot skip there.
  - m3talsmith's requests: the loop strip is resizable (drag the grip under it; double click resets; saved as `loop_strip_height` in settings; default shows every pad row, so the default window is now 1100 by 830); the BPM number is typeable (click, digits, Enter applies, Escape or a click elsewhere cancels, limited to 20 to 400, bad text refused; pad keys, Space and the arrows do nothing while it is open; the − and + buttons and Up and Down still work when it is closed).
  - Packaging (Linux x86_64 only): `scripts/dist-linux.sh` (tar.gz, zip, a user-level `install.sh`, and nfpm deb, rpm and pkg.tar.zst when nfpm exists), `packaging/` (desktop entry, placeholder icon, nfpm configs), `--version` and `--help`, `release.toml` with opt-outs, the vendored `scripts/weirdnet-release` (validated in CI), `docs/packaging.md`.
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace`; virtual-display run (release, null sink) all passed, including: FLAC, MP3 and Opus through the real file dialog (ffprobe: flac 48 kHz 2 ch 24 bit, mp3, opus), the Format chip, a pad silent while the tempo is typed, Enter, Escape, a limited tempo, a click away, strip drag up and down with the saved height, the double click reset. The built archive: `--version` runs, `install.sh` installs and removes in a temporary prefix, `desktop-file-validate` is happy, no build path is in the binary.
- Not verified at the time (the packages have since been verified, see the P7 entry above): aarch64; Nix flake; Arch recipe; signing; real icon artwork. Listed in `docs/packaging.md`. No release was cut: the project is not shareable yet and the plan says not to ship before M1.
- Decision for m3talsmith: install nfpm (a Go tool, or pinned from its release) on the build machine so the three package formats get built and tested? And is a first `--pre alpha` release of the desktop app wanted?
- Next: P7 (Android); P6 and later stop at the collaboration boundary.

## 2026-12-02: P5b, the pitch plugin

- What changed: released `weirdnet-audio-plugin` 0.3.0 with `weirdnet.pitch` (semitones, cents, preserve_length, quality). The drum machine uses it from the pad plugin panel like any other plugin (the panel lists whatever the registry has, so pitch and duration appear with no UI change). With `preserve_length` on, the length stays and Signalsmith Stretch moves the pitch; off, the sound is resampled (cubic) and the length changes by 1 / ratio.
- Deviation from the plan: the plan puts pitch in the instrument chain, before the follow-tempo stretch. The window edits the pad's (key) chain, which runs after the stretch, so a pitch change on a follow-tempo pad redoes that pad's stretch jobs. The model already has the instrument chain; showing it in the window is not built. Nothing else depends on this.
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace` (adds a session test: both plugins are offered; pitch keeps the exported length; duration with a ratio above 1 lengthens it). CI below.
- Not tested: quality by ear; the pitch UI in the virtual display (the session test covers the logic through the same calls as the buttons).
- Next (then): see the P8 entry above.


## 2026-12-02: P5, the duration plugin and follow-tempo

- What changed:
  - Released `weirdnet-dsp` 0.2.0 and 0.2.1 (the `stretch` feature: `time_stretch` to an exact length and `pitch_shift`, over Signalsmith Stretch) and `weirdnet-audio-plugin` 0.2.0 (`weirdnet.duration`: stretch keeps pitch, trim cuts with a fade). Found and fixed on the way: the library returns silence for sounds under about 60 ms, so dsp 0.2.0 must not be used for stretching (0.2.1 pads short sounds).
  - Core: follow-tempo in the chain (instrument chain, stretch, key chain), `follow_ratio` (half-percent steps, 0.25 to 4), and `SoundBank`: a content-hash cache with an LRU cap and a worker pool, so a tempo change never blocks and a replaced tempo drops its queued stretch. `Live::poll_stretch` tells the caller to rebuild the scene from the cache.
  - Desktop: a Follow tempo button per column and "stretching N…" in the status line. `docs/core-model.md` and `docs/desktop.md` describe it.
- Checks: fmt, clippy `-D warnings`, `cargo test --workspace` (core adds 7 follow-tempo tests: length and pitch at four tempos, no stretch when off, ratio rounding and limits, export length, live never waits and ends equal to the export sample for sample, a dragged tempo drops stale stretches and a known ratio is instant, a broken chain is an error; desktop adds a session test). Virtual-display run (release, null sink): everything from P4 still passes, plus follow on, ten tempo steps queue a background stretch that finishes, a stretched sound plays, follow off. Press to block start at buffer 256: median 2.9 ms, p90 4.4, max 5.3.
- Not tested: quality by ear (the listening step of the P0 stretch spike still needs m3talsmith), long loops (a 30 s sample), many stretching pads at once on a slow machine, Android (signalsmith-stretch builds C++ with bindgen; the Android build belongs to P7).
- Left: the pitch plugin (P5b); the waveform preview shows the source, not the stretched sound; `Best` quality equals `Good`.
- Next: P5b, then P7 (Android).


## 2026-12-02: P4, the full desktop UI and recording

- What changed:
  - Core: recording a pass (overdub or replace, snap with strength, raw positions kept until commit), pass operations (undo, mute, delete, snap again, commit), project editing (steps, sounds from WAV files, plugin chains, gate or one-shot, pad names), scenes that loop a pass, the timeline or given hits, and local settings for pad keys. All in `drummachine-core`, tested without a display.
  - Desktop: the window now has the header (play, stop, record, undo pass, tempo, open, save, export WAV), what plays (loop, newest pass, song), snap controls and recording mode, pad columns with a waveform, key chip, step stepper, load or export sound, gate toggle and a plugin panel, a key-conflict bar (swap or take), a loop strip with a ruler, a timeline strip (click a pass to mute, right-click to remove), and a status line. Shortcuts: Ctrl+R record, Ctrl+Z undo pass, Ctrl+S save, Ctrl+O open, Ctrl+E export, Up and Down tempo. Open, Save and Export use the system file dialog (portal).
  - `Session` stays the tested library; `app.rs` only draws it. `DRUMMACHINE_LOG` also prints each status message (the drive script reads them).
  - `scripts/virtual/drive-app.sh` now also records a pass, undoes it, learns and conflicts a key, checks the saved settings, and exports the mix through the real file dialog.
- Checks: fmt, clippy `-D warnings` and `cargo test --workspace` pass (core 82, desktop 39, plus golden, live, render and edit suites). CI green for 892f845 and 474912f. The virtual-display run (release build, buffer 256, null sink) passed every check: hot key, click, chord, loop, gate, modifier release, 25 latency samples (median 2.4 ms, p90 4.1 ms, max 5.3 ms to block start), recording a pass, undo, rebinding, a taken key, Escape, a saved setting, an exported 24-bit WAV (RIFF, 684 KB), maximize and close. Screenshots are in the run folder, read by me.
- Not tested: Open and Save through the file dialog (same code path as Export, but only Export was driven), real audio hardware, other hotkey presets, large projects (a scene rebuild runs on the UI thread), non-WAV sounds, the song view by ear.
- Left in the UI: waveform is peaks only (no trim), plugin parameters use steppers (no sliders), tempo has no text entry, pad rename has no text input (the session API exists), Qwertz, Azerty, Dvorak and Colemak presets, MP3, Opus and FLAC sounds and export (P8).
- Next: P5, the duration plugin and follow-tempo.

## 2026-12-02: P3, the live engine and the desktop window

- What changed:
  - `weirdnet-audio-engine` 0.3.0 (released: tag v0.3.0, crates.io) adds the real-time engine: `engine(config, options)` returns a control `Engine` and an `EngineAudio` for the sink; commands (press, release, play, pause, locate, set scene, gain, panic) go through a bounded lock-free queue and apply at the start of the next block; events (voice started and ended, scene retired, rejected) come back; a scene swap keeps the cursor and lets old voices finish; `Timing` maps output frames to the monotonic clock; a dry bus with an optional tap. No allocation in the callback (tested).
  - `drummachine-core::live::Live` plays a project through it (`set_project` builds a looping scene; pad press and release; hot key tracker output goes straight in). `starter` is an eight-pad synthesized kit with a 16-step beat.
  - `drummachine-desktop` is a GPUI window: chromeless, pad grid, hot keys through the tracker, mouse press and release, play and stop, Space and Escape, lit pads from engine events, cpal output (PipeWire selectable). Logic is in a tested library (`Session`, `window`, `layout`, `audio`). See `docs/desktop.md`.
  - `scripts/virtual/run-app.sh` runs the app in Xvfb with a private PipeWire and drives it with xdotool, listening on the null sink.
  - CI installs the system packages GPUI and cpal need.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo test --workspace` pass. Virtual-display run at device buffers 128, 256 and 1024: all checks passed (hot key, mouse, chord, loop, gate and modifier release, maximize by double click, close); press to block start has a median of 1.2, 3.1 and 10.3 ms (`docs/desktop.md`).
- Tempo note: a live loop is a whole number of frames, so each pass is off by at most half a frame (about 10 microseconds at 48 kHz) from the exact tempo, and that error repeats every pass, so against an ideal clock it grows (about 1 ms after 100 passes in the worst case). The offline render uses the exact tick arithmetic per event. Anything that needs the loop to sit on an exact tempo (collab beacons, P6e) must count in ticks, not in loop frames.
- Not tested: real audio hardware and its output latency, a real Wayland compositor and Hyprland, GPUI under a compositor (openbox keeps its own frame), macOS or Windows, loops longer than a few minutes.
- Left: the full UI (P4), recording, rebinding and configuring pads.
- Next: P4, recording with snap on commit, versioned overdub passes, the timeline strip and rebinding.

## 2026-12-02: P2, the model, the offline render and the project file

- What changed:
  - `weirdnet-audio-engine` 0.2.0 (released from its own repo) adds `Scene` and `SceneRenderer`: one mixer for a device callback and an export.
  - `drummachine-core` gained `model` (Project, Instrument, PatternKey, Loop, Pass, Timeline), `time` (960 ticks a beat, Tempo), `quantize`, `content` (BLAKE3 store), `file` (a folder with `project.json` and `audio/`) and `render` (loop, pass, timeline or one key, with cut, keep and wrap tails; WAV 16, 24 or float). Pads, steps, tempo and trigger are per project and independent. How it fits: `docs/core-model.md`.
  - A project renders to a byte-stable golden WAV (`tests/golden/`), and a save and load round trip gives back the same project and audio.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo test --workspace` pass: 61 unit tests (25 are the hotkeys), 4 golden, 13 render, 1 integration. The golden WAV does not use `sin` or `powf`, so it should hold on other platforms; it ran on Linux only.
- Not tested: the golden bytes on macOS or Windows (CI here is Linux), loops longer than a few minutes, and large sounds.
- Left: live looping, press-to-play and a window (P3).
- Next: P3, the real-time engine in `weirdnet-audio-engine` (transport, queues, scene swap, monitor bus) and a GPUI window with pads.

## 2026-12-02: P1 crates released, `incubator/` removed

- What changed (m3talsmith's go-ahead, with the collective rules followed):
  - `weirdnet-dsp` 0.1.0 and 0.1.1, `weirdnet-audio-plugin` 0.1.0 and `weirdnet-audio-engine` 0.1.0 are public repositories under WeirdBrains, on crates.io; the f32 `Waveform` is `weirdnet_media::waveform` in `weirdnet-media` 0.2.0. Each repo has CI (Linux, macOS, Windows), `HANDOFF.md`, a changelog and the vendored `weirdnet-release`. `weirdnet-media` also moved from the Python release script to the Rust one.
  - This repo now pins the published versions (`weirdnet-media` 0.2.0, `weirdnet-audio-plugin` 0.1.0, `weirdnet-audio-engine` 0.1.0) and `incubator/` is deleted. `crates/drummachine-core/tests/weirdnet_audio.rs` mixes, runs a plugin chain, plays on a manual sink and reads the WAV back, with the released crates. `docs/proposals/weirdnet-media-waveform.md` is marked done.
  - GPUI stays on the Zed pin `703b5ac3`.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo test --workspace` pass: 26 tests here (25 hotkeys and the integration test). The 144 from before (146 with cpal) moved with the code: 22 + 1 doc (dsp), 42 + 1 doc (media waveform), 36 + 2 + 1 doc (plugin), 16 + 1 + 1 doc, 18 + 1 + 1 doc with `cpal` (engine). The two ignored device tests passed again in the engine repo through its `scripts/private-pipewire.sh` (private PipeWire, null sink). Every repo's CI was green on Linux, macOS and Windows before its release.
- Not tested: as before (Hyprland, phone spikes 2 and 7, real audio hardware, the Android compile of the engine crates); this repo does not enable the engine's `cpal` feature yet (the desktop crate does not use the engine until P2).
- Left: the Hyprland check, the phone numbers and the stretch WAVs to listen to.
- Next: P2, the model and offline render on the released `weirdnet-audio-engine` and `weirdnet-media`.

## 2026-12-02: m3talsmith's decisions applied and phase P1

- What changed:
  - GPUI is pinned to Zed rev `703b5ac3f4ffe1e87a073123ae56e22f72f095c4` (Morph, Bragi and Cortex's), replacing crates.io 0.2.2 and the libc/mio pins (`spikes/gpui-window`, `docs/spikes/gpui-window.md`).
  - Relay presence proposal rewritten to the decided option, a `[presence]` module in weirdnet-relay (`docs/proposals/weirdnet-relay-presence.md`). Local only, nothing pushed to a WeirdBrains repo.
  - Hotkey module with the stuck-key rule (`drummachine-core/src/hotkeys.rs`): release on focus loss and on modifier change, repeat suppression, Escape panic. 25 tests.
  - Spikes 5 and 6 finished in virtual displays: X11 client-side decorations under xfwm4 (openbox does not advertise `_GTK_FRAME_EXTENTS`), Wayland under headless labwc with lavapipe. Hyprland itself is untested.
  - P1 as incubating crates in `incubator/` (this repo may not modify or push `weirdnet-*` crates): `weirdnet-dsp`, `weirdnet-waveform` (f32 `Waveform`, ops, mix, `Pcm` and WAV I/O), `weirdnet-audio-plugin` (Plugin trait, typed params, registry, chain, BLAKE3 cache key, gain, levels, frequencies, `examples/apply_chain.rs`), `weirdnet-audio-engine` (`AudioSink`, `ManualSink`, `WaveformPlayer`, `CpalSink` behind the `cpal` feature). Upstream change described in `docs/proposals/weirdnet-media-waveform.md`.
  - Spike 7 tap pad in the android-bridge app, an arm64 release APK, and phone instructions for spikes 2 and 7 in `docs/spikes/android-bridge-phone.md`.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo test --workspace` pass: 144 tests (146 with the cpal feature). Three ignored device tests (`tests/cpal_private.rs`) passed on a private PipeWire with a null sink (`incubator/weirdnet-audio-engine/scripts/private-pipewire.sh`): one second of audio took 996 ms, 47 callbacks, no xruns, through both the ALSA path and cpal's native PipeWire host. A counting-allocator test shows the player's render path does not allocate. The engine crates compile for `x86_64-linux-android` with cpal's AAudio host. The tap path ran 21 of 21 taps on the headless emulator.
- Incident, 2 Dec: the first headless labwc run inherited `WAYLAND_DISPLAY` and its virtual-pointer helper sent input to the live Hyprland session. Fixed: every GUI and input tool now runs under `env -i` with a private runtime dir, and the helper refuses to run unless `XDG_RUNTIME_DIR` is a private `/tmp/dm-wl.*` directory. Details in `docs/spikes/gpui-window.md`.
- Not tested: Hyprland, spikes 2 and 7 on a real phone (m3talsmith runs them), `aarch64-linux-android` compile of the engine crates (the NDK clang is not on PATH for that check; the app's own arm64 build does link cpal), latency on the Zed-pinned GPUI (numbers in the spike doc predate the pin), real audio hardware, CI on GitHub.
- Left: m3talsmith's call on extracting the incubator crates to `weirdnet-*` repos and `Waveform` into weirdnet-media; the Hyprland check; the phone numbers; the stretch WAVs to listen to.
- Next: P2, the model and offline render (`drummachine-core` Project, Instrument, PatternKey, Loop, Timeline, Tempo; offline renderer on `weirdnet-audio-engine`; WAV export; a golden WAV that is byte-stable).

## 2026-12-02: repo scaffold and the P0 spikes

- What changed: the repo (private, SongNotesApp/drummachine) with a Cargo workspace (`drummachine-core`, `drummachine-desktop` skeletons), LICENSE (BSD-3-Clause, Weird Brains LLC), AGENTS.md pointer to WeirdBrains/agent-rules, README and a CI skeleton. Spikes live in `spikes/` (each its own workspace, not in the main one) and results in `docs/spikes/`: E presence directory and DM sync, 1 cpal engine, 3 stretch backends, 5 and 6 GPUI hotkeys and chromeless window, 2 Android bridge. One proposal in `docs/proposals/weirdnet-relay-presence.md`.
- Commits: 1414f92 (LICENSE, AGENTS.md, README), 0e23743 (workspace), 217493e (CI), f4a7c3f and 61d7387 (spike E), 8f20d3a (spike 1), 8d2a04e and 5b26d03 (spike 3), 90b98aa and a1b930e (spikes 5 and 6), 5bbeef4 (spike 2), then this file.
- Checks: each spike ran and its numbers are in `docs/spikes/data`. GUI runs only in Xvfb or a private headless weston, with `env -i` and a private runtime dir. Audio only on a private PipeWire null sink or a headless emulator (`-no-audio`).
- Not tested: spike 7 (touch-to-sound on a real phone, no phone connected), optional spike 4 (kira), listening tests for the stretch backends, chromeless on Hyprland and on a real Wayland compositor, X11 client-side decorations (no compositor installed), real audio hardware, an arm64 or release Android build. CI has not run on GitHub.
- Left: see `Needs a decision` at the end of each doc in `docs/spikes/`.
- Next: decisions on the GPUI source (crates.io or the Zed pin), the relay presence module, a phone for spike 7, and a listen of `docs/spikes/data/stretch-audio`; then the P1 engine phase.

## Loop range, rewind, loop-strip Clear, clip repeat (2026-12-05)
- Arrangement and song each have a saved `LoopRange` (`arrangement_loop`, `timeline_loop`; serde default). Drag on the thin loop bar over the ruler (bars; Alt = beats), drag its ends, click the band or press L to toggle (range kept), type the ends (bar or bar.beat).
- Seamless looping without engine changes: `render::looping_scene_region` builds the range's own scene, or a lead-in scene starting k range-lengths before the range so its frames are ≡ the range's mod L; the session swaps scenes without a Locate once the song reaches the range. Backing pieces are windowed per trip (`Prepared::scene_parts_window`). Starting after the range plays to the song end, wraps, then loops (a locate at the wrap). Collab (external transport) ignores the range. Export ignores the range.
- ⏮ / Home: loop start when the range is on, else bar 1 (a range set but off goes to bar 1).
- Loop strip Clear (confirm, one Undo) empties the step loop's hits only; timeline passes, bank and arrangement untouched.
- Clip edges: drag right/left to add whole-length repeats as separate clips; stops at the first occupied bar (warning mark), one Undo per drag.
- Not done yet: fractional-bar arrangement grid (t159u), text caret in fields (t160u), timeline-pass edge repeat.

## Edit-field caret, drawn rewind icon (2026-12-05)
- `crates/songnotes-theme/src/edit.rs` is the one shared edit-field caret (Caret, Rules, `key(chord)`; tested). The controller, monitor and collab apps use it through their `vendor/songnotes-theme` copies (`scripts/theme/sync.sh`) and each has a `caret.rs` GPUI half (draw caret/selection, click to place, key chords). The drum machine's own field (session `typing.rs` + `app/field.rs`) has the same behaviour but predates the shared module: move it onto `edit.rs` when next touched.
- The ⏮ button is a drawn vector (canvas path), not a glyph. ◀ ▶ ✎ ⧉ × still use glyphs and render as text on Linux; check them on macOS.
- Still not done: fractional-bar arrangement grid (t159u), loop strip Compare (t161u), edge repeat for timeline passes.

## Loop strip Compare (t161u, 2026-12-05)
- `session/compare.rs`: pick a bank loop (`set_compare`) and the strip shows it for notation only. Ghost mode (default) draws a teal bar along the bottom of each cell the compared loop has a hit in (a dim fill where only it has one); "Own strip" draws it as a read-only strip under the cells with its own steps per bar and only the pads it has hits on. Aligned in time: the compared loop repeats while the strip is longer and is cut where shorter (`model::tile`); cells are matched by pad (key id, same project). Session-only UI state: not saved, not undoable, never edits/places, not audible. A loop deleted from the bank ends it. Driver: `scripts/virtual/drive-compare.sh`.

## Fractional-bar arrangement grid (t159u, 2026-12-05)
- `Clip` is now `{saved, at: Tick}` (was `bar: u16`). Serde: a clip on a bar line still writes `{saved, bar}` (identical to old files); one off the bar writes `{saved, bar: <floor>, at}` so an older build still reads it; old files convert exactly (`ClipWire`). `Clip::on_bar`, `Clip::bar()`.
- `Arrangement.steps_per_bar` (default 1 = whole bars, skipped when 1; options `Arrangement::DIVISIONS` = Bar, 1/4, 1/8, 1/16, 1/32, 1/8T, 1/16T) is saved per project; `Session::set_arrangement_division` is one Undo.
- Snapping: clip drags (slot per division step, sub-bar grid lines drawn), ◀ ▶ nudge a step, edge-repeat keeps the clip's offset, `move_clip_to`. Core: `arrange_at`, `move_clip_to`, `clip_end`, `arrangement_bars` (from end ticks), `arrangement_hits` (shifted by exact ticks; this one pattern feeds playback, the loop region and export, so they honour fractional starts). Overlapping clips are mixed (same key+tick dedups), as before.
- Bridge/Flutter: `ClipInfo.bar` is still the bar a clip starts in (floor); the Flutter app does not show fractions yet.
- NOT done: the arrangement loop region (bars) and playhead seek still snap to bars/beats, not the division; edge repeat for timeline passes. Driver: `scripts/virtual/drive-fractional.sh`.

## Loop range on the division, lane zoom (SIN-12 leftovers, 2026-12-05)
- `LoopRange` is now `{start, end: Tick, on}`. Serde keeps `start_beats`/`end_beats` (start floored, end rounded up, what older builds read) and adds `start_ticks`/`end_ticks` only for an end off the beat; old files read exactly. `LoopRange::beats(..)` for whole beats.
- On the arrangement with a division finer than Bar, a loop-bar drag, `set_loop_range_ticks` and the playhead seek snap to the division step (Alt on the loop bar still snaps to a beat; with Bar, ranges snap to bars and seeks to beats as before). The loop fields take `2`, `2.3`, `bar 2, beat 3`, `2 + 9/16` or `bar 2 + 9/16 of a bar` and show `2 + 9/16`; labels read "bar 2 + 9/16".
- Lane zoom: − / + on the arrangement and timeline headers and Ctrl/Cmd+wheel over either lane (keeps the spot under the pointer). Saved per project in the settings (`Settings::project_zoom`, keyed like `project_keys`), range 0.5–8. The arrangement goes up to 384 px a bar (a sixteenth is 24 px); the timeline zooms from fitted-to-window into a scroll pane. No trackpad pinch (no pinch event in this GPUI rev). Driver: `scripts/virtual/drive-zoom.sh`.
- Edge repeat for timeline passes: not done (passes are recorded layers placed by recording, not clips; repeating one would duplicate a take, which needs a product decision).
