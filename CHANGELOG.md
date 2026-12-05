# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- An iOS build of the phone app (com.weirdbrains.songnotes.drummachine), built on a Mac with `scripts/dist-ios.sh` and shipped through App Store Connect and TestFlight rather than as a GitHub download.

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
