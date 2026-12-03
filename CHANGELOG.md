# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

- Desktop app: pads, loop, recording and passes, timeline, plugins, follow tempo, project files, key rebinding.
- Export to WAV, FLAC, MP3 and Opus (ffmpeg for the last three).
- Type a tempo; resize the loop strip.
- Linux packaging files (archives, user-level installer, nfpm configs).
- Live sessions: share or join by link, follow read only, host handover; listen-along; record-along (a take or live playing, aligned to your loop).
- Several instances: instance ids, a project lock, output device, none or both, a local registry, follow-transport from a headless master (`--follow`), and a headless recorder example that writes stems, a mix and a take manifest with latency records.
- Collab mode (`--collab PROJECT`): the window is a stage app of a collab-managed project. The collab app owns roles, links and grants; the window shows a thin strip (people, roles, apps, where the answers come from), Open in Collab, and Why read only?. Edits and streams are gated by the host's answers through the collab app, or by the stored host-signed certificate while the collab app is closed.
