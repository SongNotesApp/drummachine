# The desktop app

`drummachine-desktop` is the GPUI shell. Everything that is not the window is a plain library, tested without a display: the session is in the `drummachine-session` crate (shared with the Android bridge) and re-exported here.

## Shape

| Piece | Where | What it does |
| --- | --- | --- |
| `Session` | `session.rs` | A `Live` project, the `HotkeyTracker`, which pads are held (key or mouse) and which are sounding. Key down, key up, modifier change, focus loss, mouse down and up, play, stop, and `poll`. |
| `audio` | `audio.rs` | Opens the output (`DRUMMACHINE_AUDIO`: unset for the default device, `pipewire`, `none`), reads its format, builds the engine for it, loads the project and starts the stream. |
| `window` | `window.rs` | Which controls to draw (close only under a tiling manager) and which resize edge a point is on. |
| `layout` | `layout.rs` | Grid size for N pads, and where pad N sits (pad 1 is the bottom left, like the left-hand keys). |
| `session/` | `session/ops.rs`, `recording.rs` | Editing (steps, sounds, plugins, tempo, gate), passes (undo, mute, snap again, commit), key learning and conflicts, save, open and export, and the recorder for presses. |
| `app` | `app.rs` (binary) | The GPUI view. It forwards events to the session and draws what the session says. A 4 ms task polls the engine's events so a pad lights when its sound starts and goes dark when it ends. |

The window is chromeless (no title bar from the window manager, `WindowDecorations::Client`): it draws its own bar, min, max and close buttons
and eight resize edges; a drag on the bar moves the window and a double click zooms it. Moves start on the first drag motion, not the press,
because on X11 the move grabs the pointer and a double click would not arrive. Under a tiling manager only close is drawn. The
build's version sits small after the title (`v1.0.1 · 1a2b3c4`, with `-dirty` and `dev` marks), with an About tooltip; see [packaging](packaging.md).

## Keys and the mouse

- Plain keys play pads (the default layout is `z x c v` for pads 1 to 4, `a s d f` for 5 to 8, and so on, see `hotkeys.rs`). Key repeat does not press again.
- A held key lights its pad; a one-shot keeps its pad lit while the sound rings, a gate pad plays until the key is up and then fades.
- Holding a pad and pressing or releasing a modifier releases it (so a pad never sticks). So does losing focus or the window going inactive.
- Space plays and pauses the loop. Escape is panic: every voice stops. Shortcut keys (control, alt, super) do not play pads.
- A mouse press on a pad plays it, and a release anywhere releases it.

## Follow tempo

Each column has a Follow tempo button. On, the sound stretches as the tempo moves away from the tempo it had when you switched it on (a one-bar loop stays one bar long); off, it keeps its length and the clock alone moves the hits. After a tempo change the status line shows "stretching N…" until the new sounds are ready; the old ones play meanwhile and pads never wait.

## Typing a tempo

Click the BPM number in the header and type a tempo (digits and one point); Enter applies it, Escape (or a click anywhere else) cancels. A value outside 20 to 400 is limited to that range and the status line says so; text that is not a number is refused and the field stays open. While the field is open no pad key plays, Space does not start playback and Up and Down do not move the tempo (they type nothing); held pads are released when it opens. The − and + buttons and, with the field closed, the Up and Down keys still move the tempo by one.

## The loop strip height

Drag the grip under the loop strip rows to change their height (the rows scroll when they do not all fit); the cells never get narrower than 10 px, so a long loop (many bars, fine steps) scrolls sideways with Shift+wheel or its scrollbar, the pad names stay put on the left (a wheel over them scrolls the rows) and the ruler, the clone buttons and the playhead move with the cells; double click the grip to go back to showing every pad row. The height is saved in the settings file (`loop_strip_height`) when you let go, and it is kept between runs. The default window is 1100 by 890 so the timeline (at the top), the pads, the strip and the status line all fit with the starter kit's eight pads. In a shorter window the pad columns and then the loop strip rows give up height and scroll instead of running off the bottom.

## The output warning

When the default output is muted, at zero volume, or no longer the one the window started with, the title bar shows a plain amber warning that names it (for example "The default output (Speakers) is muted, so nothing is heard. Unmute it in your sound settings."). Its tooltip has the full text and Dismiss hides it until the warning changes. It reads the PipeWire default sink with `wpctl` every 2 s and changes nothing. With no `wpctl`, with no device output (`DRUMMACHINE_AUDIO=none`, `DRUMMACHINE_OUTPUT=none`), or with `DRUMMACHINE_OUTPUT_WATCH=0`, there is no warning.

## Export formats

Export (header, or Ctrl+E) writes the format the file name's extension asks for: `.wav` (24-bit, always available), `.flac` (24-bit), `.mp3` (LAME, VBR about 190 kbit/s) and `.opus` (Ogg Opus, 160 kbit/s). The Format chip beside the Export button picks the extension the dialog suggests (WAV, FLAC, MP3, Opus). A pad's Export button works the same way. FLAC, MP3 and Opus run ffmpeg, found through `DRUMMACHINE_FFMPEG`, beside the program, then `PATH`; without it the status line says so and that WAV works, and no file is written. ffmpeg is never bundled. Mobile stays WAV.

## What is on screen

Header (Play/Pause, Stop, Rec, Undo, tempo, New, Open, Save, Save as, Export, the format list, More: Open folder and Save .songnotes); what plays (Loop, Newest pass, Song); Snap (on, the grid list, Snap again, Commit), Overdub or Replace and the recording delay; a column per pad (name, which can be typed, with a ✕ to remove the pad, waveform, pad button, key chip, step stepper, Load and Export sound, gate toggle, plugin chips and panel); a conflict bar when a chosen key is taken; the timeline of recorded passes (or the arrangement lane), at the top, above the pads, with Timeline and Arrangement tabs; the loop strip (Bars, Steps per bar, the pad count with + Pad and + Pad from WAV, then a row per pad with a cell per step, click to toggle a step) with a ruler; the status line.
Shortcuts: Ctrl+R arms recording, Ctrl+Z undoes the newest change, Ctrl+S, Ctrl+O, Ctrl+E (save, open, export), Space, Up and Down (tempo), Escape.
Click a pad's key chip and press a key to rebind it; a key another pad has asks to swap or take it; Escape cancels. Bindings are saved in the local settings.

## Typed values and lists

Every value the window shows can be changed where it is shown:

- **Numbers take typing.** Click the tempo, the Bars, the recording delay (ms), the pad count, or a plugin's number setting, then type and press Enter. Escape or a click elsewhere cancels, and no new pad plays while you type (a pad you were already holding keeps sounding, so you can hear a value as you type it). A value outside the allowed range is held to it, and the status line says so (for example "target_db limited to 0 dBFS (allowed -60 to 0)"). A plugin setting takes a minus sign and a point. Typing fewer pads removes pads from the end, and Undo brings them back.
- **Plugin numbers** keep − and +. A slider beside each one sets the value by click or drag; its 21 stops are the ends and the − and + steps between. Quick changes to one setting (nudged, typed or slid) are one change for Undo, and a change to another setting is its own.
- **Hearing a pad while you edit its plugins.** Hold the pad (its key or the mouse) while you drag a slider, press − or +, switch Bypass, move or add a plugin, or type a number, or click Hold pad in the plugin panel to hold it without a hand on it. The pad plays again at each change, at most every 100 ms while a slider moves (the last value always plays). That is a retrigger, not a live change: a sound is rendered through its chain ahead of time, so a voice that is already playing cannot change. A one-shot pad sounds at each change; a gate pad is held on. Close, Remove, or the window losing focus lets go.
- **Fixed choices are lists.** The snap grid, the export format and a plugin's choice settings (the levels target, the frequencies type, quality, mode) open a list under the button. Pick one, or click elsewhere to close it. A plugin's on/off settings (invert, preserve_length) are On and Off buttons.
- **Pad names are typed.** Click a pad's name at the top of its column, type up to 32 characters (letters, digits, spaces and - _ . '), then press Enter.

The values that stay read-only are readouts and states, not settings: the playhead position, the waveform, the record state, the session status, and a pass's hit count. They change by playing, recording or joining.

With a pass selected, the loop strip reads "Editing pass N" and a click on a cell adds or removes that hit in the pass itself (Undo takes each back). The step loop is left alone, and the edited pass is what plays, exports and syncs. `DRIVER=drive-passes.sh` clicks a cell twice and undoes both.

## Bars

The loop strip's **Bars** control sets how long the loop is: − and + move it by a bar, and clicking the number lets you type one (1 to 16; Enter applies, Escape or a click elsewhere cancels, and no pad plays while you type). That length is what plays and what the next recording takes. Each trip around a two-bar loop records one two-bar pass. A longer loop repeats the step pattern into the new bars, and a shorter one cuts the steps past its end (Undo brings them back). In Newest pass, the newest pass is repeated or cut to the new length, and the next pass builds on that. Passes already recorded keep the length they were played at. Song and Export WAV play every pass in turn, so three two-bar trips at 160 BPM export as about 9 s (plus the ring-out). The tempo field works the same way: typed values share one field mechanism (`Session::{begin_typing, apply_typed, typed}` with `Field`).

## The loop bank and the arrangement

The **Loop bank** sits to the right of the pads. **Save loop** copies the loop strip into it as "Loop N" (its steps, bars and steps per bar). A click on a saved loop loads it onto the strip (Undo takes that back). While a recording runs, a click instead puts the saved loop into the recording from the next bar, mixed with what plays: it is heard at once and kept in the pass. Clicked in the last bar of a trip, it starts the next trip while Record is still armed. A saved loop longer than what is left of the trip is cut at the trip's end. **✎** renames it: the name becomes a typed field (1 to 32 characters, Enter applies, Escape cancels; Undo takes the rename back). **+** adds a saved loop to the end of the arrangement, and **×** removes it from the bank, with its clips.

The panel under the loop strip has two tabs, **Timeline** (the recorded passes) and **Arrangement**. The arrangement is one lane of clips, each a saved loop starting on a bar. Clips may overlap, and overlapping clips play mixed. Drag a clip to another bar, or click it for ◀ and ▶ (one bar earlier or later) and Remove. **Plays › Arrangement** plays it, looped over its length, and Export writes it while that view plays. The bank and the arrangement are part of the project: they are saved in the file, undone, and reach live followers and collab members with the rest of the project.

## Steps per bar

The loop strip's **Steps per bar** buttons set how many cells a bar of four beats has: 1/4 (4), 1/8 (8), 1/16 (16, the starter and every older file), 1/32 (32), 1/8T (12) and 1/16T (24). The strip, the snap grid for recorded presses (the header's grid chip follows; it can still be set apart for recording) and what plays all follow. A finer grid keeps every step where it was (step 3 at 1/16 is step 6 at 1/32). A coarser one moves each step that is off its grid to the nearest step (a tie goes later; the loop end wraps to the start), and two steps of one pad that land together become one; the status line says how many moved. Recorded passes keep the exact positions they were played at. Beats are shaded in turn and bars have a gap, so 32 cells a bar stay readable; at the smallest window (760 wide) a cell at 1/32 is still about 20 pixels.

## Adding and removing pads

**+ Pad** adds an empty pad at the end; **+ Pad from WAV** asks for a WAV and adds a pad with it as its sound, named after the file. A new pad gets the first key of the default layout (Z X C V A S D F Q W E R …) that no pad has. The ✕ beside a pad's name removes it, with its steps and its hits in recorded passes (the passes stay on the timeline; a pass left with no hits is silent); its sound leaves the project when no other pad uses it. The pads after it move up one and keep their keys. A project keeps at least one pad and has at most 64. The pad columns (the instruments) scroll sideways once there are more than fit, and up and down when a column is taller than the room left (a long plugin chain, a short window): a wheel scrolls up and down, Shift+wheel or a sideways trackpad swipe scrolls sideways (a plain wheel scrolls sideways when only that way overflows), and the themed scrollbars show only on an axis that overflows. A pad's **Load** button still replaces its sound with a WAV.

**Tempo from a WAV.** When **+ Pad from WAV** or a pad's **Load** brings in a sound with a beat (at least 2 s long: a loop, a break, a song), the app finds its BPM and sets the song's tempo to it; a tempo found is shown to 0.1 BPM (a whole number when it is within 0.25 of one), and nothing is stretched. A notice bar under the header says where it came from (`Tempo set from Break.wav`, `124 BPM`, `66% sure`). The number in it is a field: click it, type, Enter sets the tempo (a point allowed, held to 20 to 400). **Back to 100 BPM** puts the old tempo back (the notice then offers the found one again, with **Use 124 BPM**), ✕ closes the notice, and Undo (Ctrl+Z, or the header's) takes the tempo change back on its own, apart from the pad. When detection is less sure (under 40%) the tempo is left alone and the notice only offers it (`sounds like 123.5 BPM, 31% sure, not applied`, **Use**). Below 15%, or for a drum hit, a short sample or noise, nothing is said and the tempo is not touched. The tempo field in the header shows decimals now (`123.5`).

Detection is `drummachine_core::tempo` (no new dependencies): the first 90 s are mixed to mono; a spectral-flux onset envelope (log spectrum, 23 ms frames every 6 ms, minus its local mean) is autocorrelated, and a comb over whole multiples of a beat (up to 8) scores every tempo from 50 to 220 BPM at 0.1 steps, weighted by a mild lean towards 120. The best is folded by octaves into 70 to 180 BPM; a double tempo wins when it scores within 8% of the slower one (a 174 BPM click train also repeats at 87), so the eighth hats of a 90 BPM beat do not make it 180 while a bare 174 stays 174. A sound that is 4, 8, 16 or 32 beats long to within 1% is taken as a loop cut to the beat, and its tempo is read from its length. Confidence combines how strongly the winner repeats and how much better it is than any tempo that is not an octave, triplet or fifth of it. A 90 s analysis takes about 0.2 s in a release build.

## Undo

Undo (the header button, or Ctrl+Z) takes back the newest change, up to 100: a step, the steps per bar, a pad added or removed (with the keys it moved), a sound, a plugin or setting, the tempo (a run of quick nudges is one change), snap, a recorded pass, muting, deleting or committing a pass. A key rebind is not a change to the project and is not undone. Opening a project or following someone else's starts the history again. There is no redo yet.

To record: press Rec (or Ctrl+R), start the loop, press pads; when the loop comes round the pass is added to the timeline and plays from the next trip.

## Running it

`drummachine-desktop` opens the starter kit (eight synthesized sounds, 100 BPM, a 16-step beat); `drummachine-desktop --project DIR` opens a project folder.
Master volume starts at 0.8 and the engine does not limit, so a loud project plus many pads can clip.

Variables: `DRUMMACHINE_AUDIO`, `DRUMMACHINE_BUFFER` (preferred device buffer in frames), `DRUMMACHINE_CONFIG` (settings file), `DRUMMACHINE_LOG` (a `press-to-block` line per press and each status message; `DRUMMACHINE_LATENCY_LOG` still works) and
`DRUMMACHINE_EXIT_AFTER_MS` (quit after a time, for scripts).

System packages for building (Ubuntu): `libasound2-dev libpipewire-0.3-dev libspa-0.2-dev clang libclang-dev libwayland-dev libxkbcommon-dev
libxkbcommon-x11-dev libx11-xcb-dev libxcb1-dev libxcb-xkb-dev libfontconfig-dev libvulkan-dev`.

## Testing it without touching a live session

`scripts/virtual/run-app.sh OUT_DIR` starts a virtual X server (Xvfb) with `env -i`, a private runtime directory, no inherited `DISPLAY` or `WAYLAND_DISPLAY`,
a private PipeWire with one null sink, openbox, and the app on the PipeWire host. `drive-app.sh` then drives it with `xdotool` and listens on the sink:

- silence before a press; a key, a mouse click, a chord, the loop and a gate pad all sound; a control-modified key does not;
- the loop stops when paused and the gate pad is silent after its key goes up, also when a modifier change released it;
- press-to-block time over a run of taps;
- arm recording, play and press pads for a trip, and the pass is made; the header Undo takes it back, and with nothing left says so;
- clicking a key chip, rebinding to a free key (new key plays, old one does not), a taken key reports the conflict, Escape cancels, and the setting is saved;
- Export through the real file dialog (the portal dialog opens in the virtual display; the script types a path) writes a RIFF file, and FLAC, MP3 and Opus files picked from the format list (checked with ffprobe);
- the Follow tempo button, the tempo moving down ten BPM and the stretched sound playing;
- typing a tempo (a pad key is silent while the field is open, Enter applies, Escape cancels, a high value is limited, clicking away closes it);
- dragging the loop strip grip changes and saves its height and a double click resets it;
- a double click on the bar maximizes; the close button exits the app.

Its positions are in `scripts/virtual/app-coords.sh` (53 checks). It writes `report.txt`, the app log and screenshots (of the virtual display only) to `OUT_DIR`, and exits non-zero if a check fails.
Variables: `BUFFER` (device buffer frames), `TAPS`, `PROFILE=release`, `FAKE_DESKTOP` (set `sway` to see the tiling controls).

`DRIVER=drive-steps-pads.sh scripts/virtual/run-app.sh OUT_DIR` runs the same harness with another driver: the Steps per bar buttons (1/32 says 32 steps a bar, 1/8T 12, back to 1/16, Ctrl+Z undoes), + Pad (pad 9 gets a free key), the ✕ on pad 2 and Undo bringing it back, and the saved keys. Its button positions are in `scripts/virtual/steps-pads-coords.sh` (client pixels of the 1100 by 830 window).

`DRIVER=drive-tempo.sh` imports a synthetic 124 BPM WAV through the real file dialog (ffmpeg makes it): the tempo becomes 124 and the notice shows, typing 123.5 over it, Back to 100 BPM, Use, Ctrl+Z and the close button. Its positions are in `scripts/virtual/tempo-coords.sh`.

`DRIVER=drive-bank.sh` checks the loop bank and the arrangement: Save loop twice (one bar, then two), + three times, Plays › Arrangement, ▶ on a clip, a drag and Ctrl+Z, a recording with a saved loop clicked in ("goes into the recording from bar 2", then "Recorded pass 1"), a load, and × with Undo, and a rename with ✎ and Undo. Its positions are in `scripts/virtual/bank-coords.sh`.

`DRIVER=drive-files.sh` answers the real file dialogs (the GTK portal starts in the private session) by typing paths: More › Save .songnotes writes a file, Save with no folder asks and writes `project.json`, Export writes a WAV, a second Save writes in place, Save as (Ctrl+Shift+S) writes a new folder, Ctrl+Shift+E writes `Phone.songnotes` and Ctrl+O opens it into `Phone/` beside it, Escape cancels the dialog, over unsaved changes Ctrl+O asks in the window first, and a start with the file's path opens it into `Phone 2/`.

**Project files.** A project is a folder (`project.json` and `audio/`). The phone app saves it as one `.songnotes` file (a zip of the same). Open (Ctrl+O) is a file dialog: a `.songnotes` file opens into a new folder beside it, named after it (`Beat/`, or `Beat 2/` when taken), and Save then writes there; a `project.json` opens its folder. More › Open folder (Ctrl+Shift+O) picks a folder. More › Save .songnotes (Ctrl+Shift+E) writes a copy, and the project keeps its folder. Save writes to the folder after the first time; Save as always asks. GPUI's dialogs take no file filter, so Open shows every file and refuses what is not a project.

`scripts/virtual/run-follow-desktop.sh OUT_DIR` opens two windows with `--follow` on one project (the second read only) and runs the headless master (`cargo build --release -p drummachine-live --examples` first). The master sends a Tempo message (`--tempo 120`) and both windows retime their project to it ("Tempo 120 BPM from the session"; not an undoable change, since the session transport owns the tempo), then it starts, follows and records them.

`DRIVER=drive-output.sh` checks the output warning on the private PipeWire: none at start, a warning when the null sink is muted, none once unmuted, a warning when a second private sink becomes the default, and Dismiss.

## Latency

What is measured: from the key handler in the app to the start of the audio block that applied the press. The session takes the engine clock when it forwards a press
(`Engine::now_ns`), and the engine records when each callback began (`Timing::callback_ns`). The first block that started after the press is the one that applied it.
Samples are dropped if that block began more than one and a half periods after the press (a poll that was too slow to tell which block it was).

Run on this machine (Linux, a private PipeWire null sink through cpal's PipeWire host, release build, 48 kHz, xdotool taps 150 ms apart):

| Device buffer | One block | Press to block start: median | p90 | max | Samples |
| --- | --- | --- | --- | --- | --- |
| 128 frames | 2.67 ms | 1.25 ms | 2.50 ms | 3.53 ms | 40 |
| 256 frames | 5.33 ms | 3.05 ms | 6.18 ms | 7.88 ms | 56 |
| 1024 frames | 21.33 ms | 10.32 ms | 18.60 ms | 20.53 ms | 67 |

So a press waits about half a block on average and under one block at worst, as expected: the engine applies commands at the start of the next block.
Samples are every press in a run: 60 taps plus about ten presses from the earlier steps (a mouse click, a chord, gate pads). The ones missing were dropped as unmeasurable, so the rows are slightly optimistic about the slowest cases only if slow presses were the ones dropped; nothing says they were.

What this does not include: the device's own output latency after the block starts (a null sink has none; real hardware adds its buffer and its converter), the time
from the physical key to the app (X server and GPUI), and what the speaker does. Total key-to-ear time on real hardware is this plus the output latency.
The P0 spike (`docs/spikes/gpui-window.md`) measured the handler side separately. These numbers are from a null sink and say nothing about real devices.

Re-run with the P4 window (release build, buffer 256 frames, 25 measured presses of about 40): median 2.42 ms, p90 4.11 ms, max 5.32 ms. In a debug build the busier window drops more samples as unmeasurable, so use `PROFILE=release` for latency.

## Look

Colours, sizes and the logo slot come from the shared SongNotes theme: see `theme.md` and `branding/README.md`.

**Backing track.** The Arrangement panel's **Backing track…** button loads a WAV to play under the arrangement and the song, so you can listen to it while you lay loops out. It finds the tempo the same way as any imported WAV (the notice above; the track is never stretched, the tempo moves to it) and shows the Arrangement view. A row under the tabs holds its controls: **Volume** (type a percent, 0 to 200), **Mute**, **Start** (type milliseconds, minus allowed, or ◀ ▶ to move 10 ms, so the track's downbeat can sit on a bar line), **Detect BPM** (↻, showing the last tempo found), **In export: No/Yes**, **Replace…** and **Remove**. Loading or replacing the track always says what tempo it found, however unsure, or that it found none; Detect BPM looks again and brings the notice back after it was closed. Each pad with a sound has a **BPM** button that does the same for its sound. Its waveform is drawn on the lane's bars; click it or the ruler to move the playhead. Play, Stop and the playhead move the track with them (to within 50 ms) in the Arrangement and Song views; The Loop and Newest pass views play it too, under the loop strip: a **Backing** row there has **On/Off** (on by default) and **Runs on / Repeat section**. It starts from where the playhead was parked in the Arrangement (or Song) view, so a pattern can be tried against any part of the song. Runs on (the default) carries the track on under each trip around the loop, the way the beat has to hold up over the song, and starts over from that bar at the track's end; Repeat section plays the same bars every trip. While recording is armed it repeats, so a pass stays one loop long. It is saved with the project, each change is one Undo, and **Export WAV leaves it out unless In export is Yes** (the status line says which). The lane grows to hold the track's bars.
