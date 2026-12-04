# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

- `scripts/virtual/drive-app.sh` works again (53 of 53): its positions moved to `app-coords.sh` and follow the current layout, the header Undo is the general Undo, the export format is picked from its list, and the strip grip is where it is now. Two checks were wrong rather than stale: "most presses measured" (a press is measured only when the window polls within 1.5 blocks of it, so a share is; now at least 3) and "a stretch is seen pending" (the stretch is usually done before the window logs it; now: none left pending, and the stretched sound differs from the original).

- Desktop: the window applies Tempo messages from the session transport (a local master, or the collab session), also while following read only. It is not an undoable change there, since the transport owns the tempo; the status says "Tempo N BPM from the session". `Session::transport_tempo`; `Master::set_tempo` and the master example's `--tempo BPM`.

- Phone: drag a clip on the arrangement. It follows the finger, shows the bar it will land on, and moves on release (one Undo, the same move as the clip sheet). A drag left of bar 1 stays on bar 1.

- Rename a saved loop. The desktop loop bank has a ✎ beside each saved loop that turns its name into a typed field (Enter applies, Escape cancels), and the phone Bank page has a pencil that asks for the name. One Undo takes it back. The bank panel is 30 px wider to fit it. Session `Field::SavedName`; bridge `type_value("saved", …)` (the saved loop id goes in `pad`).

- Hearing a pad while its plugins are edited. A pad held by its key, the mouse or a finger keeps sounding while sliders are dragged and values are typed (typing no longer lets go of a held pad), and each change to a plugin on that pad (a setting, bypass, add, remove, move) plays it again with the new sound, at most every 100 ms. The desktop plugin panel has Hold pad and the phone pad sheet has a Hold pad chip to hold a pad without a hand on it. It is a retrigger, not a live change, because sounds are rendered through their chains ahead of time. Closing the panel or sheet, the window losing focus, or the app going to the background lets go. `Session::set_audition`, `is_held`, `release_audition`; bridge `set_audition` and `PadDetail.auditioning`.

- Editing a selected pass (Q33, answered: yes). With a pass selected, a click on a loop strip cell (a tap on the phone) adds or removes that hit in the pass itself, one Undo each ("the pass edit"). The step loop is not touched, the pass keeps its selection, and the edit is part of the project, so it plays, exports, saves and reaches followers and collab members. A cell is one step on the loop's grid; removing takes every hit of that pad in the cell, recorded off-grid ones too. The view-only message is gone: the strip label reads "Editing pass N". Core: `Project::toggle_pass_step`; session `click_strip`.

- Desktop: a plain warning in the title bar when the default output is muted, at zero volume, or has changed since the window opened (read with `wpctl` every 2 s; Dismiss hides it; `DRUMMACHINE_OUTPUT_WATCH=0` turns it off). `drummachine_desktop::output_watch`.

- The loop bank and the arrangement (R2b). Save loop copies the loop strip into the bank. Clicking a saved loop loads it onto the strip, or, while recording, puts it into the recording from the next bar, mixed with what plays and kept in the pass. The arrangement lines saved loops up on bars: + adds one at the end, a drag or ◀ ▶ moves a clip, and Remove takes it off. Plays › Arrangement plays it, and Export writes it in that view. The bank and the arrangement are saved in the project, undone, and synced to live followers and collab members with it. The desktop puts the bank to the right of the pads, and the arrangement in a tab beside the timeline. The phone gets a Bank page. Core: `bank` (`SavedLoop`, `Clip`, `Arrangement`, `Project::{save_loop, load_saved, arrange, move_clip, remove_clip, arrangement_hits}`), `LoopSource::Arrangement`, `Target::Arrangement`, `Recorder::add`. Session: `save_loop`, `rename_saved`, `delete_saved`, `click_saved`, `arrange_saved`, `move_clip`, `nudge_clip`, `remove_clip`, `clip_blocks`, `View::Arrangement`. Bridge: `bank`, `save_loop`, `rename_saved`, `delete_saved`, `click_saved`, `arrange_saved`, `arrangement`, `nudge_clip`, `remove_clip`.

- Bars: a longer loop now copies the last bar into the new bars (it copied the first); the newest pass laid over a longer loop does the same. Each loop strip bar has a clone button (with a tooltip) that copies it into a new bar right after it, growing Bars by one up to 16; Undo takes it back. On the phone too. Core: `extend_last_bar`, `Project::clone_bar`, `BAR_TICKS`; session `clone_bar`; bridge `clone_bar`.

- Pass selection (R2a). Click a pass on the timeline to select it: it plays alone (soloed, even when muted) and the loop strip shows its hits (and edits them, see below). Click it again or Deselect to go back. Mute and Remove are in the selected pass's menu (also a right click); Plays shows none of its views while a pass is selected. On the phone a tap selects and a long press opens the menu. Session: `select_pass`, `selected_pass`, `pass_number`, `strip_steps`, `strip_beats`, `strip_is_on`, `click_strip`; bridge `select_pass`, `Snapshot::strip_pass`, `PassBlock::selected`.

- Android phone panels (P7). A long press opens a pad's sheet: a typed name, Gate and Follow tempo, export or remove the pad, and the plugin chain with every setting (a slider and a typed number, a switch, or a list). The phone also gets Bars, steps per bar, Undo, Edit pads (select, gate badge, a tile that adds a pad), pad banks, a Timeline page (mute or delete a pass), a collaborators slide-over, a lock screen, a landscape rail and tablet layouts. Bridge: `undo`, `nudge_bars`, `resolutions`, `set_resolution`, `type_value`, `add_pad`, `remove_pad`, `pad_detail`, the plugin calls, `timeline`, `toggle_pass_muted`, `delete_pass`, `collab_status`; `Snapshot` gains bars, resolution, undo label, latency, read-only and max pads. `scripts/android/run-phone.sh` checks it all on a headless emulator or a phone over USB.

- Every shown value is editable (B). A typed field (click, type, Enter) is now on the recording delay, the pad count, every plugin number setting (with a minus sign and a point) and the pad names, as well as the tempo and Bars. Plugin numbers keep − and + and gain a click-or-drag slider. The snap grid, the export format and plugin choice settings are dropdown lists, and on/off settings are On and Off buttons. Out-of-range values are held to the range with a message. Undo merges quick changes to one setting only. Session: `Field::{Latency, Pads, Param, PadName}`, `set_param`, `set_export_format`, `MAX_LATENCY_MS`, `number_text`.

- Loop length in bars (A). The loop strip has a **Bars** control: − and +, or click the number and type 1 to 16. A multi-bar loop records multi-bar passes, and Song and Export cover every pass. A longer loop repeats the pattern, a shorter one cuts it, and the newest pass is laid over a new length so the next pass builds on it. The tempo and bars fields share one typed-field mechanism (`Session::{begin_typing, apply_typed, typed, cancel_typing}`, `Field`); the old tempo calls remain. Core: `Project::set_loop_bars`, `Loop::{bars, MAX_BARS}`, `tile`.

- Collab mode follows the session (CA, weirdnet-songnotes 0.11).
  - Once the collab app answers, the drum machine follows the session transport the host's collab app serves. Play, Pause, Space and Stop ask the host to start or stop it, which needs `transport.control`; without it they say why.
  - A stopped session takes this window's tempo when this side may control it. Later tempo edits retime the session, or go back with a message.
  - `CollabMode::listeners()` keeps who may `route.connect` to your audio (asked every 5 s, failing closed). `route_link send --collab PROJECT` uses it instead of the allow file, and `--transport collab` follows the host. The library pieces are `CollabMode::{set_clock, has_session, follower, control, listeners}` and `Session::{set_external_transport, take_transport_request, show_playing}`.

- `route_link send --name` and `--device-latency` (a simulated output device with its latency record), for recording two instances in the monitor.

- Follow the session transport (S4): `route_link send --transport LINKFILE` starts, changes tempo and stops with a weirdnet-songnotes transport host, on a bar, lined up with other stage apps on the same session.

- `drummachine-live` example `route_link`: the drum machine's output routed to a sink in another process or on another machine (weirdnet-audio-stream remote routing), with delay and drift printed every second and a refused listener shown as denied.
- Steps per bar: the loop strip offers 1/4, 1/8, 1/16, 1/32, 1/8T and 1/16T (4, 8, 16, 32, 12 or 24 cells a bar). The snap grid and what plays follow; off-grid steps move to a coarser grid; recorded passes keep their timing. Older project files open as 1/16, with no conversion.
- Add a pad (empty, or from a WAV) and remove one; the other pads keep their keys, and a new pad gets a free one.
- Undo (Ctrl+Z and the header's Undo) now takes back any change to the project, up to 100, not only the newest pass.

- Talkback ducking (C6): in collab mode the music ducks (6 dB by default, `DRUMMACHINE_DUCK_DB`, 0 is off) while the collab app plays someone talking; the strip says so. Master gain changes now ramp (weirdnet-audio-engine 0.4.1).
- Desktop app: pads, loop, recording and passes, timeline, plugins, follow tempo, project files, key rebinding.
- Export to WAV, FLAC, MP3 and Opus (ffmpeg for the last three).
- Type a tempo; resize the loop strip.
- Linux packaging files (archives, user-level installer, nfpm configs).
- Live sessions: share or join by link, follow read only, host handover; listen-along; record-along (a take or live playing, aligned to your loop).
- Several instances: instance ids, a project lock, output device, none or both, a local registry, follow-transport from a headless master (`--follow`), and a headless recorder example that writes stems, a mix and a take manifest with latency records.
- Collab mode (`--collab PROJECT`): the window is a stage app of a collab-managed project. The collab app owns roles, links and grants; the window shows a thin strip (people, roles, apps, where the answers come from), Open in Collab, and Why read only?. Edits and streams are gated by the host's answers through the collab app, or by the stored host-signed certificate while the collab app is closed.
