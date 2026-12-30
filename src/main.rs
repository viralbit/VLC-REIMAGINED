#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod mpv;
mod winui;

use eframe::egui::{self, Align, Color32, Layout, RichText};
use mpv::Mpv;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::path::Path;
use std::time::{Duration, Instant};
use winui::VideoSurface;

const MEDIA_EXT: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "m4v", "mpg", "mpeg", "ts", "m2ts", "3gp",
    "ogv", "mp3", "flac", "wav", "aac", "ogg", "opus", "m4a", "wma",
];
const SPEEDS: [f64; 8] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0];

enum Act {
    OpenFiles,
    AddFiles,
    OpenFolder,
    OpenUrl,
    AddSub,
    Quit,
    PlayPause,
    Stop,
    Next,
    Prev,
    SeekRel(f64),
    SeekAbs(f64),
    Speed(f64),
    ToggleLoop,
    Mute,
    Volume(f64),
    Aspect(&'static str),
    Fullscreen,
    Shot,
    CycleAudio,
    CycleSub,
    ToggleTop,
    TogglePlaylist,
    Detach,
    PlayIndex(usize),
}

struct App {
    mpv: Option<Mpv>,
    surface: Option<VideoSurface>,
    embedded: bool,
    error: Option<String>,

    playlist: Vec<String>,
    show_playlist: bool,

    // state polled from mpv
    loaded: bool,
    paused: bool,
    muted: bool,
    time_pos: f64,
    duration: f64,
    volume: f64,
    speed: f64,
    playlist_pos: i64,
    title: String,
    last_title: String,

    hold_until: Instant,
    loop_file: bool,
    fullscreen: bool,
    on_top: bool,
    url_dialog: bool,
    url_text: String,
}

fn fmt_time(s: f64) -> String {
    let t = s.max(0.0) as u64;
    let (h, m, sec) = (t / 3600, (t % 3600) / 60, t % 60);
    if h > 0 {
        format!("{h}:{m:02}:{sec:02}")
    } else {
        format!("{m:02}:{sec:02}")
    }
}

fn mi(ui: &mut egui::Ui, acts: &mut Vec<Act>, label: &str, act: Act) {
    if ui.button(label).clicked() {
        acts.push(act);
        ui.close_menu();
    }
}

impl App {
    fn new(parent: isize) -> Self {
        let mut app = App {
            mpv: None,
            surface: if parent != 0 {
                VideoSurface::new(parent)
            } else {
                None
            },
            embedded: false,
            error: None,
            playlist: vec![],
            show_playlist: false,
            loaded: false,
            paused: false,
            muted: false,
            time_pos: 0.0,
            duration: 0.0,
            volume: 100.0,
            speed: 1.0,
            playlist_pos: -1,
            title: String::new(),
            last_title: String::new(),
            hold_until: Instant::now(),
            loop_file: false,
            fullscreen: false,
            on_top: false,
            url_dialog: false,
            url_text: String::new(),
        };
        app.start_mpv(app.surface.is_some());

        // "Open with" / default-app support: files passed on the command line.
        let args: Vec<String> = std::env::args().skip(1).collect();
        if !args.is_empty() {
            app.open(args, true);
        }
        app
    }

    fn start_mpv(&mut self, embed: bool) {
        self.mpv = None;
        let wid = if embed {
            self.surface.as_ref().map(|s| s.hwnd)
        } else {
            None
        };
        self.embedded = wid.is_some();
        match Mpv::new(wid) {
            Ok(m) => {
                self.mpv = Some(m);
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn open(&mut self, paths: Vec<String>, replace: bool) {
        if paths.is_empty() {
            return;
        }
        let Some(m) = self.mpv.as_ref() else { return };
        if replace {
            self.playlist.clear();
        }
        for (i, p) in paths.iter().enumerate() {
            let flag = if replace && i == 0 {
                "replace"
            } else if replace {
                "append"
            } else {
                "append-play"
            };
            m.command(&["loadfile", p, flag]);
            self.playlist.push(p.clone());
        }
    }

    fn poll(&mut self) {
        let Some(m) = self.mpv.as_ref() else {
            self.loaded = false;
            return;
        };
        self.loaded = m.get("path").is_some();
        self.paused = m.get_bool("pause");
        self.muted = m.get_bool("mute");
        self.duration = m.get_f64("duration").unwrap_or(0.0);
        if Instant::now() >= self.hold_until {
            self.time_pos = m.get_f64("time-pos").unwrap_or(0.0);
        }
        self.volume = m.get_f64("volume").unwrap_or(100.0);
        self.speed = m.get_f64("speed").unwrap_or(1.0);
        self.playlist_pos = m.get_f64("playlist-pos").map(|v| v as i64).unwrap_or(-1);
        self.title = m.get("media-title").unwrap_or_default();
    }

    fn key_acts(&self, ctx: &egui::Context) -> Vec<Act> {
        let mut v = Vec::new();
        if ctx.wants_keyboard_input() {
            return v;
        }
        ctx.input(|i| {
            use egui::Key;
            if i.key_pressed(Key::Space) {
                v.push(Act::PlayPause);
            }
            let big = i.modifiers.shift;
            if i.key_pressed(Key::ArrowLeft) {
                v.push(Act::SeekRel(if big { -30.0 } else { -5.0 }));
            }
            if i.key_pressed(Key::ArrowRight) {
                v.push(Act::SeekRel(if big { 30.0 } else { 5.0 }));
            }
            if i.key_pressed(Key::ArrowUp) {
                v.push(Act::Volume((self.volume + 5.0).min(130.0)));
            }
            if i.key_pressed(Key::ArrowDown) {
                v.push(Act::Volume((self.volume - 5.0).max(0.0)));
            }
            if i.key_pressed(Key::M) {
                v.push(Act::Mute);
            }
            if i.key_pressed(Key::F) || i.key_pressed(Key::F11) {
                v.push(Act::Fullscreen);
            }
            if i.key_pressed(Key::Escape) && self.fullscreen {
                v.push(Act::Fullscreen);
            }
            if i.key_pressed(Key::N) {
                v.push(Act::Next);
            }
            if i.key_pressed(Key::P) {
                v.push(Act::Prev);
            }
            if i.key_pressed(Key::S) {
                v.push(Act::Shot);
            }
            if i.modifiers.command && i.key_pressed(Key::O) {
                v.push(Act::OpenFiles);
            }
        });
        v
    }

    fn apply(&mut self, ctx: &egui::Context, act: Act) {
        match act {
            Act::OpenFiles | Act::AddFiles => {
                let replace = matches!(act, Act::OpenFiles);
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter("Video and audio", MEDIA_EXT)
                    .pick_files()
                {
                    let paths = files
                        .iter()
                        .map(|p| p.to_string_lossy().to_string())
                        .collect();
                    self.open(paths, replace);
                }
            }
            Act::OpenFolder => {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    let mut files: Vec<String> = std::fs::read_dir(dir)
                        .map(|rd| {
                            rd.filter_map(|e| e.ok())
                                .map(|e| e.path())
                                .filter(|p| {
                                    p.extension()
                                        .and_then(|x| x.to_str())
                                        .map(|x| MEDIA_EXT.contains(&x.to_lowercase().as_str()))
                                        .unwrap_or(false)
                                })
                                .map(|p| p.to_string_lossy().to_string())
                                .collect()
                        })
                        .unwrap_or_default();
                    files.sort_by_key(|s| s.to_lowercase());
                    self.open(files, true);
                }
            }
            Act::OpenUrl => self.url_dialog = true,
            Act::AddSub => {
                if let Some(f) = rfd::FileDialog::new()
                    .add_filter("Subtitles", &["srt", "ass", "ssa", "sub", "vtt"])
                    .pick_file()
                {
                    if let Some(m) = &self.mpv {
                        m.command(&["sub-add", &f.to_string_lossy(), "select"]);
                    }
                }
            }
            Act::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Act::PlayPause => {
                if !self.loaded {
                    self.apply(ctx, Act::OpenFiles);
                } else if let Some(m) = &self.mpv {
                    m.command(&["cycle", "pause"]);
                }
            }
            Act::Stop => {
                if let Some(m) = &self.mpv {
                    m.command(&["stop"]);
                }
                self.playlist.clear();
            }
            Act::Next => {
                if let Some(m) = &self.mpv {
                    m.command(&["playlist-next"]);
                }
            }
            Act::Prev => {
                if let Some(m) = &self.mpv {
                    m.command(&["playlist-prev"]);
                }
            }
            Act::SeekRel(d) => {
                if let Some(m) = &self.mpv {
                    m.command(&["seek", &d.to_string(), "relative"]);
                }
            }
            Act::SeekAbs(t) => {
                if let Some(m) = &self.mpv {
                    m.command(&["seek", &format!("{t:.3}"), "absolute"]);
                }
            }
            Act::Speed(s) => {
                if let Some(m) = &self.mpv {
                    m.set("speed", &s.to_string());
                }
            }
            Act::ToggleLoop => {
                self.loop_file = !self.loop_file;
                if let Some(m) = &self.mpv {
                    m.set("loop-file", if self.loop_file { "inf" } else { "no" });
                }
            }
            Act::Mute => {
                if let Some(m) = &self.mpv {
                    m.command(&["cycle", "mute"]);
                }
            }
            Act::Volume(v) => {
                if let Some(m) = &self.mpv {
                    m.set("volume", &format!("{v:.0}"));
                }
            }
            Act::Aspect(a) => {
                if let Some(m) = &self.mpv {
                    m.set("video-aspect-override", a);
                }
            }
            Act::Fullscreen => {
                self.fullscreen = !self.fullscreen;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.fullscreen));
            }
            Act::Shot => {
                if let Some(m) = &self.mpv {
                    m.command(&["screenshot"]);
                }
            }
            Act::CycleAudio => {
                if let Some(m) = &self.mpv {
                    m.command(&["cycle", "audio"]);
                }
            }
            Act::CycleSub => {
                if let Some(m) = &self.mpv {
                    m.command(&["cycle", "sub"]);
                }
            }
            Act::ToggleTop => {
                self.on_top = !self.on_top;
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                }));
            }
            Act::TogglePlaylist => self.show_playlist = !self.show_playlist,
            Act::Detach => {
                let path = self.mpv.as_ref().and_then(|m| m.get("path"));
                let pos = self.time_pos;
                let embed = !self.embedded && self.surface.is_some();
                self.start_mpv(embed);
                if let (Some(p), Some(m)) = (path, self.mpv.as_ref()) {
                    m.command(&["loadfile", &p, "replace", "-1", &format!("start={pos:.1}")]);
                    self.playlist = vec![p];
                }
            }
            Act::PlayIndex(i) => {
                if let Some(m) = &self.mpv {
                    m.set("playlist-pos", &i.to_string());
                }
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        ctx.request_repaint_after(Duration::from_millis(150));

        // Window title follows the playing file.
        if self.title != self.last_title {
            let t = if self.title.is_empty() {
                "BitPlay".to_string()
            } else {
                format!("{} - BitPlay", self.title)
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(t));
            self.last_title = self.title.clone();
        }

        // Drag & drop (works on the toolbar/menu areas; see README).
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.as_ref().map(|p| p.to_string_lossy().to_string()))
                .collect()
        });
        if !dropped.is_empty() {
            self.open(dropped, true);
        }

        let mut acts: Vec<Act> = self.key_acts(ctx);

        // ---- Menu bar ----
        if !self.fullscreen {
            egui::TopBottomPanel::top("menu").show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    ui.menu_button("File", |ui| {
                        mi(ui, &mut acts, "Open file(s)…   Ctrl+O", Act::OpenFiles);
                        mi(ui, &mut acts, "Add to playlist…", Act::AddFiles);
                        mi(ui, &mut acts, "Open folder…", Act::OpenFolder);
                        mi(ui, &mut acts, "Open network stream…", Act::OpenUrl);
                        ui.separator();
                        mi(ui, &mut acts, "Quit", Act::Quit);
                    });
                    ui.menu_button("Playback", |ui| {
                        mi(ui, &mut acts, "Play / Pause   Space", Act::PlayPause);
                        mi(ui, &mut acts, "Stop", Act::Stop);
                        mi(ui, &mut acts, "Previous   P", Act::Prev);
                        mi(ui, &mut acts, "Next   N", Act::Next);
                        ui.separator();
                        mi(ui, &mut acts, "Jump back 5 s   ←", Act::SeekRel(-5.0));
                        mi(ui, &mut acts, "Jump forward 5 s   →", Act::SeekRel(5.0));
                        mi(ui, &mut acts, "Jump back 30 s   Shift+←", Act::SeekRel(-30.0));
                        mi(ui, &mut acts, "Jump forward 30 s   Shift+→", Act::SeekRel(30.0));
                        ui.separator();
                        for s in SPEEDS {
                            mi(ui, &mut acts, &format!("Speed {s}×"), Act::Speed(s));
                        }
                        ui.separator();
                        let label = if self.loop_file { "✓ Loop file" } else { "Loop file" };
                        mi(ui, &mut acts, label, Act::ToggleLoop);
                    });
                    ui.menu_button("Audio", |ui| {
                        mi(ui, &mut acts, "Next audio track", Act::CycleAudio);
                        mi(ui, &mut acts, "Mute / unmute   M", Act::Mute);
                        mi(ui, &mut acts, "Volume up   ↑", Act::Volume((self.volume + 5.0).min(130.0)));
                        mi(ui, &mut acts, "Volume down   ↓", Act::Volume((self.volume - 5.0).max(0.0)));
                    });
                    ui.menu_button("Subtitles", |ui| {
                        mi(ui, &mut acts, "Add subtitle file…", Act::AddSub);
                        mi(ui, &mut acts, "Next subtitle track / off", Act::CycleSub);
                    });
                    ui.menu_button("Video", |ui| {
                        mi(ui, &mut acts, "Fullscreen   F", Act::Fullscreen);
                        mi(ui, &mut acts, "Take screenshot   S", Act::Shot);
                        ui.separator();
                        mi(ui, &mut acts, "Aspect: original", Act::Aspect("-1"));
                        mi(ui, &mut acts, "Aspect: 16:9", Act::Aspect("16:9"));
                        mi(ui, &mut acts, "Aspect: 4:3", Act::Aspect("4:3"));
                        mi(ui, &mut acts, "Aspect: 21:9", Act::Aspect("21:9"));
                        mi(ui, &mut acts, "Aspect: 1:1", Act::Aspect("1:1"));
                    });
                    ui.menu_button("View", |ui| {
                        let pl = if self.show_playlist { "✓ Playlist" } else { "Playlist" };
                        mi(ui, &mut acts, pl, Act::TogglePlaylist);
                        let top = if self.on_top { "✓ Always on top" } else { "Always on top" };
                        mi(ui, &mut acts, top, Act::ToggleTop);
                        let det = if self.embedded {
                            "Use separate video window"
                        } else {
                            "Embed video in this window"
                        };
                        mi(ui, &mut acts, det, Act::Detach);
                    });
                });
            });
        }

        // ---- Control bar ----
        egui::TopBottomPanel::bottom("controls").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(fmt_time(self.time_pos));
                let right_label = fmt_time(self.duration);
                let w = (ui.available_width() - 70.0).max(50.0);
                ui.spacing_mut().slider_width = w;
                let held = Instant::now() < self.hold_until;
                let mut v = self.time_pos;
                let r = ui.add_enabled(
                    self.loaded,
                    egui::Slider::new(&mut v, 0.0..=self.duration.max(1.0)).show_value(false),
                );
                if r.changed() && self.loaded {
                    self.time_pos = v;
                    self.hold_until = Instant::now() + Duration::from_millis(400);
                    acts.push(Act::SeekAbs(v));
                }
                let _ = held;
                ui.label(right_label);
            });
            ui.horizontal(|ui| {
                let big = |t: &str| RichText::new(t.to_string()).size(18.0);
                if ui.button(big("⏮")).clicked() {
                    acts.push(Act::Prev);
                }
                let pp = if self.loaded && !self.paused { "⏸" } else { "⏵" };
                if ui.button(big(pp)).clicked() {
                    acts.push(Act::PlayPause);
                }
                if ui.button(big("⏹")).clicked() {
                    acts.push(Act::Stop);
                }
                if ui.button(big("⏭")).clicked() {
                    acts.push(Act::Next);
                }
                ui.separator();
                if ui.button(big(if self.muted { "🔇" } else { "🔊" })).clicked() {
                    acts.push(Act::Mute);
                }
                let mut vol = self.volume;
                ui.spacing_mut().slider_width = 110.0;
                if ui
                    .add(egui::Slider::new(&mut vol, 0.0..=130.0).show_value(false))
                    .changed()
                {
                    self.volume = vol;
                    acts.push(Act::Volume(vol));
                }
                ui.label(format!("{:.0}%", self.volume));
                ui.separator();

                let idx = SPEEDS
                    .iter()
                    .position(|s| (*s - self.speed).abs() < 0.01)
                    .unwrap_or(3);
                if ui.small_button("−").clicked() && idx > 0 {
                    acts.push(Act::Speed(SPEEDS[idx - 1]));
                }
                ui.label(format!("{}×", self.speed));
                if ui.small_button("+").clicked() && idx + 1 < SPEEDS.len() {
                    acts.push(Act::Speed(SPEEDS[idx + 1]));
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Fullscreen").clicked() {
                        acts.push(Act::Fullscreen);
                    }
                    if ui.button("Playlist").clicked() {
                        acts.push(Act::TogglePlaylist);
                    }
                });
            });
            ui.add_space(4.0);
        });

        // ---- Playlist ----
        if self.show_playlist && !self.fullscreen {
            egui::SidePanel::right("playlist")
                .default_width(260.0)
                .show(ctx, |ui| {
                    ui.heading("Playlist");
                    ui.separator();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if self.playlist.is_empty() {
                            ui.label("Empty. Use File ▸ Open file(s)…");
                        }
                        for (i, p) in self.playlist.iter().enumerate() {
                            let name = Path::new(p)
                                .file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_else(|| p.clone());
                            let selected = i as i64 == self.playlist_pos;
                            if ui.selectable_label(selected, name).clicked() {
                                acts.push(Act::PlayIndex(i));
                            }
                        }
                    });
                });
        }

        // ---- URL dialog ----
        if self.url_dialog {
            let mut open = true;
            let mut go = false;
            egui::Window::new("Open network stream")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Paste a video or stream URL (http, https, rtsp, m3u8…)");
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.url_text).desired_width(380.0),
                    );
                    if ui.button("Play").clicked()
                        || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        go = true;
                    }
                });
            if go && !self.url_text.trim().is_empty() {
                let url = self.url_text.trim().to_string();
                self.open(vec![url], true);
                open = false;
            }
            self.url_dialog = open;
        }

        // ---- Video area ----
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(Color32::BLACK))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                // Menus and dialogs would be drawn *behind* the native video window,
                // so the video is hidden while one is open.
                let overlay = self.url_dialog || ctx.memory(|m| m.any_popup_open());

                if self.loaded && self.embedded && !overlay {
                    let ppp = ctx.pixels_per_point();
                    if let Some(s) = self.surface.as_mut() {
                        s.place(
                            (rect.min.x * ppp).round() as i32,
                            (rect.min.y * ppp).round() as i32,
                            (rect.width() * ppp).round() as i32,
                            (rect.height() * ppp).round() as i32,
                        );
                    }
                } else if let Some(s) = self.surface.as_mut() {
                    s.hide();
                }

                if let Some(err) = &self.error {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        err,
                        egui::FontId::proportional(18.0),
                        Color32::LIGHT_RED,
                    );
                } else if !self.loaded {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "BitPlay\n\nPress Ctrl+O or drop a file onto the window",
                        egui::FontId::proportional(22.0),
                        Color32::GRAY,
                    );
                }
            });

        for a in acts {
            self.apply(ctx, a);
        }

        // Don't let buttons/sliders keep keyboard focus, otherwise Space and the
        // arrow keys would trigger them a second time.
        if !ctx.wants_keyboard_input() {
            if let Some(id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        // Destroy mpv first, then the native window it renders into.
        self.mpv = None;
        self.surface = None;
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("BitPlay")
            .with_inner_size([1100.0, 680.0])
            .with_min_inner_size([640.0, 400.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "BitPlay",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            let hwnd = match cc.window_handle().map(|h| h.as_raw()) {
                Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
                _ => 0,
            };
            Ok(Box::new(App::new(hwnd)))
        }),
    )
}
