//! The GPUI view: a chromeless window with a header, the timeline (or arrangement) at the top, the pad columns, the loop strip and a status line. It forwards events
//! to the [`Session`] and draws what the session says; the rules it follows are in the library and tested there.

use crate::live::Collab;
use drummachine_core::hotkeys::Modifiers;
use drummachine_core::model::Param;
use drummachine_core::quantize::Grid;
use drummachine_core::record::RecordMode;
use drummachine_core::{CoreError, ExportFormat, SavedId};
use drummachine_desktop::audio::Audio;
use drummachine_desktop::layout::{bar_of_beat, beat_labels};
use drummachine_desktop::session::{Command, Field, RecState, Session, View, number_text};
use drummachine_desktop::window::{Edge, controls_for};
use gpui::{
    AnyElement, App, Bounds, Context, CursorStyle, Div, FocusHandle, Focusable, Image, ImageFormat, IntoElement, KeyDownEvent, KeyUpEvent,
    ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, PathPromptOptions, Render, ResizeEdge,
    ScrollEvent, ScrollHandle, SharedString, Stateful, Styled, Window, anchored, canvas, deferred, div, img, point, prelude::*, px, relative, rgb,
    size,
};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

mod backing;
mod bank;
mod field;
mod loop_range;
mod scroll;

/// The logo slot (`branding/icon.svg` at the repo root), drawn at the start of the title bar. See `branding/README.md`.
fn logo() -> Arc<Image> {
    static LOGO: LazyLock<Arc<Image>> =
        LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Svg, include_bytes!("../../../branding/icon.svg").to_vec())));
    LOGO.clone()
}

const BAR: f32 = 32.0;
const EDGE: f32 = 6.0;
const CORNER: f32 = 12.0;
const COLUMN: f32 = 132.0;
/// The narrowest a loop strip cell gets; past that the cells scroll sideways.
const STEP_MIN_PX: f32 = 10.0;

// The colours are the shared SongNotes theme tokens (crates/songnotes-theme), named here for what they do in this window.
use songnotes_theme as theme;
const BG: u32 = theme::INK;
const BAR_BG: u32 = theme::BAR;
const PANEL: u32 = theme::PANEL;
const PAD: u32 = theme::SURFACE;
const PAD_LIT: u32 = theme::LIT;
const PAD_GATE: u32 = theme::GATE;
const BUTTON: u32 = theme::SURFACE;
const BUTTON_ON: u32 = theme::ACCENT_ON;
const HOVER: u32 = theme::SURFACE_HI;
const REC: u32 = theme::REC;
const TEXT: u32 = theme::TEXT;
const DIM: u32 = theme::TEXT_DIM;
const LINE: u32 = theme::LINE;
const RULE: u32 = theme::RULE;
const STEP_ON: u32 = theme::LIT;
const STEP_OFF: u32 = theme::STEP_OFF;
/// The Compare loop's ghost: a dim fill for a cell only it has, a bar along the bottom where both have a hit.
const GHOST_BG: u32 = 0x0C4A5C;
const GHOST_MARK: u32 = theme::TEAL_BLUE;
/// Off steps of every other beat, so beats read apart at 32 steps a bar.
const STEP_OFF_ALT: u32 = theme::STEP_OFF_ALT;
/// Cells of the bars picked as a section (a cobalt tint, the colour of the picked bar numbers).
const SECTION_BG: u32 = 0x183058;
const SECTION_BG_ALT: u32 = 0x203C6C;
const PLAYHEAD: u32 = theme::PLAYHEAD;
const WARN: u32 = theme::WARN;
const WARN_BG: u32 = theme::WARN_SURFACE;
const FIELD: u32 = theme::FIELD;
const MUTED: u32 = theme::SURFACE_HI;
const CLIP: u32 = theme::CLIP;

/// The open dropdown list: one at a time, closed by a pick or a click elsewhere.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    /// The snap grid for recorded presses.
    Grid,
    /// The format new exports start with.
    Format,
    /// A fixed-choice setting of the plugin at `index` on pad `pad`.
    Param { pad: usize, index: usize, name: &'static str },
    /// The selected pass's menu (mute or remove it).
    Pass,
    /// The starter-kit sounds for a new pad.
    Stock,
    /// The loop strip's Compare picker (a bank loop shown for notation only).
    Compare,
    /// More file commands: Open folder and Save .songnotes.
    File,
}

/// An in-window confirm: the current project or a list is about to be thrown away.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Confirm {
    New,
    Open,
    OpenFolder,
    ClearArrangement,
    ClearBank,
    ClearLoop,
}

/// Which timeline a playhead drag is seeking on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SeekLane {
    Arrangement,
    Loop,
    Song,
}

/// Positions on a plugin number's slider: the ends and nineteen between, the same notches as − and +.
const SLIDER_STOPS: usize = 21;

/// What the open parameter panel is about.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    /// The parameters of plugin `index` on pad `pad`.
    Plugin { pad: usize, index: usize },
    /// The list of plugins to add to pad `pad`.
    Add { pad: usize },
}

pub struct DrumMachine {
    session: Session,
    // Held for its Drop: the sound stops when the window state goes.
    _audio: Audio,
    focus: FocusHandle,
    tiling: bool,
    status: SharedString,
    latency_log: bool,
    bar_pressed: bool,
    /// A drag over the bar header picking steps: the step it began on and the last step it reached.
    step_drag: Option<(u32, u32)>,
    /// A drag of the loop strip's bottom edge: the pointer y and the rows height where it began.
    strip_drag: Option<(f32, f32)>,
    panel: Option<Panel>,
    menu: Option<Menu>,
    /// A command a menu item asked for that needs a dialog; it runs right after the pick.
    queued: Option<Command>,
    logged: Option<String>,
    pending_logged: usize,
    collab: Collab,
    /// A clip of the arrangement being dragged, and the bar it would go to.
    clip_drag: Option<(usize, Option<drummachine_core::time::Tick>)>,
    /// How far into the clip being dragged it was picked up, in ticks (measured at the press).
    clip_grab: Option<drummachine_core::time::Tick>,
    /// Where the text of the open edit field was last laid out (for a click that places the caret).
    field_bounds: Bounds<gpui::Pixels>,
    /// A loop range being drawn or moved on a loop bar.
    loop_drag: Option<loop_range::LoopDrag>,
    /// A clip edge being dragged to repeat the clip.
    repeat_drag: Option<loop_range::RepeatDrag>,
    /// The arrangement clip whose buttons show.
    clip_sel: Option<usize>,
    /// The lane panel shows the arrangement instead of the timeline of passes.
    show_arrangement: bool,
    /// A confirm dialog: New or Open over unsaved changes, or clearing the arrangement or the loop bank.
    confirm: Option<Confirm>,
    /// The folder of the last file dialog's pick; the next dialog starts there.
    last_dir: Option<PathBuf>,
    /// Drag of the arrangement lane height: pointer y and the height where it began.
    arrangement_drag: Option<(f32, f32)>,
    /// Drag of the loop-strip pad-label column width: pointer x and the width where it began.
    label_drag: Option<(f32, f32)>,
    /// Horizontal zoom of the arrangement lane (1 is 48 px per bar).
    /// Dragging the playhead or a timeline ruler, and whether the seek snaps to a bar.
    playhead_drag: Option<(SeekLane, bool)>,
    /// A saved loop being dragged in the bank, and the index it would be inserted before.
    bank_drag: Option<(SavedId, Option<usize>)>,
    arrangement_seek_bounds: Bounds<gpui::Pixels>,
    loop_seek_bounds: Bounds<gpui::Pixels>,
    song_seek_bounds: Bounds<gpui::Pixels>,
    arrangement_scroll: ScrollHandle,
    timeline_scroll: ScrollHandle,
    loop_rows_scroll: ScrollHandle,
    bank_scroll: ScrollHandle,
    pads_scroll: ScrollHandle,
    scroll_drag: Option<scroll::ScrollDrag>,
    overflow_sig: u8,
    /// The output watch's warning cell (muted, zero volume or a changed default output), when the device is watched.
    pub(crate) output_watch: Option<std::sync::Arc<std::sync::Mutex<Option<String>>>>,
    /// The warning shown in the title bar, and one dismissed (hidden until the warning changes).
    output_warning: Option<String>,
    dismissed_warning: Option<String>,
}

fn short(plugin: &str) -> &str {
    plugin.rsplit('.').next().unwrap_or(plugin)
}

fn grid_name(g: Grid) -> &'static str {
    match g {
        Grid::Quarter => "1/4",
        Grid::Eighth => "1/8",
        Grid::Sixteenth => "1/16",
        Grid::ThirtySecond => "1/32",
        Grid::SixtyFourth => "1/64",
        Grid::EighthTriplet => "1/8T",
        Grid::SixteenthTriplet => "1/16T",
    }
}

impl DrumMachine {
    pub fn new(session: Session, audio: Audio, status: String, tiling: bool, latency_log: bool, collab: Collab, cx: &mut Context<Self>) -> Self {
        DrumMachine {
            session,
            _audio: audio,
            focus: cx.focus_handle(),
            tiling,
            status: status.into(),
            latency_log,
            bar_pressed: false,
            step_drag: None,
            strip_drag: None,
            panel: None,
            menu: None,
            queued: None,
            logged: None,
            pending_logged: 0,
            collab,
            clip_drag: None,
            clip_grab: None,
            field_bounds: Bounds::default(),
            loop_drag: None,
            repeat_drag: None,
            clip_sel: None,
            show_arrangement: false,
            confirm: None,
            last_dir: None,
            arrangement_drag: None,
            label_drag: None,
            playhead_drag: None,
            bank_drag: None,
            arrangement_seek_bounds: Bounds { origin: point(px(0.0), px(0.0)), size: size(px(0.0), px(0.0)) },
            loop_seek_bounds: Bounds { origin: point(px(0.0), px(0.0)), size: size(px(0.0), px(0.0)) },
            song_seek_bounds: Bounds { origin: point(px(0.0), px(0.0)), size: size(px(0.0), px(0.0)) },
            arrangement_scroll: ScrollHandle::new(),
            timeline_scroll: ScrollHandle::new(),
            loop_rows_scroll: ScrollHandle::new(),
            bank_scroll: ScrollHandle::new(),
            pads_scroll: ScrollHandle::new(),
            scroll_drag: None,
            overflow_sig: 0,
            output_watch: None,
            output_warning: None,
            dismissed_warning: None,
        }
    }

    /// Starts the poll of what the audio thread reported, and the blur handlers. Call once after the window exists.
    pub fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        crate::x11_chromeless::apply();
        // Losing focus or the window going inactive releases every held pad, so none sticks.
        cx.on_blur(&self.focus.clone(), window, |this, _, cx| {
            this.session.focus_lost();
            cx.notify();
        })
        .detach();
        cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.session.focus_lost();
                cx.notify();
            }
        })
        .detach();
        cx.on_app_quit(|this, _| {
            this.collab.leave();
            async {}
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let mut n = 0u32;
            loop {
                cx.background_executor().timer(Duration::from_millis(4)).await;
                n = n.wrapping_add(1);
                let alive = this
                    .update(cx, |this, cx| {
                        if n == 1 || n == 25 {
                            crate::x11_chromeless::apply();
                        }
                        // The playhead is redrawn about thirty times a second while the loop plays; other changes at once.
                        if this.session.poll() || (n.is_multiple_of(8) && this.session.is_playing()) {
                            this.follow_arrangement_playhead();
                            cx.notify();
                        }
                        let sig = this.overflow_sig();
                        if sig != this.overflow_sig {
                            this.overflow_sig = sig;
                            cx.notify();
                        }
                        this.collab.post_transport(&this.session);
                        if this.collab.follow_session(&mut this.session) {
                            cx.notify();
                        }
                        if n.is_multiple_of(25) && this.collab.tick(&mut this.session) {
                            cx.notify();
                        }
                        if n.is_multiple_of(25) && this.poll_output_warning() {
                            cx.notify();
                        }
                        if crate::EXIT.load(std::sync::atomic::Ordering::Relaxed) {
                            this.collab.leave();
                            println!("exit");
                            std::process::exit(0);
                        }
                        if this.latency_log {
                            for ms in this.session.take_latency_ms() {
                                println!("press-to-block ms={ms:.3}");
                            }
                            let pending = this.session.stretching();
                            if pending != this.pending_logged {
                                println!("stretch pending={pending}");
                                this.pending_logged = pending;
                            }
                            let message = this.session.message().map(str::to_string);
                            if message != this.logged {
                                if let Some(m) = &message {
                                    println!("message: {m}");
                                }
                                this.logged = message;
                            }
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        })
        .detach();
    }

    fn mods(m: &gpui::Modifiers) -> Modifiers {
        Modifiers { control: m.control, shift: m.shift, alt: m.alt, platform: m.platform }
    }

    // ---- dialogs -----------------------------------------------------------------------------------------------------------

    /// Where a file dialog starts: the folder of the last pick, else beside the open project, else home.
    fn start_dir(&self) -> PathBuf {
        self.last_dir
            .clone()
            .or_else(|| self.session.folder().and_then(|f| f.parent()).map(PathBuf::from))
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("/"))
    }

    /// Runs a dialog's answer: the next dialog starts in the folder of what was picked, and a dialog that could not open (no file
    /// chooser portal, for one) says so instead of doing nothing.
    fn dialog_answer(
        &mut self,
        answer: Result<Option<PathBuf>, String>,
        then: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) {
        match answer {
            Ok(Some(path)) => {
                self.last_dir = path.parent().map(PathBuf::from);
                then(self, path, cx);
            }
            Ok(None) => {}
            Err(e) => self.session.set_message(format!("The file dialog did not open: {e}")),
        }
    }

    fn pick_paths(
        &mut self,
        files: bool,
        prompt: &'static str,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static,
    ) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files, directories: !files, multiple: false, prompt: Some(prompt.into()) });
        cx.spawn(async move |this, cx| {
            let Ok(answer) = rx.await else { return };
            let answer = answer.map(|paths| paths.and_then(|p| p.into_iter().next())).map_err(|e| e.to_string());
            this.update(cx, |this, cx| {
                this.dialog_answer(answer, then, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn pick_new_path(&mut self, name: &str, cx: &mut Context<Self>, then: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static) {
        let rx = cx.prompt_for_new_path(&self.start_dir(), Some(name));
        cx.spawn(async move |this, cx| {
            let Ok(answer) = rx.await else { return };
            let answer = answer.map_err(|e| e.to_string());
            this.update(cx, |this, cx| {
                this.dialog_answer(answer, then, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Open: asks first when the project has unsaved changes, then picks a `.songnotes` file (or a project's `project.json`).
    fn open_project(&mut self, cx: &mut Context<Self>) {
        if self.session.is_dirty() {
            self.confirm = Some(Confirm::Open);
        } else {
            self.pick_project_file(cx);
        }
    }

    /// Open folder: the same, picking a project folder.
    fn open_project_folder(&mut self, cx: &mut Context<Self>) {
        if self.session.is_dirty() {
            self.confirm = Some(Confirm::OpenFolder);
        } else {
            self.pick_project(cx);
        }
    }

    fn pick_project_file(&mut self, cx: &mut Context<Self>) {
        self.pick_paths(true, "Open a .songnotes file or a project.json", cx, |this, path, _| this.open_path(&path));
    }

    fn pick_project(&mut self, cx: &mut Context<Self>) {
        self.pick_paths(false, "Open a project folder", cx, |this, path, _| this.open_path(&path));
    }

    /// Opens what was picked: a `.songnotes` file opens into a new folder beside it (`Beat.songnotes` into `Beat/`, or `Beat 2/` when
    /// that is taken), where later saves go; a `project.json` opens its folder; a folder opens as it is.
    fn open_path(&mut self, path: &Path) {
        let r = if drummachine_core::bundle::is_bundle(path) {
            let folder = drummachine_core::bundle::folder_beside(path);
            let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            let opened = std::fs::read(path).map_err(CoreError::from).and_then(|bytes| self.session.open_bundle(&bytes, &folder, &name));
            if opened.is_ok() {
                self.session.set_message(format!("Opened {name} into {}", folder.display()));
            }
            opened
        } else if path.is_dir() {
            self.session.open(path)
        } else if path.file_name().is_some_and(|n| n == drummachine_core::file::PROJECT_FILE) {
            self.session.open(path.parent().unwrap_or(path))
        } else {
            Err(CoreError::Invalid(format!(
                "{} is not a project: pick a .songnotes file or a project.json (Open folder picks a folder)",
                path.display()
            )))
        };
        self.session.note(r);
        self.panel = None;
        self.clip_sel = None;
    }

    /// Save .songnotes: writes a copy of the project as one file, for the phone app or another computer.
    fn save_bundle(&mut self, cx: &mut Context<Self>) {
        let stem = self
            .session
            .folder()
            .and_then(|f| f.file_name())
            .map_or_else(|| self.session.project().name.clone(), |n| n.to_string_lossy().into_owned());
        let name = format!("{stem}.{}", drummachine_core::bundle::EXTENSION);
        self.pick_new_path(&name, cx, |this, path, _| {
            let r = this.session.save_bundle(&path);
            this.session.note(r);
        });
    }

    /// Save: into the project's folder, or through Save as the first time.
    fn save_project(&mut self, cx: &mut Context<Self>) {
        if self.session.folder().is_some() {
            let r = self.session.save();
            self.session.note(r);
        } else {
            self.save_project_as(cx);
        }
    }

    /// Save as: always asks for the project folder's place and name; later saves go there.
    fn save_project_as(&mut self, cx: &mut Context<Self>) {
        let name = self
            .session
            .folder()
            .and_then(|f| f.file_name())
            .map_or_else(|| self.session.project().name.clone(), |n| n.to_string_lossy().into_owned());
        let name = if name.trim().is_empty() { "beat".to_string() } else { name };
        self.pick_new_path(&name, cx, |this, path, _| {
            let r = this.session.save_as(&path);
            this.session.note(r);
        });
    }

    fn export_mix(&mut self, cx: &mut Context<Self>) {
        let stem = self.session.folder().and_then(|f| f.file_name()).map_or_else(|| "mix".to_string(), |n| n.to_string_lossy().into_owned());
        let name = format!("{stem}.{}", self.session.export_format().extension());
        self.pick_new_path(&name, cx, |this, path, _| {
            let r = this.session.export_mix(&path);
            this.session.note(r);
        });
    }

    fn add_pad_from_wav(&mut self, cx: &mut Context<Self>) {
        self.pick_paths(true, "Add a pad with a WAV sound", cx, move |this, path, _| {
            let r = this.session.add_pad(Some(&path));
            this.session.note(r);
        });
    }

    fn load_sound(&mut self, pad: usize, cx: &mut Context<Self>) {
        self.pick_paths(true, "Load a WAV sound", cx, move |this, path, _| {
            let r = this.session.load_sound_file(pad, &path);
            this.session.note(r);
        });
    }

    fn export_pad(&mut self, pad: usize, cx: &mut Context<Self>) {
        let name = format!("{}.{}", self.session.pad_label(pad), self.session.export_format().extension());
        self.pick_new_path(&name, cx, move |this, path, _| {
            let r = this.session.export_pad(pad, &path);
            this.session.note(r);
        });
    }

    /// Removes the selected arrangement clip on Delete or Backspace, unless a text field is being typed.
    fn delete_selected_clip_key(&mut self, key: &str, mods: &gpui::Modifiers) {
        if mods.control || mods.alt || mods.platform {
            return;
        }
        if key != "backspace" && key != "delete" {
            return;
        }
        if self.session.typing().is_some() {
            return;
        }
        let Some(index) = self.clip_sel.take() else { return };
        let r = self.session.remove_clip(index);
        self.session.note(r);
    }

    /// Copy, cut and paste in an open edit field. Returns whether the key was one of them.
    fn edit_clipboard(&mut self, key: &str, mods: &gpui::Modifiers, cx: &mut Context<Self>) -> bool {
        if self.session.typing().is_none() || !(mods.control || mods.platform) || mods.alt {
            return false;
        }
        match key {
            "c" | "x" => {
                if let Some(text) = self.session.typing_selection() {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                    if key == "x" {
                        self.session.typing_delete_selection();
                    }
                }
                true
            }
            "v" => {
                if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.session.typing_paste(&text);
                }
                true
            }
            _ => false,
        }
    }

    fn run(&mut self, command: Command, cx: &mut Context<Self>) {
        match command {
            Command::Save => self.save_project(cx),
            Command::SaveAs => self.save_project_as(cx),
            Command::OpenFolder => self.open_project_folder(cx),
            Command::SaveBundle => self.save_bundle(cx),
            Command::Open => self.open_project(cx),
            Command::New => self.ask_new_project(),
            Command::Export => self.export_mix(cx),
        }
    }

    // ---- small parts -------------------------------------------------------------------------------------------------------

    fn control(&self, label: &'static str, cx: &mut Context<Self>, act: fn(&mut Window, &mut App)) -> impl IntoElement {
        div()
            .id(label)
            .w(px(40.0))
            .h(px(BAR))
            .flex()
            .items_center()
            .justify_center()
            .text_color(rgb(TEXT))
            .hover(|s| s.bg(rgb(HOVER)))
            .cursor(CursorStyle::PointingHand)
            .window_control_area(match label {
                "–" => gpui::WindowControlArea::Min,
                "□" => gpui::WindowControlArea::Max,
                _ => gpui::WindowControlArea::Close,
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |_, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    act(window, cx);
                }),
            )
            .child(label)
    }

    /// The title bar buttons, as (before the logo, after the title): the traditional order on macOS (close, minimize, maximize, at the
    /// left), minimize, maximize and close at the right elsewhere.
    fn window_buttons(&self, minimize: bool, maximize: bool, close: bool, cx: &mut Context<Self>) -> (Vec<gpui::AnyElement>, Vec<gpui::AnyElement>) {
        let mut v: Vec<gpui::AnyElement> = vec![];
        if cfg!(target_os = "macos") {
            if close {
                v.push(self.control("×", cx, |_, cx| cx.quit()).into_any_element());
            }
            if minimize {
                v.push(self.control("–", cx, |w, _| w.minimize_window()).into_any_element());
            }
            if maximize {
                v.push(self.control("□", cx, |w, _| w.zoom_window()).into_any_element());
            }
            (v, vec![])
        } else {
            if minimize {
                v.push(self.control("–", cx, |w, _| w.minimize_window()).into_any_element());
            }
            if maximize {
                v.push(self.control("□", cx, |w, _| w.zoom_window()).into_any_element());
            }
            if close {
                v.push(self.control("×", cx, |_, cx| cx.quit()).into_any_element());
            }
            (vec![], v)
        }
    }

    /// A text button. `on` draws it as switched on; `color` overrides the on colour.
    fn button(
        &self,
        id: impl Into<gpui::ElementId>,
        label: impl Into<SharedString>,
        on: bool,
        color: u32,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .px_2()
            .py(px(3.0))
            .rounded_md()
            .text_sm()
            .bg(rgb(if on { color } else { BUTTON }))
            .text_color(rgb(if on { theme::text_on(color) } else { TEXT }))
            .hover(|s| s.opacity(0.85))
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    act(this, cx);
                    cx.notify();
                }),
            )
            .child(label.into())
    }

    fn edge(&self, e: Edge, cx: &mut Context<Self>) -> impl IntoElement {
        let (cursor, base, resize) = match e {
            Edge::Top => (CursorStyle::ResizeUpDown, div().w_full().h(px(EDGE)).top_0().left_0(), ResizeEdge::Top),
            Edge::Bottom => (CursorStyle::ResizeUpDown, div().w_full().h(px(EDGE)).bottom_0().left_0(), ResizeEdge::Bottom),
            Edge::Left => (CursorStyle::ResizeLeftRight, div().h_full().w(px(EDGE)).left_0().top_0(), ResizeEdge::Left),
            Edge::Right => (CursorStyle::ResizeLeftRight, div().h_full().w(px(EDGE)).right_0().top_0(), ResizeEdge::Right),
            Edge::TopLeft => (CursorStyle::ResizeUpLeftDownRight, div().w(px(CORNER)).h(px(CORNER)).top_0().left_0(), ResizeEdge::TopLeft),
            Edge::TopRight => (CursorStyle::ResizeUpRightDownLeft, div().w(px(CORNER)).h(px(CORNER)).top_0().right_0(), ResizeEdge::TopRight),
            Edge::BottomLeft => (CursorStyle::ResizeUpRightDownLeft, div().w(px(CORNER)).h(px(CORNER)).bottom_0().left_0(), ResizeEdge::BottomLeft),
            Edge::BottomRight => {
                (CursorStyle::ResizeUpLeftDownRight, div().w(px(CORNER)).h(px(CORNER)).bottom_0().right_0(), ResizeEdge::BottomRight)
            }
        };
        base.absolute().cursor(cursor).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |_, _: &MouseDownEvent, window, _| {
                window.start_window_resize(resize);
            }),
        )
    }

    // ---- the sections ------------------------------------------------------------------------------------------------------

    fn title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = controls_for(self.tiling);
        let title = format!("SongNotes drum machine · {}{}", self.session.project().name, if self.session.is_dirty() { " •" } else { "" });
        let mut bar = div()
            .id("bar")
            .window_control_area(gpui::WindowControlArea::Drag)
            .w_full()
            .h(px(BAR))
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .bg(rgb(BAR_BG))
            // The window move starts on the first drag motion (see the root's mouse-move), not on the press: on X11 the move grabs the
            // pointer and the second click of a double click would never arrive.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, window, _| {
                    if ev.click_count == 2 {
                        this.bar_pressed = false;
                        window.zoom_window();
                    } else {
                        this.bar_pressed = true;
                    }
                }),
            )
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &MouseUpEvent, _, _| this.bar_pressed = false));
        let (lead, trail) = self.window_buttons(controls.minimize, controls.maximize, controls.close, cx);
        bar = bar.children(lead);
        let bar = bar
            .child(img(logo()).flex_none().ml(px(8.0)).size(px(18.0)))
            .child(div().flex_none().pl(px(8.0)).text_color(rgb(DIM)).child(title))
            .child(version_label())
            .child(div().flex_1().min_w_0().flex().flex_row().items_center().justify_end().gap_1().children(self.warning_chip(cx)));
        bar.children(trail)
    }

    /// Takes the output watch's latest warning; true when what the title bar shows changed.
    fn poll_output_warning(&mut self) -> bool {
        let Some(cell) = &self.output_watch else { return false };
        let now = cell.lock().ok().and_then(|w| w.clone());
        if now == self.output_warning {
            return false;
        }
        if self.latency_log {
            println!("output warning: {}", now.as_deref().unwrap_or("none"));
        }
        self.output_warning = now;
        true
    }

    /// The output warning in the title bar (amber, with a dismiss button), unless dismissed.
    fn warning_chip(&self, cx: &mut Context<Self>) -> Option<Div> {
        let w = self.output_warning.clone()?;
        if self.dismissed_warning.as_ref() == Some(&w) {
            return None;
        }
        let tip: SharedString = w.clone().into();
        Some(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_1()
                .min_w_0()
                .px_2()
                .rounded_md()
                .bg(rgb(WARN_BG))
                .child(
                    div()
                        .id("output-warning")
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_xs()
                        .text_color(rgb(WARN))
                        .child(format!("⚠ {w}"))
                        .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into()),
                )
                .child(
                    self.button("output-warning-dismiss", "Dismiss", false, BUTTON_ON, cx, move |t, _| {
                        if t.latency_log {
                            println!("output warning dismissed");
                        }
                        t.dismissed_warning = Some(w.clone());
                    })
                    .text_xs()
                    .py(px(0.0)),
                ),
        )
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = &self.session;
        let playing = s.is_playing();
        let rec = s.rec_state();
        let (rec_label, rec_on) = match rec {
            RecState::Off => ("● Rec", false),
            RecState::Armed => ("● Armed", true),
            RecState::Recording => ("● Recording", true),
            RecState::Finishing => ("● Ending", true),
        };
        let q = s.project().quantize;
        let mode = s.settings().record.mode;
        let pos = s
            .playhead_beats()
            .map(|b| format!("bar {} · beat {}", bar_of_beat(b) + 1, (b.floor() as u32) % 4 + 1))
            .unwrap_or_else(|| "stopped".into());
        // with a pass selected none of the views is what plays
        let view = s.selected_pass().is_none().then(|| s.view());
        let row = |children: Vec<gpui::AnyElement>| div().flex().flex_row().flex_wrap().items_center().gap_2().children(children);
        let r1 = row(vec![
            self.rewind_button(cx).into_any_element(),
            self.button("play", if playing { "Pause" } else { "Play" }, playing, BUTTON_ON, cx, |t, _| t.session.toggle_play()).into_any_element(),
            self.button("stop", "Stop", false, BUTTON_ON, cx, |t, _| t.session.stop()).into_any_element(),
            self.button("rec", rec_label, rec_on, REC, cx, |t, _| t.session.toggle_arm()).into_any_element(),
            self.button("undo", "Undo", false, BUTTON_ON, cx, |t, _| {
                t.session.undo();
            })
            .into_any_element(),
            div().w(px(8.0)).into_any_element(),
            self.button("bpm-", "−", false, BUTTON_ON, cx, |t, _| {
                let r = t.session.nudge_bpm(-1);
                t.session.note(r);
            })
            .into_any_element(),
            self.bpm_field(cx).into_any_element(),
            self.button("bpm+", "+", false, BUTTON_ON, cx, |t, _| {
                let r = t.session.nudge_bpm(1);
                t.session.note(r);
            })
            .into_any_element(),
            div().text_color(rgb(DIM)).child(pos).into_any_element(),
            div().w(px(8.0)).into_any_element(),
            self.button("file-new", "New", false, BUTTON_ON, cx, |t, _| t.ask_new_project()).into_any_element(),
            self.button("file-open", "Open", false, BUTTON_ON, cx, |t, cx| t.open_project(cx)).into_any_element(),
            self.button("file-save", "Save", false, BUTTON_ON, cx, |t, cx| t.save_project(cx)).into_any_element(),
            self.button("file-save-as", "Save as", false, BUTTON_ON, cx, |t, cx| t.save_project_as(cx)).into_any_element(),
            self.button("file-export", format!("Export {}", self.session.export_format().label()), false, BUTTON_ON, cx, |t, cx| t.export_mix(cx))
                .into_any_element(),
            self.dropdown(
                "file-format",
                Menu::Format,
                self.session.export_format().label(),
                ExportFormat::ALL.iter().map(|f| (f.label().to_string(), *f == self.session.export_format())).collect(),
                cx,
                |t, i| t.session.set_export_format(ExportFormat::ALL[i]),
            )
            .into_any_element(),
            self.dropdown(
                "file-more",
                Menu::File,
                "More",
                vec![("Open folder… (Ctrl+Shift+O)".to_string(), false), ("Save .songnotes… (Ctrl+Shift+E)".to_string(), false)],
                cx,
                |t, i| t.queued = Some(if i == 0 { Command::OpenFolder } else { Command::SaveBundle }),
            )
            .into_any_element(),
        ]);
        let r2 = row(vec![
            div().text_color(rgb(DIM)).text_sm().child("Plays").into_any_element(),
            self.button("view-loop", "Loop", view == Some(View::Loop), BUTTON_ON, cx, |t, _| {
                let r = t.session.set_view(View::Loop);
                t.session.note(r);
            })
            .into_any_element(),
            self.button("view-pass", "Newest pass", view == Some(View::Pass), BUTTON_ON, cx, |t, _| {
                let r = t.session.set_view(View::Pass);
                t.show_arrangement = false;
                t.session.note(r);
            })
            .into_any_element(),
            self.button("view-song", "Song", view == Some(View::Song), BUTTON_ON, cx, |t, _| {
                let r = t.session.set_view(View::Song);
                t.show_arrangement = false;
                t.session.note(r);
            })
            .into_any_element(),
            self.button("view-arrangement", "Arrangement", view == Some(View::Arrangement), BUTTON_ON, cx, |t, _| {
                let r = t.session.set_view(View::Arrangement);
                t.show_arrangement = t.session.view() == View::Arrangement || t.show_arrangement;
                t.session.note(r);
            })
            .into_any_element(),
            div().w(px(8.0)).into_any_element(),
            div().text_color(rgb(DIM)).text_sm().child("Snap").into_any_element(),
            self.button("snap", if q.enabled { "On" } else { "Off" }, q.enabled, BUTTON_ON, cx, move |t, _| t.session.set_snap(!q.enabled))
                .into_any_element(),
            self.dropdown(
                "grid",
                Menu::Grid,
                grid_name(q.grid),
                Grid::ALL.iter().map(|g| (grid_name(*g).to_string(), *g == q.grid)).collect(),
                cx,
                |t, i| t.session.set_grid(Grid::ALL[i]),
            )
            .into_any_element(),
            self.button("resnap", "Snap again", false, BUTTON_ON, cx, |t, _| {
                t.session.requantize_last_pass();
            })
            .into_any_element(),
            self.button("commit", "Commit", false, BUTTON_ON, cx, |t, _| {
                t.session.commit_last_pass();
            })
            .into_any_element(),
            div().w(px(8.0)).into_any_element(),
            self.button("mode", if mode == RecordMode::Overdub { "Overdub" } else { "Replace" }, false, BUTTON_ON, cx, |t, _| {
                t.session.toggle_record_mode()
            })
            .into_any_element(),
            div().text_color(rgb(DIM)).text_sm().child("delay").into_any_element(),
            self.button("lat-", "−", false, BUTTON_ON, cx, |t, _| {
                let ms = t.session.settings().record.latency_ms - 5.0;
                t.session.set_latency_ms(ms);
            })
            .into_any_element(),
            self.number_field("lat-field", Field::Latency, number_text(s.settings().record.latency_ms), "ms", cx).text_sm().into_any_element(),
            self.button("lat+", "+", false, BUTTON_ON, cx, |t, _| {
                let ms = t.session.settings().record.latency_ms + 5.0;
                t.session.set_latency_ms(ms);
            })
            .into_any_element(),
        ]);
        div().flex_none().flex().flex_col().gap_2().px_3().py_2().child(r1).child(r2).child(self.live_row(cx)).child(self.along_row(cx))
    }

    fn column(&self, i: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let s = &self.session;
        let lit = s.is_lit(i);
        let gate = s.pad_is_gate(i);
        let learning = s.learning() == Some(i);
        let key_text = if learning { "press a key…".to_string() } else { s.pad_key(i).map_or("no key".to_string(), str::to_uppercase) };
        let mut peaks = s.peaks(i, 24);
        let top = peaks.iter().copied().fold(0.0f32, f32::max);
        if top > 0.0 {
            peaks.iter_mut().for_each(|p| *p /= top);
        }
        let mut wave = div().h(px(26.0)).w_full().flex().flex_row().items_center().gap(px(1.0));
        for p in &peaks {
            wave = wave.child(div().flex_1().h(px((p * 24.0).max(1.0))).bg(rgb(theme::TEAL_BLUE)));
        }
        if peaks.is_empty() {
            wave = wave.child(div().text_xs().text_color(rgb(DIM)).child("no sound"));
        }
        let mut chips = div().flex().flex_row().flex_wrap().gap_1();
        let chain = &s.project().keys[i].chain;
        for (ci, step) in chain.iter().enumerate() {
            let open = self.panel == Some(Panel::Plugin { pad: i, index: ci });
            chips = chips.child(
                self.button(("chip", i * 100 + ci), short(&step.plugin).to_string(), open, BUTTON_ON, cx, move |t, _| {
                    t.panel = if t.panel == Some(Panel::Plugin { pad: i, index: ci }) { None } else { Some(Panel::Plugin { pad: i, index: ci }) };
                })
                .text_xs()
                .opacity(if step.bypass { 0.45 } else { 1.0 }),
            );
        }
        chips = chips.child(
            self.button(("add", i), "+", self.panel == Some(Panel::Add { pad: i }), BUTTON_ON, cx, move |t, _| {
                t.panel = if t.panel == Some(Panel::Add { pad: i }) { None } else { Some(Panel::Add { pad: i }) };
            })
            .text_xs(),
        );
        div()
            .id(("column", i))
            .w(px(COLUMN))
            .flex_none()
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .rounded_md()
            .bg(rgb(PANEL))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(self.name_field(("pad-name", i), Field::PadName { pad: i }, s.pad_label(i).to_string(), cx).text_sm())
                    .child(
                        self.button(("remove-pad", i), "✕", false, BUTTON_ON, cx, move |t, _| {
                            t.panel = None; // the pads after it move up one
                            let r = t.session.remove_pad(i);
                            t.session.note(r);
                        })
                        .text_xs()
                        .flex_none(),
                    ),
            )
            .child(wave)
            .child(
                div()
                    .id(("pad", i))
                    .h(px(64.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .rounded_md()
                    .bg(rgb(if lit {
                        PAD_LIT
                    } else if gate {
                        PAD_GATE
                    } else {
                        PAD
                    }))
                    .text_color(rgb(if lit { theme::text_on(PAD_LIT) } else { TEXT }))
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            this.session.mouse_down(i);
                            cx.notify();
                        }),
                    )
                    .child(div().text_lg().child(s.pad_key(i).map_or(String::new(), str::to_uppercase)))
                    .child(div().text_xs().opacity(0.7).child(if gate { "gate" } else { "one-shot" })),
            )
            .child(
                self.button(("key", i), format!("Key: {key_text}"), learning, BUTTON_ON, cx, move |t, _| {
                    if t.session.learning() == Some(i) {
                        t.session.cancel_learn();
                    } else {
                        t.session.begin_learn(i);
                    }
                })
                .text_xs(),
            )
            .child(chips)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_1()
                    .child(self.button(("load", i), "Load", false, BUTTON_ON, cx, move |t, cx| t.load_sound(i, cx)).text_xs())
                    .child(self.button(("export", i), "Export", false, BUTTON_ON, cx, move |t, cx| t.export_pad(i, cx)).text_xs())
                    .child(
                        self.button(("gate", i), "G", gate, BUTTON_ON, cx, move |t, _| {
                            let r = t.session.toggle_gate(i);
                            t.session.note(r);
                        })
                        .text_xs(),
                    )
                    .children((!peaks.is_empty()).then(|| {
                        self.button(("bpm", i), "BPM", false, BUTTON_ON, cx, move |t, _| {
                            let r = t.session.detect_pad_tempo(i);
                            t.session.note(r);
                        })
                        .text_xs()
                        .tooltip(|_, cx| cx.new(|_| Tip("Find this sound's tempo and show it (Use sets the song to it)".into())).into())
                    }))
                    .child(
                        self.button(("follow", i), "Follow tempo", self.session.pad_follows(i), BUTTON_ON, cx, move |t, _| {
                            let r = t.session.toggle_follow(i);
                            t.session.note(r);
                        })
                        .text_xs(),
                    ),
            )
    }

    fn panel_view(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let panel = self.panel?;
        let s = &self.session;
        // undo (Ctrl+Z) can take away the pad a panel was open on
        let (Panel::Add { pad } | Panel::Plugin { pad, .. }) = panel;
        if pad >= s.pad_count() || matches!(panel, Panel::Plugin { index, .. } if index >= s.project().keys[pad].chain.len()) {
            return None;
        }
        let mut p = div().flex_none().flex().flex_row().flex_wrap().items_center().gap_2().mx_3().p_2().rounded_md().bg(rgb(PANEL));
        match panel {
            Panel::Add { pad } => {
                p = p.child(div().text_sm().text_color(rgb(DIM)).child(format!("Add a plugin to {}:", s.pad_label(pad))));
                let mut ids: Vec<&'static str> = s.registry().ids().collect();
                ids.sort_unstable();
                for (n, id) in ids.into_iter().enumerate() {
                    p = p.child(self.button(
                        ("plug", n),
                        short(id).to_string(),
                        false,
                        BUTTON_ON,
                        cx,
                        move |t, _| match t.session.add_plugin(pad, id) {
                            Ok(index) => t.panel = Some(Panel::Plugin { pad, index }),
                            Err(e) => t.session.set_message(e.to_string()),
                        },
                    ));
                }
            }
            Panel::Plugin { pad, index } => {
                let Ok(params) = s.params_of(pad, index) else { return None };
                let step = &s.project().keys[pad].chain[index];
                p = p.child(div().text_sm().text_color(rgb(TEXT)).child(format!("{} on {}", short(&step.plugin), s.pad_label(pad))));
                for (n, v) in params.into_iter().enumerate() {
                    let name = v.name;
                    let mut row = div().flex().flex_row().items_center().gap_1().child(div().text_sm().text_color(rgb(DIM)).child(name));
                    row = match &v.value {
                        // a number: − and +, the typed field and the slider
                        Param::Float(x) => row
                            .child(self.button(("pm", n), "−", false, BUTTON_ON, cx, move |t, _| {
                                let r = t.session.nudge_param(pad, index, name, -1);
                                t.session.note(r);
                            }))
                            .child(
                                self.number_field(("pf", n), Field::Param { pad, index, name }, number_text((x * 10.0).round() / 10.0), v.unit, cx)
                                    .text_sm(),
                            )
                            .child(self.button(("pp", n), "+", false, BUTTON_ON, cx, move |t, _| {
                                let r = t.session.nudge_param(pad, index, name, 1);
                                t.session.note(r);
                            }))
                            .child(self.slider(n, pad, index, name, v.min, v.max, *x, cx)),
                        Param::Bool(b) => {
                            let b = *b;
                            row.child(self.button(("pb", n), if b { "On" } else { "Off" }, b, BUTTON_ON, cx, move |t, _| {
                                let r = t.session.set_param(pad, index, name, Param::Bool(!b));
                                t.session.note(r);
                            }))
                        }
                        Param::Choice(c) => {
                            let options: Vec<&'static str> = match &v.kind {
                                weirdnet_audio_plugin::ParamKind::Choice(o) => o.to_vec(),
                                _ => Vec::new(),
                            };
                            let list = options.iter().map(|o| (o.to_string(), o == c)).collect();
                            row.child(self.dropdown(("pc", n), Menu::Param { pad, index, name }, c.clone(), list, cx, move |t, i| {
                                let r = t.session.set_param(pad, index, name, Param::Choice(options[i].to_string()));
                                t.session.note(r);
                            }))
                        }
                    };
                    p = p.child(row);
                }
                let last = s.project().keys[pad].chain.len().saturating_sub(1);
                p = p
                    .child(self.button("bypass", if step.bypass { "Bypassed" } else { "Bypass" }, step.bypass, BUTTON_ON, cx, move |t, _| {
                        let r = t.session.toggle_bypass(pad, index);
                        t.session.note(r);
                    }))
                    .child(self.button("left", "◀", false, BUTTON_ON, cx, move |t, _| {
                        if index > 0 && t.session.move_plugin(pad, index, index - 1).is_ok() {
                            t.panel = Some(Panel::Plugin { pad, index: index - 1 });
                        }
                    }))
                    .child(self.button("right", "▶", false, BUTTON_ON, cx, move |t, _| {
                        if index < last && t.session.move_plugin(pad, index, index + 1).is_ok() {
                            t.panel = Some(Panel::Plugin { pad, index: index + 1 });
                        }
                    }))
                    .child(self.button("remove", "Remove", false, BUTTON_ON, cx, move |t, _| {
                        if t.session.remove_plugin(pad, index).is_ok() {
                            t.session.set_audition(pad, false);
                            t.panel = None;
                        }
                    }));
            }
        }
        let holding = s.is_auditioning(pad);
        // Hold pad keeps the pad sounding while its plugins are edited; each change plays it again (a held key or finger does the same)
        let p = p.child(self.button("hold", "Hold pad", holding, BUTTON_ON, cx, move |t, _| {
            let on = !t.session.is_auditioning(pad);
            t.session.set_audition(pad, on);
        }));
        Some(
            p.child(self.button("panel-close", "Close", false, BUTTON_ON, cx, move |t, _| {
                t.session.set_audition(pad, false);
                t.panel = None;
            }))
            .into_any_element(),
        )
    }

    /// The beat ruler: one cell per beat, the first beat of each bar numbered.
    fn ruler(&self, beats: u32) -> impl IntoElement {
        let mut r = div().flex().flex_row().w_full().h(px(16.0)).text_xs().text_color(rgb(DIM));
        for (b, label) in beat_labels(beats).into_iter().enumerate() {
            r = r.child(
                div().id(("beat", b)).flex_1().border_l_1().border_color(rgb(if label.is_some() { RULE } else { LINE })).pl(px(2.0)).children(label),
            );
        }
        r
    }

    fn capture_bounds(&self, cx: &mut Context<Self>, lane: SeekLane) -> impl IntoElement {
        let entity = cx.entity();
        canvas(
            move |bounds, _, cx| {
                entity.update(cx, |this, _| match lane {
                    SeekLane::Arrangement => this.arrangement_seek_bounds = bounds,
                    SeekLane::Loop => this.loop_seek_bounds = bounds,
                    SeekLane::Song => this.song_seek_bounds = bounds,
                });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .right_0()
        .bottom_0()
        .left_0()
    }

    pub(super) fn seekable_ruler(&self, lane: SeekLane, ruler: impl IntoElement, cx: &mut Context<Self>) -> impl IntoElement {
        let id = match lane {
            SeekLane::Arrangement => "arrangement-ruler-hit",
            SeekLane::Loop => "loop-ruler-hit",
            SeekLane::Song => "song-ruler-hit",
        };
        div()
            .id(id)
            .relative()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.menu = None;
                    this.playhead_drag = Some((lane, ev.modifiers.shift));
                    this.seek_playhead(ev.position.x, ev.modifiers.shift);
                    cx.notify();
                }),
            )
            .child(ruler)
            .child(self.capture_bounds(cx, lane))
    }

    pub(super) fn playhead_at_px(&self, x: f32, lane: SeekLane, cx: &mut Context<Self>) -> impl IntoElement {
        self.playhead_handle(lane, cx).left(px((x - 5.0).max(0.0)))
    }

    pub(super) fn playhead_at_frac(&self, f: f32, lane: SeekLane, cx: &mut Context<Self>) -> impl IntoElement {
        self.playhead_handle(lane, cx).left(relative(f.clamp(0.0, 1.0))).ml(px(-5.0))
    }

    fn playhead_handle(&self, lane: SeekLane, cx: &mut Context<Self>) -> Stateful<Div> {
        let id = match lane {
            SeekLane::Arrangement => "arrangement-playhead",
            SeekLane::Loop => "loop-playhead",
            SeekLane::Song => "song-playhead",
        };
        div()
            .id(id)
            .absolute()
            .top_0()
            .bottom_0()
            .w(px(10.0))
            .cursor(CursorStyle::ResizeColumn)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.menu = None;
                    this.playhead_drag = Some((lane, ev.modifiers.shift));
                    this.seek_playhead(ev.position.x, ev.modifiers.shift);
                    cx.notify();
                }),
            )
            .child(div().absolute().top_0().bottom_0().left(px(4.0)).w(px(2.0)).bg(rgb(PLAYHEAD)))
    }

    pub(super) fn seek_playhead(&mut self, x: gpui::Pixels, to_bar: bool) {
        let Some((lane, _)) = self.playhead_drag else { return };
        if let Some((_, snap)) = &mut self.playhead_drag {
            *snap = to_bar;
        }
        let Some((origin, w, beats)) = self.lane_geometry(lane) else { return };
        let t = ((f32::from(x) - origin) / w).clamp(0.0, 1.0);
        self.session.seek_beats_snapped(f64::from(t) * beats, to_bar);
    }

    fn loop_strip(&self, cx: &mut Context<Self>, fill: Option<f32>) -> impl IntoElement {
        let s = &self.session;
        let loop_ = &s.project().loop_;
        // with a pass selected the strip shows its hits over its own length and a click toggles a hit in the pass; else the step loop
        let selected = s.selected_pass();
        let steps = s.strip_steps();
        let per_beat = u32::from(loop_.subdivision.max(1));
        let beats = s.strip_beats();
        let per_bar = per_beat * u32::from(drummachine_core::BEATS_PER_BAR);
        let resolution = loop_.resolution();
        let mut steps_row =
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_1()
                .child(div().text_xs().text_color(rgb(if selected.is_some() { BUTTON_ON } else { DIM })).child(
                    match selected.and_then(|id| s.pass_number(id)) {
                        Some(n) => format!("Editing pass {n}"),
                        None => "Loop strip".to_string(),
                    },
                ))
                .child(div().w(px(12.0)))
                .child(div().text_xs().text_color(rgb(DIM)).child("Bars"))
                .child(
                    self.button("bars-less", "\u{2212}", false, BUTTON_ON, cx, |t, _| {
                        let r = t.session.nudge_bars(-1);
                        t.session.note(r);
                    })
                    .text_xs(),
                )
                .child(self.number_field("bars-field", Field::Bars, self.session.bars().to_string(), "", cx).text_xs())
                .child(
                    self.button("bars-more", "+", false, BUTTON_ON, cx, |t, _| {
                        let r = t.session.nudge_bars(1);
                        t.session.note(r);
                    })
                    .text_xs(),
                )
                .child(div().w(px(8.0)))
                .child(self.button("loop-clear", "Clear", false, BUTTON_ON, cx, |t, _| t.confirm = Some(Confirm::ClearLoop)).text_xs().tooltip(
                    |_, cx| cx.new(|_| Tip("Clear every pad's steps and recorded hits from the loop (Undo brings them back)".into())).into(),
                ))
                .child(div().w(px(12.0)))
                .child(div().text_xs().text_color(rgb(DIM)).child("Steps per bar"));
        for (gi, grid) in Grid::ALL.into_iter().enumerate() {
            let label = format!("{} · {}", grid.name(), u32::from(grid.steps_per_beat()) * u32::from(drummachine_core::BEATS_PER_BAR));
            steps_row = steps_row.child(
                self.button(("resolution", gi), label, resolution == Some(grid), BUTTON_ON, cx, move |t, _| {
                    let r = t.session.set_resolution(grid);
                    t.session.note(r);
                })
                .text_xs(),
            );
        }
        // Adding pads lives here, always in view (the pad columns scroll sideways once there are more than fit).
        steps_row = steps_row
            .child(div().w(px(12.0)))
            .child(self.number_field("pads-field", Field::Pads, s.pad_count().to_string(), "pads", cx).text_xs())
            .child(
                self.button("add-pad", "+ Pad", false, BUTTON_ON, cx, |t, _| {
                    let r = t.session.add_pad(None);
                    t.session.note(r);
                })
                .text_xs(),
            )
            .child(self.button("add-pad-wav", "+ Pad from WAV", false, BUTTON_ON, cx, |t, cx| t.add_pad_from_wav(cx)).text_xs())
            .child(
                self.dropdown(
                    "add-pad-stock",
                    Menu::Stock,
                    "+ Stock",
                    drummachine_core::starter::stock_names().iter().map(|n| (n.to_string(), false)).collect(),
                    cx,
                    |t, i| {
                        let r = t.session.add_stock_pad(drummachine_core::starter::stock_names()[i]);
                        t.session.note(r);
                    },
                )
                .text_xs(),
            );
        // Compare: another bank loop for notation only (a faint ghost on the cells, or a read-only strip of its own).
        let compare_name = s.compare_target().map(|c| c.name.clone());
        let ghost = compare_name.is_some() && !s.compare_separate();
        steps_row = steps_row.child(div().w(px(12.0))).child(div().text_xs().text_color(rgb(DIM)).child("Compare")).child(
            self.dropdown(
                "compare-pick",
                Menu::Compare,
                compare_name.clone().unwrap_or_else(|| "Off".to_string()),
                std::iter::once(("Off".to_string(), compare_name.is_none()))
                    .chain(s.bank().iter().map(|b| (b.name.clone(), Some(b.id) == s.compare_target().map(|c| c.id))))
                    .collect(),
                cx,
                |t, i| {
                    let id = (i > 0).then(|| t.session.bank().get(i - 1).map(|b| b.id)).flatten();
                    let r = t.session.set_compare(id);
                    t.session.note(r);
                },
            )
            .text_xs(),
        );
        if compare_name.is_some() {
            steps_row = steps_row.child(
                self.button("compare-separate", "Own strip", s.compare_separate(), BUTTON_ON, cx, |t, _| {
                    let on = !t.session.compare_separate();
                    t.session.set_compare_separate(on);
                })
                .text_xs()
                .tooltip(|_, cx| {
                    cx.new(|_| Tip("Show the compared loop as its own read-only strip under the cells instead of a ghost over them. Nothing is placed and it is not heard".into()))
                        .into()
                }),
            );
        }
        let playhead = (selected.is_some() || s.view() == View::Loop).then(|| s.playhead_beats()).flatten().map(|b| {
            let len = s.strip_length_beats().max(f64::EPSILON);
            ((b % len) / len) as f32
        });
        let strip_h = self.session.loop_strip_height();
        let pitch = drummachine_desktop::layout::STRIP_ROW_PITCH;
        let rows_content_h = (s.pad_count() as f32 * pitch - 2.0).max(1.0);
        // The cells never get narrower than STEP_MIN_PX: a long loop scrolls sideways (the ruler, the clone buttons and the
        // playhead move with it) while the pad names stay put and scroll only up and down with the rows.
        let grid_min_w = steps as f32 * (STEP_MIN_PX + 1.0) + (steps / per_bar.max(1)) as f32 * 3.0;
        let offset = self.loop_rows_scroll.offset();
        let (sx, sy) = (f32::from(offset.x), f32::from(offset.y));
        let label_w = self.session.loop_label_width();
        let mut labels = div().absolute().top(px(sy)).left_0().w(px(label_w)).h(px(rows_content_h)).flex().flex_col().gap(px(2.0));
        let mut rows = div().id("loop-rows-list").flex().flex_col().gap(px(2.0)).w_full().min_w(px(grid_min_w)).h(px(rows_content_h)).flex_none();
        for i in 0..s.pad_count() {
            let mut cells = div().flex().flex_row().flex_1().gap(px(1.0));
            for step in 0..steps {
                let on = s.strip_is_on(i, step);
                let ghosted = ghost && s.compare_lit(i, step, loop_.subdivision);
                let beat = step / per_beat;
                let picked =
                    selected.is_none() && (s.bar_in_section(u16::try_from(step / per_bar.max(1)).unwrap_or(u16::MAX)) || s.step_in_section(step));
                cells = cells.child(
                    div()
                        .id(("step", i * 4096 + step as usize))
                        .flex_1()
                        .min_w(px(3.0))
                        .h(px(14.0))
                        .rounded_sm()
                        .when(step > 0 && step % per_bar == 0, |d| d.ml(px(3.0)))
                        .relative()
                        .bg(rgb(if on {
                            STEP_ON
                        } else if ghosted {
                            GHOST_BG
                        } else if picked {
                            if beat % 2 == 1 { SECTION_BG_ALT } else { SECTION_BG }
                        } else if beat % 2 == 1 {
                            STEP_OFF_ALT
                        } else {
                            STEP_OFF
                        }))
                        .border_l_1()
                        .border_color(rgb(if step % per_beat == 0 { RULE } else { STEP_OFF }))
                        .cursor(CursorStyle::PointingHand)
                        .when(ghosted, |d| d.child(div().absolute().left_0().right_0().bottom_0().h(px(4.0)).rounded_sm().bg(rgb(GHOST_MARK))))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.session.click_strip(i, step);
                                cx.notify();
                            }),
                        ),
                );
            }
            labels = labels.child(div().h(px(pitch - 2.0)).flex_none().child(self.label_column(i, s.pad_label(i).to_string(), cx)));
            rows = rows.child(div().h(px(pitch - 2.0)).flex_none().flex().flex_row().items_center().child(cells));
        }
        // Pieces over the cells (ruler, clone buttons, playhead) are as wide as the cells and slide with the rows' sideways scroll.
        let slide = move |child: AnyElement| div().relative().left(px(sx)).w_full().min_w(px(grid_min_w)).child(child);
        let body = div().relative().flex().flex_col();
        // In the window's natural layout the rows give way (down to 48 px, still scrolling) when the window is too short for them.
        let body = if fill.is_some() { body.flex_1() } else { body.flex_initial().min_h_0() };
        let mut body = body.child(div().flex().flex_row().gap_2().child(self.label_spacer()).child(
            div().flex_1().min_w_0().overflow_hidden().child(slide(self.seekable_ruler(SeekLane::Loop, self.ruler(beats), cx).into_any_element())),
        ));
        if selected.is_none() {
            let whole_bars = loop_.whole_bars().map(u32::from);
            body =
                body.child(div().flex().flex_row().gap_2().mt(px(2.0)).child(self.label_spacer()).child(
                    div().flex_1().min_w_0().overflow_hidden().child(slide(self.header_row(steps, per_beat, whole_bars, cx).into_any_element())),
                ));
        }
        let section_row = self.section_row(cx);
        let rows_h = match fill {
            Some(h) => (h - 96.0 - if section_row.is_some() { 26.0 } else { 0.0 }).max(48.0),
            None => strip_h,
        };
        // A wheel over the names scrolls the rows too.
        let names = div()
            .id("loop-labels")
            .relative()
            .w(px(label_w))
            .flex_none()
            .h_full()
            .overflow_hidden()
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, window, cx| {
                let d = ev.delta.pixel_delta(window.line_height());
                let h = &this.loop_rows_scroll;
                let max = f32::from(h.max_offset().y);
                let mut off = h.offset();
                let y = (f32::from(off.y) + f32::from(d.y)).clamp(-max, 0.0);
                if y != f32::from(off.y) {
                    off.y = px(y);
                    h.set_offset(off);
                    cx.notify();
                }
            }))
            .child(labels);
        let rows_box = div()
            .id("loop-rows")
            .w_full()
            .h(px(rows_h))
            .flex_shrink(1.0)
            .min_h(px(48.0))
            .flex()
            .flex_row()
            .gap_2()
            .child(names)
            .child(div().flex_1().min_w_0().h_full().child(self.scroll_xy("loop-rows-scroll", scroll::ScrollPane::LoopRows, cx, rows)));
        body = body.child(rows_box);
        if let Some(f) = playhead {
            // The playhead line sits over the cells, to the right of the label column, and slides with them.
            body = body.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(label_w + 8.0))
                    .right_0()
                    .overflow_hidden()
                    .child(slide(self.playhead_at_frac(f, SeekLane::Loop, cx).into_any_element()).h_full()),
            );
        }
        let mut strip = div().flex().flex_col().mx_3().p_2().rounded_md().bg(rgb(PANEL));
        strip = if let Some(h) = fill {
            strip.h(px(h)).max_h(px(h)).w_full().flex_none().overflow_hidden()
        } else {
            strip.flex_initial().overflow_hidden().min_h(px(150.0))
        };
        let compare_strip = (!ghost && compare_name.is_some()).then(|| self.compare_strip(label_w, sx, grid_min_w));
        strip
            .child(steps_row)
            .children(self.loop_backing_row(cx))
            .children(section_row)
            .child(body)
            .children(compare_strip)
            .child(self.strip_handle(cx))
    }

    /// The compared loop as a strip of its own under the cells: read-only (no clicks), its own steps per bar, lined up in time with
    /// the cells above (it repeats while the strip is longer, and is cut where shorter). Only the pads it has hits on get a row.
    fn compare_strip(&self, label_w: f32, sx: f32, grid_min_w: f32) -> Div {
        let s = &self.session;
        let name = s.compare_target().map(|c| c.name.clone()).unwrap_or_default();
        let (cells, sub) = s.compare_cells().unwrap_or((0, 1));
        let per_bar = (u32::from(sub) * u32::from(drummachine_core::BEATS_PER_BAR)).max(1);
        let mut labels = div().flex().flex_col().gap(px(2.0));
        let mut rows = div().flex().flex_col().gap(px(2.0)).w_full().min_w(px(grid_min_w));
        for pad in s.compare_pads() {
            labels = labels.child(
                div().h(px(10.0)).flex().items_center().overflow_hidden().text_size(px(9.0)).text_color(rgb(DIM)).child(s.pad_label(pad).to_string()),
            );
            let mut row = div().flex().flex_row().flex_1().gap(px(1.0));
            for step in 0..cells {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w(px(3.0))
                        .h(px(10.0))
                        .rounded_sm()
                        .when(step > 0 && step % per_bar == 0, |d| d.ml(px(3.0)))
                        .bg(rgb(if s.compare_lit(pad, step, sub) { GHOST_MARK } else { STEP_OFF })),
                );
            }
            rows = rows.child(div().h(px(10.0)).flex().flex_row().child(row));
        }
        div()
            .flex()
            .flex_col()
            .flex_none()
            .mt_1()
            .child(div().text_xs().text_color(rgb(GHOST_MARK)).child(format!("Comparing \"{name}\" (reference only: not placed, not heard)")))
            .child(
                div().flex().flex_row().gap_2().mt(px(2.0)).child(div().w(px(label_w)).flex_none().child(labels)).child(
                    div().flex_1().min_w_0().overflow_hidden().child(div().relative().left(px(sx)).w_full().min_w(px(grid_min_w)).child(rows)),
                ),
            )
    }

    /// The header over the loop strip, lined up with the cells under it. Under it, one target a step: a click picks that step and a drag
    /// stretches the pick over the steps it crosses (Shift extends the pick), on the current Steps per bar grid, for a shorter loop
    /// saved to the bank. Over it, on a loop of whole bars, each bar's number, which picks it as a section (Shift+click stretches the
    /// section to it), and a clone button that puts a copy of the bar on the end (Bars grows by one, up to 16; Undo takes it back).
    fn header_row(&self, steps: u32, per_beat: u32, whole_bars: Option<u32>, cx: &mut Context<Self>) -> Div {
        let per_bar = per_beat * u32::from(drummachine_core::BEATS_PER_BAR);
        // the step targets: laid out like a row of cells (the same bar spacing) but with no gap between them, so every pixel picks a
        // step; without the cells' 1 px gaps a target drifts from its cell by under a pixel over the whole strip
        let mut under = div().absolute().top_0().bottom_0().left_0().right_0().flex().flex_row();
        for step in 0..steps {
            let lit = self.session.step_in_section(step);
            under = under.child(
                div()
                    .id(("pick-step", step as usize))
                    .flex_1()
                    .min_w(px(3.0))
                    .h_full()
                    .rounded_sm()
                    .when(step > 0 && step % per_bar == 0, |d| d.ml(px(3.0)))
                    .when(lit, |d| d.bg(rgb(SECTION_BG_ALT)))
                    .when(!lit && step % per_bar != 0 && step % per_beat == 0, |d| d.border_l_1().border_color(rgb(STEP_OFF)))
                    .cursor(CursorStyle::Crosshair)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            let anchor = match (ev.modifiers.shift, this.session.step_section()) {
                                (true, Some((start, _))) => start,
                                _ => step,
                            };
                            this.step_drag = Some((anchor, step));
                            this.session.pick_steps(anchor, step);
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                        if ev.pressed_button != Some(MouseButton::Left) {
                            return;
                        }
                        if let Some((anchor, last)) = this.step_drag
                            && last != step
                        {
                            this.step_drag = Some((anchor, step));
                            this.session.pick_steps(anchor, step);
                            cx.notify();
                        }
                    })),
            );
        }
        let mut row = div().relative().flex().flex_row().flex_1().h(px(16.0)).child(under);
        let Some(bars) = whole_bars else { return row };
        let full = bars >= u32::from(drummachine_core::Loop::MAX_BARS);
        for bar in 0..bars {
            let tip: SharedString = if full {
                format!("Clone bar {}: the loop is at its 16 bars", bar + 1).into()
            } else {
                format!("Clone bar {}: a copy goes on the end as bar {}, and Bars grows by one (Undo takes it back)", bar + 1, bars + 1).into()
            };
            let picked = self.session.bar_in_section(bar as u16);
            let pick_tip: SharedString = format!(
                "Bar {}: click to pick it, Shift+click to stretch the picked section to it. Picked bars can be moved, saved to the bank or deleted. Drag over the header to pick steps for a shorter loop",
                bar + 1
            )
            .into();
            row = row.child(
                div()
                    .flex_1()
                    .h(px(16.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(2.0))
                    .when(bar > 0, |d| d.ml(px(3.0)))
                    .child(
                        div()
                            .id(("pick-bar", bar as usize))
                            .min_w(px(18.0))
                            .px(px(3.0))
                            .h(px(14.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .text_size(px(10.0))
                            .bg(rgb(if picked { BUTTON_ON } else { BUTTON }))
                            .text_color(rgb(if picked { theme::text_on(BUTTON_ON) } else { DIM }))
                            .cursor(CursorStyle::PointingHand)
                            .child((bar + 1).to_string())
                            .tooltip(move |_, cx| cx.new(|_| Tip(pick_tip.clone())).into())
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.session.pick_bar(bar as u16, ev.modifiers.shift);
                                    cx.notify();
                                }),
                            ),
                    )
                    .child(
                        div()
                            .id(("clone-bar", bar as usize))
                            .w(px(18.0))
                            .h(px(14.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .text_xs()
                            .bg(rgb(BUTTON))
                            .text_color(rgb(if full { DIM } else { TEXT }))
                            .cursor(if full { CursorStyle::Arrow } else { CursorStyle::PointingHand })
                            .child("\u{29C9}")
                            .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into())
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                                    cx.stop_propagation();
                                    let r = this.session.clone_bar(bar as u16);
                                    this.session.note(r);
                                    cx.notify();
                                }),
                            ),
                    ),
            );
        }
        row
    }

    /// What can be done with the picked section of bars, under the strip's controls: move it a bar earlier or later, save it to the
    /// bank as a loop of its own, delete it, or let go of it. None when no bars are picked.
    fn section_row(&self, cx: &mut Context<Self>) -> Option<Div> {
        if let Some(text) = self.session.step_section_text() {
            return Some(self.step_section_row(text, cx));
        }
        let Some((start, count)) = self.session.bar_section() else {
            // Nothing picked: a hint in the same place, so the strip does not jump when a pick starts (a drag over the header
            // would otherwise slide away from under the pointer). Whenever the strip shows the step loop.
            if self.session.selected_pass().is_some() {
                return None;
            }
            let hint = if self.session.project().loop_.whole_bars().is_some() {
                "Click a bar number to pick bars (Shift+click stretches), or drag over the header to pick steps for a shorter loop"
            } else {
                "Drag over the header to pick steps for a shorter loop (bar edits need whole bars: set Bars)"
            };
            return Some(div().flex().flex_row().items_center().h(px(22.0)).mt_1().child(div().text_xs().text_color(rgb(DIM)).child(hint)));
        };
        let bars = self.session.bars();
        let text = if count == 1 { format!("Bar {} picked", start + 1) } else { format!("Bars {}\u{2013}{} picked", start + 1, start + count) };
        let tip = |t: &'static str| move |_: &mut Window, cx: &mut App| cx.new(|_| Tip(t.into())).into();
        Some(
            div()
                .flex()
                .flex_row()
                .items_center()
                .h(px(22.0))
                .gap_1()
                .mt_1()
                .child(div().text_xs().text_color(rgb(BUTTON_ON)).child(text))
                .child(div().w(px(8.0)))
                .child(
                    self.button("section-earlier", "\u{25C0} Earlier", false, BUTTON_ON, cx, |t, _| {
                        let r = t.session.move_bar_section(-1);
                        t.session.note(r);
                    })
                    .text_xs()
                    .when(start == 0, |d| d.text_color(rgb(DIM)))
                    .tooltip(tip("Move the picked bars one bar earlier (Undo takes it back)")),
                )
                .child(
                    self.button("section-later", "Later \u{25B6}", false, BUTTON_ON, cx, |t, _| {
                        let r = t.session.move_bar_section(1);
                        t.session.note(r);
                    })
                    .text_xs()
                    .when(start + count >= bars, |d| d.text_color(rgb(DIM)))
                    .tooltip(tip("Move the picked bars one bar later (Undo takes it back)")),
                )
                .child(
                    self.button("section-save", "Save to bank", false, BUTTON_ON, cx, |t, _| {
                        let r = t.session.save_bar_section("");
                        t.session.note(r);
                    })
                    .text_xs()
                    .tooltip(tip("Save the picked bars to the loop bank as a loop of their own; the strip stays as it is")),
                )
                .child(
                    self.button("section-delete", "Delete", false, BUTTON_ON, cx, |t, _| {
                        let r = t.session.delete_bar_section();
                        t.session.note(r);
                    })
                    .text_xs()
                    .when(count >= bars, |d| d.text_color(rgb(DIM)))
                    .tooltip(tip("Delete the picked bars: the bars after them move up and the loop gets shorter (Undo brings them back)")),
                )
                .child(
                    self.button("section-clear", "\u{00D7}", false, BUTTON_ON, cx, |t, _| t.session.clear_bar_section())
                        .text_xs()
                        .tooltip(tip("Let go of the picked bars")),
                ),
        )
    }

    /// What can be done with steps picked over the bar header: save them to the bank as a shorter loop, or let go.
    fn step_section_row(&self, text: String, cx: &mut Context<Self>) -> Div {
        let text = format!("{text} picked");
        let tip = |t: &'static str| move |_: &mut Window, cx: &mut App| cx.new(|_| Tip(t.into())).into();
        div()
            .flex()
            .flex_row()
            .items_center()
            .h(px(22.0))
            .gap_1()
            .mt_1()
            .child(div().text_xs().text_color(rgb(BUTTON_ON)).child(text))
            .child(div().w(px(8.0)))
            .child(
                self.button("steps-save", "Save to bank", false, BUTTON_ON, cx, |t, _| {
                    let r = t.session.save_step_section("");
                    t.session.note(r);
                })
                .text_xs()
                .tooltip(tip("Save the picked steps to the loop bank as a shorter loop of their own, exactly that long; the strip stays as it is")),
            )
            .child(
                self.button("steps-clear", "\u{00D7}", false, BUTTON_ON, cx, |t, _| t.session.clear_bar_section())
                    .text_xs()
                    .tooltip(tip("Let go of the picked steps")),
            )
    }

    /// The tempo: click the number to type one (Enter applies, Escape cancels).
    fn bpm_field(&self, cx: &mut Context<Self>) -> impl IntoElement {
        self.number_field("bpm-field", Field::Tempo, number_text(self.session.bpm()), "BPM", cx)
    }

    /// A value shown as a number that takes a typed one: click it, type, Enter applies, Escape (or a click elsewhere) cancels.
    fn number_field(&self, id: impl Into<gpui::ElementId>, which: Field, value: String, unit: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        self.typed_box(id, which, value, unit, true, cx)
    }

    /// A fixed choice: the button shows the current one and opens the list under it; a click on one picks it, a click elsewhere
    /// closes the list.
    fn dropdown(
        &self,
        id: impl Into<gpui::ElementId>,
        which: Menu,
        current: impl Into<SharedString>,
        options: Vec<(String, bool)>,
        cx: &mut Context<Self>,
        pick: impl Fn(&mut Self, usize) + 'static,
    ) -> Div {
        let open = self.menu == Some(which);
        let current: SharedString = current.into();
        let mut d = div().flex().flex_col().child(self.button(id, format!("{current} ▾"), open, BUTTON_ON, cx, move |t, _| {
            t.session.cancel_typing();
            t.menu = if t.menu == Some(which) { None } else { Some(which) };
        }));
        if open {
            let pick = Rc::new(pick);
            let mut list = div().flex().flex_col().min_w(px(72.0)).p_1().gap(px(2.0)).rounded_md().bg(rgb(BAR_BG)).border_1().border_color(rgb(LINE));
            for (i, (label, on)) in options.into_iter().enumerate() {
                let pick = pick.clone();
                list = list.child(self.button(("menu-item", i), label, on, BUTTON_ON, cx, move |t, cx| {
                    t.menu = None;
                    pick(t, i);
                    if let Some(c) = t.queued.take() {
                        t.run(c, cx);
                    }
                }));
            }
            d = d.child(deferred(anchored().offset(point(px(0.0), px(26.0))).snap_to_window().child(list)).with_priority(1));
        }
        d
    }

    /// A plugin number's slider: click or drag along it. Its stops are the ends and the − and + notches between; a drag is one
    /// change for undo.
    #[allow(clippy::too_many_arguments)]
    fn slider(&self, n: usize, pad: usize, index: usize, name: &'static str, min: f64, max: f64, x: f64, cx: &mut Context<Self>) -> Div {
        let at = if max > min { ((x - min) / (max - min) * (SLIDER_STOPS - 1) as f64).round() as usize } else { 0 };
        let mut track = div().flex().flex_row().items_center().w(px(SLIDER_STOPS as f32 * 5.0)).h(px(16.0)).ml_1();
        for k in 0..SLIDER_STOPS {
            let value = min + (max - min) * k as f64 / (SLIDER_STOPS - 1) as f64;
            let set = move |this: &mut Self| {
                let r = this.session.set_param(pad, index, name, Param::Float(value));
                this.session.note(r);
            };
            track = track.child(
                div()
                    .id(("slide", n * 100 + k))
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .cursor(CursorStyle::PointingHand)
                    .child(div().w_full().h(px(if k == at { 14.0 } else { 6.0 })).bg(rgb(if k <= at { BUTTON_ON } else { BUTTON })))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            set(this);
                            cx.notify();
                        }),
                    )
                    .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                        if ev.pressed_button == Some(MouseButton::Left) {
                            set(this);
                            cx.notify();
                        }
                    })),
            );
        }
        track
    }

    /// A value that takes a typed one; numbers sit to the right (`end`), names to the left.
    fn ask_new_project(&mut self) {
        if self.session.is_dirty() {
            self.confirm = Some(Confirm::New);
        } else {
            let r = self.session.new_project();
            self.session.note(r);
            self.panel = None;
            self.clip_sel = None;
            self.show_arrangement = false;
        }
    }

    fn run_confirm(&mut self, yes: bool, cx: &mut Context<Self>) {
        let Some(kind) = self.confirm.take() else { return };
        if !yes {
            return;
        }
        let r = match kind {
            Confirm::Open => {
                self.pick_project_file(cx);
                return;
            }
            Confirm::OpenFolder => {
                self.pick_project(cx);
                return;
            }
            Confirm::New => {
                self.panel = None;
                self.clip_sel = None;
                self.show_arrangement = false;
                self.session.new_project()
            }
            Confirm::ClearArrangement => self.session.clear_arrangement(),
            Confirm::ClearBank => self.session.clear_bank(),
            Confirm::ClearLoop => self.session.clear_loop_strip(),
        };
        self.session.note(r);
    }

    fn confirm_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let kind = self.confirm?;
        let (title, yes, id) = match kind {
            Confirm::New => ("The project has unsaved changes. Start a new one anyway?", "Start new", "confirm-new"),
            Confirm::Open => ("The project has unsaved changes. Open another anyway?", "Open", "confirm-open"),
            Confirm::OpenFolder => ("The project has unsaved changes. Open another anyway?", "Open folder", "confirm-open-folder"),
            Confirm::ClearArrangement => {
                ("Clear every clip from the arrangement? Undo brings them back.", "Clear arrangement", "confirm-clear-arrangement")
            }
            Confirm::ClearLoop => (
                "Clear the loop's steps and recorded hits? Pads, sounds and length stay; the bank is untouched. Undo brings them back.",
                "Clear loop",
                "confirm-clear-loop",
            ),
            Confirm::ClearBank => (
                "Clear the loop bank? This also clears the arrangement (every saved loop and every clip). Undo brings them back.",
                "Clear bank",
                "confirm-clear-bank",
            ),
        };
        Some(
            div()
                .id("confirm-bar")
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .mx_3()
                .p_2()
                .rounded_md()
                .bg(rgb(WARN_BG))
                .child(div().flex_1().text_sm().text_color(rgb(TEXT)).child(title.to_string()))
                .child(self.button("confirm-cancel", "Cancel", false, BUTTON_ON, cx, |t, cx| t.run_confirm(false, cx)))
                .child(self.button(id, yes, false, BUTTON_ON, cx, |t, cx| t.run_confirm(true, cx))),
        )
    }

    /// The tempo found in the WAV that was just imported: what it is and where it came from, with the value typed in place (Enter
    /// sets the song's tempo), a button that puts the old tempo back or applies the found one, and a close button. Green when the
    /// song has the tempo, yellow when it is only offered.
    fn tempo_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let notice = self.session.tempo_notice()?.clone();
        let applied = self.session.tempo_notice_applied();
        let (lead, bg) = if applied {
            (format!("Tempo set from {}", notice.file), theme::OK_SURFACE)
        } else if self.session.bpm() == notice.previous {
            (format!("{} sounds like", notice.file), WARN_BG)
        } else {
            (format!("{} sounds like (the tempo is {} BPM)", notice.file, number_text(self.session.bpm())), WARN_BG)
        };
        let sure = format!("{:.0}% sure", notice.confidence * 100.0);
        let mut field = self.number_field("tempo-notice-field", Field::NoticeTempo, number_text(notice.bpm), "BPM", cx);
        if self.session.typed(Field::NoticeTempo).is_none() {
            field = field.border_1().border_color(rgb(RULE)).bg(rgb(FIELD));
        }
        let mut bar = div()
            .id("tempo-bar")
            .flex_none()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .mx_3()
            .p_2()
            .rounded_md()
            .bg(rgb(bg))
            .child(div().text_sm().text_color(rgb(TEXT)).child(lead))
            .child(field)
            .child(div().flex_1().text_sm().text_color(rgb(DIM)).child(if applied { sure } else { format!("{sure}, not applied") }));
        if applied && notice.previous != notice.bpm {
            let label = format!("Back to {} BPM", number_text(notice.previous));
            bar = bar.child(self.button("tempo-revert", label, false, BUTTON_ON, cx, |t, _| {
                let r = t.session.revert_notice_tempo();
                t.session.note(r);
            }));
        } else if !applied {
            let label = format!("Use {} BPM", number_text(notice.bpm));
            bar = bar.child(self.button("tempo-use", label, true, BUTTON_ON, cx, move |t, _| {
                let r = t.session.use_notice_tempo(notice.bpm);
                t.session.note(r);
            }));
        }
        Some(bar.child(self.button("tempo-close", "\u{2715}", false, BUTTON_ON, cx, |t, _| t.session.dismiss_tempo_notice())))
    }

    /// A truncated name with a tooltip of the full text. Clicking it types in a wide pop-up (Enter saves, Escape cancels).
    fn name_field(&self, id: impl Into<gpui::ElementId>, which: Field, value: String, cx: &mut Context<Self>) -> Div {
        let full: SharedString = value.clone().into();
        let editing = self.session.typed(which);
        let mut field = self.typed_box(id, which, value, "", false, cx).flex_1().min_w_0();
        field = field.tooltip(move |_, cx| cx.new(|_| Tip(full.clone())).into());
        if let Some(text) = editing {
            let popup = div()
                .id("name-popup")
                .w(px(280.0))
                .px_2()
                .py_1()
                .rounded_md()
                .bg(rgb(FIELD))
                .border_1()
                .border_color(rgb(PLAYHEAD))
                .text_sm()
                .text_color(rgb(TEXT))
                .child(format!("{text}\u{258f}"))
                .on_mouse_down(MouseButton::Left, cx.listener(|_, _: &MouseDownEvent, _, cx| cx.stop_propagation()));
            field = field.child(deferred(anchored().offset(point(px(0.0), px(0.0))).snap_to_window().child(popup)).with_priority(2));
        }
        div().relative().flex_1().min_w_0().child(field)
    }

    fn arrangement_handle(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("arrangement-resize")
            .flex_none()
            .h(px(10.0))
            .mt_1()
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::ResizeUpDown)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if ev.click_count >= 2 {
                        this.session.reset_arrangement_height();
                        this.arrangement_drag = None;
                    } else {
                        this.arrangement_drag = Some((f32::from(ev.position.y), this.session.arrangement_height()));
                    }
                    cx.notify();
                }),
            )
            .child(div().w(px(48.0)).h(px(3.0)).rounded_full().bg(rgb(RULE)))
    }

    fn label_column(&self, i: usize, label: String, cx: &mut Context<Self>) -> Div {
        let w = self.session.loop_label_width();
        let tip: SharedString = label.clone().into();
        div()
            .relative()
            .w(px(w))
            .flex_none()
            .h_full()
            .flex()
            .items_center()
            .child(
                div()
                    .id(("loop-pad-label", i))
                    .flex_1()
                    .min_w_0()
                    .pr(px(6.0))
                    .text_xs()
                    .text_color(rgb(DIM))
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(label)
                    .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into()),
            )
            .child(div().id("label-resize").absolute().top_0().bottom_0().right_0().w(px(6.0)).cursor(CursorStyle::ResizeLeftRight).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if ev.click_count >= 2 {
                        this.session.reset_loop_label_width();
                        this.label_drag = None;
                    } else {
                        this.label_drag = Some((f32::from(ev.position.x), this.session.loop_label_width()));
                    }
                    cx.notify();
                }),
            ))
    }

    fn label_spacer(&self) -> Div {
        div().w(px(self.session.loop_label_width())).flex_none()
    }

    fn typed_box(
        &self,
        id: impl Into<gpui::ElementId>,
        which: Field,
        value: String,
        unit: &'static str,
        end: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let editing = self.session.typed(which);
        let label: AnyElement = match editing {
            Some(text) => self.field_text(text, cx),
            None => value.into_any_element(),
        };
        let mut field = div()
            .id(id)
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .px_2()
            .rounded_md()
            .cursor(CursorStyle::IBeam)
            .text_color(rgb(TEXT))
            .child(if end {
                div().min_w(px(34.0)).flex().justify_end().child(label)
            } else {
                div().min_w_0().whitespace_nowrap().text_ellipsis().child(label)
            })
            .child(div().text_color(rgb(DIM)).child(unit))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    if this.session.typed(which).is_some() {
                        let at = this.field_index_at(ev.position.x, window);
                        this.session.set_typing_caret(at, ev.modifiers.shift);
                    } else {
                        this.session.begin_typing(which);
                    }
                    cx.notify();
                }),
            );
        if editing.is_some() {
            field = field.bg(rgb(FIELD)).border_1().border_color(rgb(PLAYHEAD));
        }
        field
    }

    /// The grip under the loop strip rows: drag it to change their height, double click to show every pad row again.
    fn strip_handle(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("loop-resize")
            .flex_none()
            .h(px(10.0))
            .mt_1()
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::ResizeUpDown)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if ev.click_count >= 2 {
                        this.session.reset_loop_strip_height();
                        this.strip_drag = None;
                    } else {
                        this.strip_drag = Some((f32::from(ev.position.y), this.session.loop_strip_height()));
                    }
                    cx.notify();
                }),
            )
            .child(div().w(px(48.0)).h(px(3.0)).rounded_full().bg(rgb(RULE)))
    }

    fn timeline(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let s = &self.session;
        let blocks = s.timeline_blocks();
        let end =
            blocks.iter().map(|b| b.start + b.beats).fold(s.project().loop_.length as f64 / f64::from(drummachine_core::TICKS_PER_BEAT), f64::max);
        let total = end.ceil().max(1.0);
        let selected = s.selected_pass();
        let playhead = (selected.is_none() && s.view() == View::Song).then(|| s.playhead_beats()).flatten().map(|b| (b / total) as f32);
        let mut lane = div().relative().h(px(34.0)).w_full().rounded_sm().bg(rgb(STEP_OFF));
        for (n, b) in blocks.iter().enumerate() {
            let id = b.id;
            let picked = selected == Some(id);
            lane = lane.child(
                div()
                    .id(("pass", n))
                    .absolute()
                    .top(px(2.0))
                    .bottom(px(2.0))
                    .left(relative((b.start / total) as f32))
                    .w(relative((b.beats / total) as f32))
                    .rounded_sm()
                    .border_2()
                    .border_color(rgb(if picked { PLAYHEAD } else { BG }))
                    .bg(rgb(if b.muted { MUTED } else { CLIP }))
                    .opacity(if b.muted { 0.6 } else { 1.0 })
                    .overflow_hidden()
                    .px_1()
                    .text_xs()
                    .text_color(rgb(TEXT))
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.menu = None;
                            this.session.select_pass(Some(id));
                            cx.notify();
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            // a right click selects the pass and opens its menu
                            cx.stop_propagation();
                            if this.session.selected_pass() != Some(id) {
                                this.session.select_pass(Some(id));
                            }
                            this.menu = (this.session.selected_pass() == Some(id)).then_some(Menu::Pass);
                            cx.notify();
                        }),
                    )
                    .child(format!("Pass {}{} · {} hits", n + 1, if b.muted { " (muted)" } else { "" }, b.hits)),
            );
        }
        if let Some(f) = playhead {
            lane = lane.child(self.playhead_at_frac(f, SeekLane::Song, cx));
        }
        let hint = if blocks.is_empty() {
            "arm Record (Ctrl+R) and play to record a pass"
        } else {
            "click a pass to select it (it plays alone and shows on the loop strip); its menu mutes or removes it"
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .mx_3()
            .p_2()
            .rounded_md()
            .bg(rgb(PANEL))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(self.lane_tabs(cx))
                    .child(self.pass_bar(cx).unwrap_or_else(|| div().text_xs().text_color(rgb(DIM)).child(hint)))
                    .child(div().flex_1())
                    .child(self.zoom_buttons(true, cx))
                    .child(self.loop_controls(cx)),
            )
            .child({
                let body = div()
                    .flex()
                    .flex_col()
                    .w(relative(s.lane_zoom(true)))
                    .child(self.loop_bar(SeekLane::Song, total.ceil().max(1.0), cx))
                    .child(self.seekable_ruler(SeekLane::Song, self.ruler(total as u32), cx))
                    .child(lane);
                let pane = self.scroll_x("timeline-scroll", scroll::ScrollPane::Timeline, cx, body);
                self.zoom_wheel(true, pane, cx)
            })
    }

    /// Under the timeline while a pass is selected: what is selected, its menu (mute or unmute, remove) and Deselect.
    fn pass_bar(&self, cx: &mut Context<Self>) -> Option<Div> {
        let s = &self.session;
        let id = s.selected_pass()?;
        let n = s.pass_number(id)?;
        let muted = s.project().pass(id).is_some_and(|p| p.muted);
        let options = vec![(if muted { "Unmute" } else { "Mute" }.to_string(), false), ("Remove".to_string(), false)];
        let menu = self.dropdown("pass-menu", Menu::Pass, format!("Pass {n}"), options, cx, move |t, i| match i {
            0 => {
                t.session.toggle_pass_muted(id);
            }
            _ => {
                t.session.delete_pass(id);
            }
        });
        Some(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .text_xs()
                .child(menu)
                .child(div().text_color(rgb(DIM)).child(if muted { "selected: plays alone (muted in the song)" } else { "selected: plays alone" }))
                .child(self.button("pass-deselect", "Deselect", false, BUTTON_ON, cx, |t, _| {
                    t.session.select_pass(None);
                })),
        )
    }

    fn conflict_bar(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let c = self.session.conflict()?;
        Some(
            div()
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .mx_3()
                .p_2()
                .rounded_md()
                .bg(rgb(WARN_BG))
                .child(div().text_sm().text_color(rgb(TEXT)).child(format!("{} already plays pad {}.", c.key.to_uppercase(), c.other.0 + 1)))
                .child(self.button("swap", "Swap keys", false, BUTTON_ON, cx, |t, _| t.session.resolve_conflict(true)))
                .child(self.button("take", "Take the key", false, BUTTON_ON, cx, |t, _| t.session.resolve_conflict(false)))
                .child(self.button("cancel-learn", "Cancel", false, BUTTON_ON, cx, |t, _| t.session.cancel_learn()))
                .into_any_element(),
        )
    }
}

impl Focusable for DrumMachine {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for DrumMachine {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // As wide as its columns, so the pane knows how far it scrolls sideways.
        let n = self.session.pad_count() as f32;
        let mut columns = div().id("columns-row").flex().flex_row().gap_2().min_w(px(n * COLUMN + (n - 1.0).max(0.0) * 8.0));
        for i in 0..self.session.pad_count() {
            columns = columns.child(self.column(i, cx));
        }
        if self.session.pad_count() == 0 {
            columns = columns.child(
                div()
                    .id("empty-kit")
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(PANEL))
                    .child(div().text_sm().text_color(rgb(DIM)).child("No pads. Add a blank pad, a WAV, or a stock sound."))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(self.button("empty-add-pad", "+ Pad", false, BUTTON_ON, cx, |t, _| {
                                let r = t.session.add_pad(None);
                                t.session.note(r);
                            }))
                            .child(self.button("empty-add-wav", "+ Pad from WAV", false, BUTTON_ON, cx, |t, cx| t.add_pad_from_wav(cx)))
                            .child(self.dropdown(
                                "empty-add-stock",
                                Menu::Stock,
                                "+ Stock",
                                drummachine_core::starter::stock_names().iter().map(|n| ((*n).to_string(), false)).collect(),
                                cx,
                                |t, i| {
                                    let r = t.session.add_stock_pad(drummachine_core::starter::stock_names()[i]);
                                    t.session.note(r);
                                },
                            )),
                    ),
            );
        }
        let stretching = self.session.stretching();
        let message = match (self.session.message(), stretching) {
            (Some(m), 0) => m.to_string(),
            (Some(m), n) => format!("{m}   ·   stretching {n}…"),
            (None, 0) => String::new(),
            (None, n) => format!("stretching {n}…"),
        };
        let mut root = div()
            .id("root")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                let k = &ev.keystroke;
                if this.edit_clipboard(&k.key, &k.modifiers, cx) {
                    cx.notify();
                    return;
                }
                if let Some(command) = this.session.key_down(&k.key, Self::mods(&k.modifiers), ev.is_held) {
                    this.run(command, cx);
                } else if !ev.is_held {
                    this.delete_selected_clip_key(&k.key, &k.modifiers);
                }
                cx.notify();
            }))
            .on_key_up(cx.listener(|this, ev: &KeyUpEvent, _, cx| {
                let k = &ev.keystroke;
                this.session.key_up(&k.key, Self::mods(&k.modifiers));
                cx.notify();
            }))
            .on_modifiers_changed(cx.listener(|this, ev: &ModifiersChangedEvent, _, cx| {
                this.session.modifiers_changed(Self::mods(&ev.modifiers));
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.session.cancel_typing();
                    this.menu = None;
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    this.scroll_drag = None;
                    this.step_drag = None;
                    if this.strip_drag.take().is_some() {
                        this.session.finish_loop_strip_resize();
                    }
                    if this.arrangement_drag.take().is_some() {
                        this.session.finish_arrangement_resize();
                    }
                    if this.label_drag.take().is_some() {
                        this.session.finish_loop_label_resize();
                    }
                    this.playhead_drag = None;
                    this.finish_loop_drag();
                    this.finish_repeat_drag();
                    this.finish_clip_drag();
                    this.finish_bank_drag();
                    this.session.mouse_up();
                    cx.notify();
                }),
            )
            // On the root, not the bar: a fast drag leaves the bar before the first motion event arrives.
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                if this.drag_scroll(ev) {
                    cx.notify();
                    return;
                }
                if let Some((y0, h0)) = this.strip_drag {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.session.set_loop_strip_height(h0 + f32::from(ev.position.y) - y0);
                        cx.notify();
                    } else {
                        this.strip_drag = None;
                        this.session.finish_loop_strip_resize();
                    }
                }
                if let Some((y0, h0)) = this.arrangement_drag {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.session.set_arrangement_height(h0 + f32::from(ev.position.y) - y0);
                        cx.notify();
                    } else {
                        this.arrangement_drag = None;
                        this.session.finish_arrangement_resize();
                    }
                }
                if let Some((x0, w0)) = this.label_drag {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.session.set_loop_label_width(w0 + f32::from(ev.position.x) - x0);
                        cx.notify();
                    } else {
                        this.label_drag = None;
                        this.session.finish_loop_label_resize();
                    }
                }
                if let Some((_, _)) = this.playhead_drag {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.seek_playhead(ev.position.x, ev.modifiers.shift);
                        cx.notify();
                    } else {
                        this.playhead_drag = None;
                    }
                }
                if this.loop_drag.is_some() {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.drag_loop(f32::from(ev.position.x), ev.modifiers.alt);
                    } else {
                        this.finish_loop_drag();
                    }
                    cx.notify();
                }
                if this.repeat_drag.is_some() {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.drag_repeat(f32::from(ev.position.x));
                    } else {
                        this.finish_repeat_drag();
                    }
                    cx.notify();
                }
                if this.bar_pressed && ev.pressed_button == Some(MouseButton::Left) {
                    this.bar_pressed = false;
                    window.start_window_move();
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .gap_2()
            .bg(rgb(BG))
            .child(self.title_bar(cx))
            .child(self.header(cx))
            .children(self.confirm_bar(cx))
            .children(self.tempo_bar(cx))
            .child(if self.show_arrangement { self.arrangement(cx).into_any_element() } else { self.timeline(cx).into_any_element() });
        // The pad columns (the instruments) scroll both ways inside their row: sideways past the window's width, and up and down
        // when a column (a long plugin chain) is taller than the room left; the row keeps its natural height when it fits.
        let pads = self.scroll_xy("pads-scroll", scroll::ScrollPane::Pads, cx, columns);
        let bank = self.bank_panel(cx);
        let pads_row = div().px_3().flex().flex_row().gap_2().min_h_0().overflow_hidden().child(div().flex_1().min_w_0().child(pads)).child(bank);
        let status = div().flex_none().px_3().pb_2().text_sm().text_color(rgb(DIM)).child(if message.is_empty() {
            self.status.to_string()
        } else {
            format!("{message}   ·   {}", self.status)
        });
        // At the default 1100x890 everything fits at its natural height (the drive scripts' coordinates). A shorter window
        // first squeezes the pad columns (down to 140 px) and the loop strip's rows (down to 48 px), both of which scroll; under
        // 700 px the strip keeps a firm 160 px slot and the pads take the rest.
        let compact = f32::from(window.bounds().size.height) < 700.0;
        if compact {
            let mid = div().flex_1().min_h(px(80.0)).min_h_0().overflow_hidden().flex().flex_col().child(pads_row.flex_1());
            // A firm height so the strip cannot be squeezed off the screen; the rows scroll inside it.
            root = root.child(
                div()
                    .id("lower-body")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(mid)
                    .children(self.conflict_bar(cx))
                    .children(self.panel_view(cx))
                    .child(self.loop_strip(cx, Some(160.0))),
            );
        } else {
            root = root
                .child(pads_row.flex_initial().min_h(px(140.0)))
                .children(self.conflict_bar(cx))
                .children(self.panel_view(cx))
                .child(self.loop_strip(cx, None));
        }
        root = root.child(status);
        if !window.is_maximized() {
            for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right, Edge::TopLeft, Edge::TopRight, Edge::BottomLeft, Edge::BottomRight] {
                root = root.child(self.edge(e, cx));
            }
        }
        root
    }
}

impl DrumMachine {
    /// The live session row: Share (host and copy the link), who is here, Let in, Leave.
    fn live_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if self.collab.mode().is_some() {
            return self.collab_strip(cx);
        }
        let status = self.collab.status();
        let mut row = div().flex().flex_row().flex_wrap().items_center().gap_2();
        // Let in comes first so it stays put while the status text changes length
        if self.collab.waiting() > 0 {
            row = row.child(self.button("live-let-in", "Let in", false, BUTTON_ON, cx, |t, _| {
                let n = t.collab.let_in();
                t.session.set_message(format!("Let in {n}"));
            }));
        }
        let following = status.as_deref().is_some_and(|s| s.starts_with("Following") || s.starts_with("Waiting"));
        let (hosting, streaming, listening) = self.collab.audio_state();
        let in_session = status.as_deref().is_some_and(|s| s.starts_with("Following") || s.starts_with("Hosting"));
        if in_session && hosting {
            row = row.child(self.button("live-stream", if streaming { "Streaming" } else { "Stream" }, streaming, REC, cx, |t, _| {
                let r = t.collab.toggle_stream();
                t.session.set_message(r.unwrap_or_else(|e| format!("Could not stream: {e}")));
            }));
        } else if in_session {
            row = row.child(self.button("live-listen", if listening { "Listening" } else { "Listen" }, listening, BUTTON_ON, cx, |t, _| {
                let r = t.collab.toggle_listen();
                t.session.set_message(r.unwrap_or_else(|e| format!("Could not listen: {e}")));
            }));
        }
        if !following {
            row = row.child(self.button("live-share", "Share", status.is_some(), BUTTON_ON, cx, |t, cx| match t.collab.share(&t.session) {
                Ok(link) => {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(link));
                    t.session.set_message("Session link copied; send it to who should listen in");
                }
                Err(e) => t.session.set_message(format!("Could not share: {e}")),
            }));
        }
        row = row.child(div().text_color(rgb(DIM)).text_sm().child(status.clone().unwrap_or_else(|| "Not in a session".into())));
        if self.collab.active() {
            row = row.child(self.button("live-leave", "Leave", false, BUTTON_ON, cx, |t, _| {
                t.collab.leave();
                t.session.set_read_only(None);
                t.session.set_message("Left the session");
            }));
        }
        row
    }
}

impl DrumMachine {
    /// Collab mode's thin strip: who is in the project (you first, with your role), where the answers come from, and Open
    /// in Collab. Roles, links and grants are changed only in the collab app.
    fn collab_strip(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut row = div().flex().flex_row().flex_wrap().items_center().gap_2();
        let Some(mode) = self.collab.mode() else { return row };
        let now = weirdnet_songnotes::live::service::now_ms();
        // the buttons come first so they stay put while the people and the status change
        let edit = self.collab.locked(weirdnet_songnotes::perm::PROJECT_EDIT);
        row = row
            .child(self.button("collab-open", "Open in Collab", false, BUTTON_ON, cx, |t, cx| t.open_collab(weirdnet_songnotes::Panel::Collab, cx)));
        if edit.is_some() {
            row = row.child(
                self.button("collab-why", "Why read only?", false, BUTTON_ON, cx, |t, cx| t.open_collab(weirdnet_songnotes::Panel::Settings, cx)),
            );
        }
        for (i, p) in mode.strip().into_iter().enumerate().take(8) {
            let name = if p.me { "you".to_string() } else { drummachine_live::collab::short_name(&p.user) };
            let apps = if p.apps.is_empty() { String::new() } else { format!(" · {}", p.apps.join(", ")) };
            row = row.child(
                div()
                    .id(("strip-p", i))
                    .px_2()
                    .py(px(2.0))
                    .rounded_sm()
                    .bg(rgb(if p.me { BUTTON_ON } else { BUTTON }))
                    .text_sm()
                    .text_color(rgb(TEXT))
                    .child(format!("{name} ({}){apps}", p.role)),
            );
        }
        row = row.child(div().text_sm().text_color(rgb(DIM)).child(mode.status_line(now)));
        if self.collab.ducked() {
            row = row.child(div().id("ducked").text_sm().text_color(rgb(DIM)).child("talkback: music ducked"));
        }
        row
    }

    fn open_collab(&mut self, panel: weirdnet_songnotes::Panel, cx: &mut Context<Self>) {
        use drummachine_live::collab::Opened;
        match self.collab.open_in_collab(panel) {
            Some(Opened::Asked) => self.session.set_message("Opened in the collab app"),
            Some(Opened::Launched) => self.session.set_message("Starting the collab app"),
            Some(Opened::Copy(link)) => {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(link));
                self.session.set_message("The collab app is not installed; its link is copied");
            }
            None => {}
        }
    }

    /// Record-along: your dry stream, your last loop as a take, and each person's take or live playing on your loop.
    fn along_row(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = div().flex().flex_row().flex_wrap().items_center().gap_2();
        if !self.collab.active() {
            return row;
        }
        let dry = self.collab.dry_state();
        row = row.child(self.button("along-dry", if dry { "Dry out on" } else { "Dry out" }, dry, REC, cx, |t, _| {
            let r = t.collab.toggle_dry();
            t.session.set_message(r.unwrap_or_else(|e| format!("Could not stream: {e}")));
        }));
        row = row.child(self.button("along-take", "Share take", false, BUTTON_ON, cx, |t, _| {
            let r = t.collab.share_take();
            t.session.set_message(r.unwrap_or_else(|e| format!("Could not share the take: {e}")));
        }));
        for (i, (user, take, live)) in self.collab.others().into_iter().enumerate() {
            let id = user.to_string();
            let short = id[id.len().saturating_sub(6)..].to_string();
            let u = user.clone();
            row = row.child(self.button(("along-p-take", i), format!("Take …{short}"), take.is_some(), BUTTON_ON, cx, move |t, _| {
                let r = t.collab.toggle_along(&u, true);
                t.session.set_message(r.unwrap_or_else(|e| format!("Could not play the take: {e}")));
            }));
            let u = user.clone();
            row = row.child(self.button(("along-p-live", i), format!("Live …{short}"), live.is_some(), BUTTON_ON, cx, move |t, _| {
                let r = t.collab.toggle_along(&u, false);
                t.session.set_message(r.unwrap_or_else(|e| format!("Could not play along: {e}")));
            }));
        }
        row
    }
}

/// A small tooltip: one line of text on the bar colour.
struct Tip(SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().px_2().py_1().rounded_md().bg(rgb(BAR_BG)).border_1().border_color(rgb(LINE)).text_xs().text_color(rgb(TEXT)).child(self.0.clone())
    }
}

/// The small version text by the title, with the About tooltip (see `version`).
fn version_label() -> impl IntoElement {
    div()
        .id("version")
        .flex_none()
        .pl(px(8.0))
        .pr(px(12.0))
        .text_xs()
        .text_color(rgb(DIM))
        .child(drummachine_desktop::version::LABEL)
        .tooltip(|_, cx| cx.new(|_| Tip(format!("About: SongNotes drum machine {}", drummachine_desktop::version::ABOUT).into())).into())
}
