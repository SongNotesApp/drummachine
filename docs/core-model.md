# The core model (P2)

`drummachine-core` holds everything the app does without a UI. This is how it fits together.

## Time

- Positions are **ticks**, 960 to a beat. Every grid the app offers (up to 64 steps per beat, triplets) is a whole number of ticks.
- A project has one **tempo** in BPM (20 to 400). Frames come from ticks with one f64 rounding per event, `round(tick * 60 * rate / (bpm * 960))`, so a long timeline does not drift.
- Changing the tempo moves frames, never ticks. A hit stays on its beat.

## What a project is

- **Keys** (pads) and **steps** are independent. `set_pad_count` and `set_loop_shape` change one without touching the other. Removing pads drops their hits, and shortening the loop drops hits past the new end.
- **Instruments** are a name and a content reference to a WAV, plus a plugin **chain** (the instrument chain). Each key points to an instrument and can have its own chain, which runs after the instrument's. Steps can be bypassed.
- A key's **trigger** is `OneShot` (plays to its end) or `Gate` (stops when the hit's recorded length ends, with a 5 ms release).
- The **loop** is a list of hits (key, tick, optional raw tick before snapping, optional length). `toggle_step` adds or removes the hit on a step.
- A **pass** is a recorded take. The **timeline** places passes one after another. A muted pass is silent but keeps its place.
- The **loop bank** holds saved loops (`SavedLoop`: a name and a copy of the loop's beats, steps per beat and hits; up to 64). The **arrangement** is one lane of clips (`Clip`: a saved loop and the bar it starts on; up to 256, bars up to 999). Clips may overlap and then mix. `LoopSource::Arrangement` plays it and `Target::Arrangement` exports it. Both are project fields left out of the file when empty, so older files open unchanged. Removing a saved loop removes its clips, and removing a pad drops its hits from saved loops.
- **Quantize** snaps to the nearest grid tick (a tie goes later), with a strength from 0 to 1. A press just before the loop end wraps to tick 0.

## Audio and files

- Audio is stored by **BLAKE3 hash** (`ContentRef`), in memory (`MemoryStore`) or in a folder (`DirStore`). Reading checks the hash, so a tampered file is an error.
- A project on disk is a folder: `project.json` and `audio/<hex>.wav`. The JSON is written in a fixed order so the same project is always the same bytes. A file with a newer `version` is refused before its shape is read. A file that breaks a model rule is refused with the rule's name. Saving an invalid project, or one whose audio is missing from the store, writes nothing.

## Rendering

`render::render(project, store, registry, spec, target, tail)` returns a `Waveform`:

- `Target::Loop { repeats }`, `Target::Pass(id)`, `Target::Timeline`, or `Target::Key(id)` (the processed sound alone).
- `Tail::Cut` ends at the loop end, `Tail::Keep` lets the last sounds ring out, `Tail::Wrap` folds the ring-out onto the start so repeats are seamless.
- Sounds are resampled to the render rate, run through their chains, and handed to `weirdnet-audio-engine`'s `Scene` mixer. The live engine (P3) uses the same mixer, so what you hear is what you export.
- `render::to_wav` writes 16-bit, 24-bit or float WAV.

## The golden WAV

`tests/golden.rs` renders a small project (kick, snare, hat, a gated pad, one muted pass, a chain) to the timeline and compares it with `tests/golden/timeline.wav` byte for byte, and the saved project with `tests/golden/project.json`. The test sounds are built from additions and multiplications only, and the chain uses gain 0 dB with invert, so the bytes do not depend on a platform's maths library (`sin`, `powf` and the like can differ by a bit). A second test renders on one machine twice and again with other block sizes and demands identical bytes.

To regenerate after a deliberate change: `UPDATE_GOLDEN=1 cargo test -p drummachine-core --test golden`, then review the diff.

## Recording, passes and editing (P4)

- A **pass** is one trip around the loop. Its hits are the base (the newest pass's hits, or the loop's own if there is no pass yet) plus what was pressed. **Overdub** adds presses; **Replace** first clears the hits of the pads pressed in that trip.
- Presses are stored with their raw position (`raw_at`) until the pass is committed. Snap (`quantize::snap`) moves a hit to the nearest grid line (ties go later), with a strength blend and wrap-around near the loop end. *Snap again* re-snaps the newest pass from the raw positions under the current grid and strength; *Commit* makes the snap permanent.
- A trip with no presses makes no pass. A new pass plays from the next trip; the press itself sounds at real time. Latency compensation (`record.latency_ms`, default 0) shifts presses earlier: the app cannot read the device's output latency, so it is manual.
- Loop length in bars: `Project::set_loop_bars(n)` sets `Loop::beats` to `n × BEATS_PER_BAR` (1 to `Loop::MAX_BARS`, 16). It lays the old pattern over the new length with `tile` (repeated into a longer loop, cut for a shorter one); `Loop::bars()` reads it back. Passes keep their own `loop_beats`. A session whose newest pass is a different length plays and records on it tiled to the loop length (`LoopSource::Hits`).
- Steps per bar: `Loop::subdivision` is the steps per beat and has always been stored, so files from the fixed-16 build open as 1/16 unchanged and the format version stays 1. `Project::set_resolution(Grid)` sets it and the snap grid together and moves off-grid loop steps to the new grid (`Resnapped` says how many moved or merged); passes keep their ticks. Rendering and export are in ticks and need nothing new. `Loop::steps_per_bar` counts four beats a bar (`BEATS_PER_BAR`).
- Pads: `Project::add_pad(label)` adds an empty pad with the next free key id (one more than the largest); `remove_pad(key)` removes it, its loop steps and pass hits, and its instrument if no other pad uses it (`RemovedPad` counts them). The last pad cannot go. Live sessions send the whole project, so a follower takes both changes as they come.
- A pass can be muted, deleted, or removed (undo). The timeline is the ordered list of passes; the song view plays it (looping the timeline).
- `Live::set_source(project, store, registry, &LoopSource)` plays the step loop, the newest pass, the timeline, or given hits, keeping the cursor. `Live::position_at(ns, latency_frames)` turns a press time into a loop position.
- Local settings (`settings.rs`): pad keys per project, hot key preset and recording options and the loop strip height, layered under the project and stored per user (`$XDG_CONFIG_HOME/songnotes/drummachine/settings.json`).

## Follow-tempo and the sound cache (P5)

- An instrument with `follow_tempo { reference_bpm, quality }` is stretched by `reference_bpm / bpm` (pitch kept) with the `weirdnet.duration` plugin. The ratio is kept within 0.25 to 4 and rounded to half a percent, so a drag of the tempo makes few distinct sounds and the live loop and the export use the same one. The order is: instrument chain, the stretch, key chain. Off by default; turning it on records the current tempo as the reference. `quality` is `Fast` (the library's cheaper preset) or `Good`; `Best` is the same as `Good` until someone listens and says otherwise.
- Offline (`render`, `key_sound`, export) stretches on the calling thread. Live (`Live`) uses a `SoundBank` (`sounds.rs`): a cache keyed by the content hash of the source, the render format and the whole chain (plugin versions and parameters included), with a memory cap (256 MB, least recently used), and up to three worker threads.
- On a tempo change the clock changes at once (the scene is rebuilt with the new frames), and a follow-tempo instrument whose stretch is not ready plays the last good version of the same audio (the unstretched sound the first time). The stretch is queued; a stretch for a tempo that has been replaced is dropped before it starts. When everything the last request waited for has arrived, `Live::poll_stretch` says so once and the caller builds the scene again from the cache. A press never waits. Nothing here runs on the audio thread. The swap needs no crossfade: the scene swap lets ringing voices finish, so old and new sounds overlap naturally.
- A stretch that fails is remembered, and the next request for it is an error at once, not an endless retry.
- Stretching a sound shorter than about 60 ms used to return silence from the library; `weirdnet-dsp` 0.2.1 pads short sounds and cuts the result back.

## Export formats

`export.rs`: `ExportFormat` (WAV, FLAC, MP3, Opus; chosen from a file extension) and `encode`. WAV is written in Rust (24-bit). The others render the mix to float32 WAV and run ffmpeg through the media crate's runner (`weirdnet_media::ffmpeg`), with metadata stripped: FLAC 24-bit, MP3 LAME VBR q2, Opus 160 kbit/s in Ogg. Without an ffmpeg the error names `DRUMMACHINE_FFMPEG` and says WAV works. The output size is bounded and a cut file is an error, never written.
