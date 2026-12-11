# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [1.4.0] - 2026-12-11

### Added

- Bar sections on the loop strip: pick bars by their numbers over the strip (click, and Shift+click to stretch, on the desktop; tap, and long-press to stretch, on the phone), then move them earlier or later, save them to the loop bank, or delete them. Each step undoes.
- Shorter loops: pick part of the loop on the bar-number row (drag on the desktop; tap, or long-press and drag, on the phone) and save just that part to the bank, down to a single 1/64 or 1/16T step. Picks snap to Steps per bar and work on a loop of any length.
- 1/64 in Snap, the loop strip's Steps per bar and the arrangement grid.
- Arrangement zoom up to 64×: − and + zoom around the middle of the view and Ctrl/Cmd+wheel around the pointer on the desktop; spread zooms in and pinch zooms out on the phone.
- Phone arrangement: a loop range (drag along the bar strip, drag the end handles, Loop on/off and clear), a Grid menu, and clip moves that snap to the grid down to 1/64 and triplets. The desktop loop range gets a clear (×) button.

### Changed

- Cloning a bar puts the copy at the end of the loop.
- Loop lengths are stored in ticks (960 per beat), so every grid divides evenly. Older files open as before; an older build rounds a sub-beat loop up to the next whole beat, and projects that use the 1/64 grid need 1.4.0 or newer.
- The arrangement plays, loops and exports to the exact end of its last clip, and Add to arrangement places a new clip right after the last one. An older project with short clips now stops at its last clip instead of the next bar line.
- The arrangement header shows the exact length (for example "1 bar + 11 × 1/64"), and the desktop loop range snaps to the current division.
- On a short phone screen the arrangement and timeline lanes scroll up and down.

## [1.3.0] - 2026-12-05

### Fixed

- Android: the apk now ships `libc++_shared.so` (the Rust bridge needs it), which fixes the crash at launch of release builds. `scripts/dist-android.sh` checks that every apk holds `libc++_shared.so`, `libdrummachine_bridge.so`, `libflutter.so` and `libapp.so`.

### Added

- Phone app: Open project…, and Save project… and Export go through the system file picker. A project travels as one `.songnotes` file (a zip of `project.json` and its audio); Open asks first and offers Save first, because the opened file replaces the project. Export mix and a pad's Export sound ask where the WAV goes.
- Desktop: Save as (button and Ctrl+Shift+S). Open asks first when the project has unsaved changes. File dialogs start in the folder of the last pick, Export suggests the project's name, and a dialog that cannot open says so in the status line.
- Desktop: opens `.songnotes` files from the phone. Open (Ctrl+O) picks a `.songnotes` file (into a new folder beside it, `Beat/` or `Beat 2/`, where later saves go) or a project's `project.json`; More › Open folder (Ctrl+Shift+O) picks a folder. More › Save .songnotes (Ctrl+Shift+E) writes a copy for the phone. `drummachine FILE.songnotes` or `drummachine DIR` opens one at start, and the Linux packages register `application/x-songnotes` so a file manager opens them in the app.

## [1.2.0] - 2026-12-05

### Added

- Loop range on the arrangement and the song: drag on the loop bar over the ruler, drag its ends, press L or click it to toggle, or type the ends (`2`, `2.3`, `2 + 9/16`). It loops seamlessly, the backing track included, and on the arrangement it snaps to the arrangement division, so ends can fall on a fraction of a bar.
- Rewind: the ⏮ button and Home go to the loop start when the loop is on, otherwise to bar 1.
- Loop strip Clear (with a confirm, one Undo) empties the step loop's hits and leaves the song, bank and arrangement alone.
- Loop strip Compare: show another bank loop over the strip as a ghost, or as its own read-only strip, to compare notation.
- Clip-edge repeat: drag a clip's right or left edge to add whole-length repeats as separate clips, one Undo per drag.
- A fractional-bar arrangement grid: Steps per bar (Bar, 1/4, 1/8, 1/16, 1/32, 1/8T, 1/16T) saved per project, a sub-bar grid, and clips that start and snap on a fraction of a bar. Older projects open unchanged, and files stay readable by older builds.
- Lane zoom on the arrangement and the song: − and +, or Ctrl/Cmd+wheel over a lane, saved per project.
- An iOS build of the phone app (com.weirdbrains.songnotes.drummachine), built on a Mac with `scripts/dist-ios.sh` and shipped through App Store Connect and TestFlight rather than as a GitHub download.
- Store screenshots for Google Play and the App Store in fastlane layout, with captioned versions, the feature graphic and the icon.

### Changed

- macOS builds are signed with a Developer ID and notarized by Apple, so they open without the Gatekeeper workaround. `scripts/dist-macos.sh` signs through `scripts/macos-sign.sh` when `MACOS_SIGN_IDENTITY` is set and notarizes when `NOTARY_PROFILE` is set (see docs/packaging.md).

### Fixed

- Edit fields have a real caret: Left and Right move it (Ctrl or Cmd by word), Home, End, Delete and Backspace edit at it, a click places it, Shift selects, Ctrl or Cmd+A selects all, and copy, cut and paste work.
- iOS: the app no longer crashes at launch (the Rust library is loaded from the app itself, not from a framework that does not exist).

## [1.1.0] - 2026-12-04

### Fixed

- The pad columns scroll sideways when there are more pads than fit (the scrollbar never appeared before), and up and down when a column is taller than the room left.
- In a short window the pads and the loop strip give up height and scroll instead of running off the bottom; the default window is 1100 by 890 so the status line shows.
- Plugin settings and other decimal values read back from a saved project exactly (they could come back a hair off).

### Added

- The loop strip's instrument rows scroll sideways as well as up and down: cells stay at least 10 px wide, the pad names stay fixed on the left and the ruler, clone buttons and playhead move with the cells. Shift+wheel or a sideways swipe scrolls sideways; the themed scrollbars show only when something overflows.
- The version shows in the app: small after the title on the desktop (with an About tooltip) and at the end of the status line on the phone, with the short commit hash and marks for uncommitted changes and dev builds. `--version` prints the same.
- The backing track plays under the loop strip too (Loop and Newest pass views), in step, from where the playhead was parked in the arrangement; it runs on through the song by default, or repeats one section.
- Detect BPM in the backing track controls and a BPM button on each pad find the tempo again on demand; replacing the backing track always says what tempo it found, or that it found none.
- Importing a WAV with a beat (+ Pad from WAV, or a pad's Load) sets the song's tempo to its detected BPM, shown in a notice where the value can be edited, with a button back to the old tempo. An unsure detection is only offered. Nothing is stretched. The tempo field shows decimals.
- A WAV can be the backing track (Arrangement panel, Backing track…): it plays under the arrangement and the song in step with Play, Stop and the playhead, so you can listen while laying loops out. It has a waveform on the lane's bars, a typed volume, Mute, a start nudge, and is saved with the project. Loading it finds its tempo like any imported WAV. Exports leave it out unless In export is Yes.

## [1.0.1] - 2026-12-04

### Added

- Windows (x86_64) and macOS (Apple Silicon) desktop builds, with the window drawn without a system title bar and its own window controls (upper right on Windows and Linux, upper left on macOS).

## [1.0.0] - 2026-12-04

### Added

- Desktop drum machine for Linux: pads with hot keys and mouse, loop recording, passes, a timeline, steps and bars.
- Pad sounds with plugin chains, follow tempo, a typed tempo, undo, project files and key rebinding.
- A loop bank and an arrangement lane; clone a bar; edit a pass.
- Export to WAV, FLAC, MP3 and Opus (FLAC, MP3 and Opus need ffmpeg).
- Live sessions: share or join by link, listen along and record along.
- Collab mode: follow a SongNotes collab session's transport, with talkback ducking.
- Android phone app with the same session.
- The SongNotes theme and launcher icon.
- Linux packages (deb, rpm, Arch, tar.gz, zip) and signed Android apks.
