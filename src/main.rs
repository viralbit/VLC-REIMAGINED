#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod config;
mod kit;
mod mpv;
mod runtime;
mod theme;
mod video;

use browser::{Browser, Out};
use config::Config;
use eframe::egui::{self, Align, Color32, Layout, RichText, Sense};
use kit::Icon;
use mpv::Mpv;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use video::Video;

const SPEEDS: [f64; 8] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0];
const MAX_VOLUME: f64 = 300.0;
const BOOST_FILTER: &str = "lavfi=[dynaudnorm=f=200:g=15:m=12]";

#[derive(Clone, Copy, PartialEq)]
enum View {
    Player,
    Library,
}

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
    Boost,
    FlipVideo,
    Aspect(&'static str),
    Fullscreen,
    Shot,
    CycleAudio,
    CycleSub,
    ToggleTop,
    TogglePlaylist,
    PlayIndex(usize),
    SetView(View),
}

struct App {
    mpv: Option<Mpv>,
    video: Option<Arc<Video>>,
    error: Option<String>,

    cfg: Config,
    browser: Browser,
    view: View,

    playlist: Vec<String>,
    show_playlist: bool,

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
    cur_path: Option<String>,

    hold_until: Instant,
    loop_file: bool,
    boost: bool,
    fullscreen: bool,
    on_top: bool,
    url_dialog: bool,
    url_text: String,

    last_activity: Instant,
    cursor_hidden: bool,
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

/// Square-ish segmented tab (small corner radius).
fn tab(ui: &mut egui::Ui, text: &str, active: bool) -> egui::Response {
    let (fill, col) = if active {
        (theme::ACCENT_SOFT, theme::ACCENT)
    } else {
        (Color32::TRANSPARENT, theme::TEXT_SOFT)
    };
    ui.add(
        egui::Button::new(RichText::new(text).color(col).strong())
            .fill(fill)
            .rounding(4.0),
    )
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = Config::load();
        let browser = Browser::new(&cfg);
        let mut app = App {
            mpv: None,
            video: None,
            error: None,
            volume: cfg.volume,
            boost: cfg.boost,
            cfg,
            browser,
            view: View::Player,
            playlist: vec![],
            show_playlist: false,
            loaded: false,
            paused: false,
            muted: false,
            time_pos: 0.0,
            duration: 0.0,
            speed: 1.0,
            playlist_pos: -1,
            title: String::new(),
            last_title: String::new(),
            cur_path: None,
            hold_until: Instant::now(),
            loop_file: false,
            fullscreen: false,
            on_top: false,
            url_dialog: false,
            url_text: String::new(),
            last_activity: Instant::now(),
            cursor_hidden: false,
        };

        match Mpv::new() {
            Ok(m) => {
                match Video::new(&m, cc.egui_ctx.clone()) {
                    Ok(v) => {
                        v.flip.store(app.cfg.flip, Ordering::Relaxed);
                        app.video = Some(v);
                    }
                    Err(e) => app.error = Some(e),
                }
                m.set("volume", &format!("{:.0}", app.volume));
                if app.boost {
                    m.set("af", BOOST_FILTER);
                }
                app.mpv = Some(m);
            }
            Err(e) => app.error = Some(e),
        }

        // "Open with BitPlay" / default-app support: files passed on the command line.
        let args: Vec<String> = std::env::args().skip(1).collect();
        if !args.is_empty() {
            app.open(args, true);
        } else {
            app.view = View::Library;
        }
        app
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
        let path = m.get("path");
        self.loaded = path.is_some();
        if path != self.cur_path {
            if let Some(p) = &path {
                self.cfg.add_recent(p);
                self.cfg.save();
            }
            self.cur_path = path;
        }
        self.paused = m.get_bool("pause");
        self.muted = m.get_bool("mute");
        self.duration = m.get_f64("duration").unwrap_or(0.0);
        if Instant::now() >= self.hold_until {
            self.time_pos = m.get_f64("time-pos").unwrap_or(0.0);
        }
        self.volume = m.get_f64("volume").unwrap_or(self.volume);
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
                v.push(Act::Volume((self.volume + 5.0).min(MAX_VOLUME)));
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
            if i.modifiers.command && i.key_pressed(Key::B) {
                v.push(Act::SetView(if self.view == View::Player {
                    View::Library
                } else {
                    View::Player
                }));
            }
        });
        v
    }

    fn apply(&mut self, ctx: &egui::Context, act: Act) {
        match act {
            Act::OpenFiles | Act::AddFiles => {
                let replace = matches!(act, Act::OpenFiles);
                let exts: Vec<&str> = browser::VIDEO_EXT
                    .iter()
                    .chain(browser::AUDIO_EXT.iter())
                    .copied()
                    .collect();
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter("Video and audio", &exts)
                    .pick_files()
                {
                    let paths = files
                        .iter()
                        .map(|p| p.to_string_lossy().to_string())
                        .collect();
                    self.open(paths, replace);
                    if replace {
                        self.view = View::Player;
                    }
                }
            }
            Act::OpenFolder => {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    self.open(browser::media_in_dir(&dir), true);
                    self.view = View::Player;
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
                    self.view = View::Library;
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
                self.volume = v;
                if let Some(m) = &self.mpv {
                    m.set("volume", &format!("{v:.0}"));
                }
            }
            Act::Boost => {
                self.boost = !self.boost;
                self.cfg.boost = self.boost;
                self.cfg.save();
                if let Some(m) = &self.mpv {
                    m.set("af", if self.boost { BOOST_FILTER } else { "" });
                }
            }
            Act::FlipVideo => {
                if let Some(v) = &self.video {
                    let now = !v.flip.load(Ordering::Relaxed);
                    v.flip.store(now, Ordering::Relaxed);
                    self.cfg.flip = now;
                    self.cfg.save();
                }
            }
            Act::Aspect(a) => {
                if let Some(m) = &self.mpv {
                    m.set("video-aspect-override", a);
                }
            }
            Act::Fullscreen => {
                self.fullscreen = !self.fullscreen;
                if self.fullscreen {
                    self.view = View::Player;
                }
                self.last_activity = Instant::now();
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
            Act::PlayIndex(i) => {
                if let Some(m) = &self.mpv {
                    m.set("playlist-pos", &i.to_string());
                }
            }
            Act::SetView(v) => {
                if v == View::Library {
                    self.browser.refresh_places();
                }
                self.view = v;
            }
        }
    }

    fn handle_browser(&mut self, outs: Vec<Out>) {
        for o in outs {
            match o {
                Out::Play(list) => {
                    self.open(list, true);
                    self.view = View::Player;
                }
                Out::Add(p) => self.open(vec![p], false),
                Out::PlayFolder(d) => {
                    self.open(browser::media_in_dir(&d), true);
                    self.view = View::Player;
                }
                Out::Pin(p) => {
                    if !self.cfg.pinned.contains(&p) {
                        self.cfg.pinned.push(p);
                        self.cfg.save();
                    }
                }
                Out::Unpin(p) => {
                    self.cfg.pinned.retain(|x| x != &p);
                    self.cfg.save();
                }
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        ctx.request_repaint_after(Duration::from_millis(150));

        if self.title != self.last_title {
            let t = if self.title.is_empty() {
                "BitPlay".to_string()
            } else {
                format!("{} - BitPlay", self.title)
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(t));
            self.last_title = self.title.clone();
        }

        // Drag & drop of files anywhere on the window.
        let dropped: Vec<String> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.as_ref().map(|p| p.to_string_lossy().to_string()))
                .collect()
        });
        if !dropped.is_empty() {
            self.open(dropped, true);
            self.view = View::Player;
        }

        // Fullscreen: hide the bars and the cursor after a moment without activity.
        let active = ctx.input(|i| {
            i.pointer.delta() != egui::Vec2::ZERO
                || i.pointer.any_down()
                || i.events.iter().any(|e| matches!(e, egui::Event::Key { .. }))
        });
        if active {
            self.last_activity = Instant::now();
        }
        let idle = self.fullscreen
            && self.view == View::Player
            && self.loaded
            && !self.paused
            && !self.url_dialog
            && self.last_activity.elapsed() > Duration::from_millis(2500)
            && !ctx.memory(|m| m.any_popup_open());
        if idle != self.cursor_hidden {
            ctx.send_viewport_cmd(egui::ViewportCommand::CursorVisible(!idle));
            self.cursor_hidden = idle;
        }

        let mut acts: Vec<Act> = self.key_acts(ctx);

        // ---------- menu bar + view tabs ----------
        if !self.fullscreen {
            egui::TopBottomPanel::top("menu")
                .frame(
                    egui::Frame::none()
                        .fill(theme::SURFACE)
                        .inner_margin(egui::Margin::symmetric(10.0, 6.0)),
                )
                .show(ctx, |ui| {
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
                            let b = if self.boost {
                                "✓ Loudness boost (quiet videos)"
                            } else {
                                "Loudness boost (quiet videos)"
                            };
                            mi(ui, &mut acts, b, Act::Boost);
                            ui.separator();
                            mi(ui, &mut acts, "Next audio track", Act::CycleAudio);
                            mi(ui, &mut acts, "Mute / unmute   M", Act::Mute);
                            mi(ui, &mut acts, "Volume up   ↑", Act::Volume((self.volume + 5.0).min(MAX_VOLUME)));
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
                            ui.separator();
                            mi(ui, &mut acts, "Flip picture (only if it looks upside down)", Act::FlipVideo);
                        });
                        ui.menu_button("View", |ui| {
                            mi(ui, &mut acts, "Library   Ctrl+B", Act::SetView(View::Library));
                            mi(ui, &mut acts, "Player", Act::SetView(View::Player));
                            ui.separator();
                            let pl = if self.show_playlist { "✓ Playlist" } else { "Playlist" };
                            mi(ui, &mut acts, pl, Act::TogglePlaylist);
                            let top = if self.on_top { "✓ Always on top" } else { "Always on top" };
                            mi(ui, &mut acts, top, Act::ToggleTop);
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            if tab(ui, "Library", self.view == View::Library).clicked() {
                                acts.push(Act::SetView(View::Library));
                            }
                            if tab(ui, "Player", self.view == View::Player).clicked() {
                                acts.push(Act::SetView(View::Player));
                            }
                        });
                    });
                });
        }

        // ---------- control bar ----------
        if !idle {
            egui::TopBottomPanel::bottom("controls")
                .frame(
                    egui::Frame::none()
                        .fill(theme::SURFACE)
                        .inner_margin(egui::Margin {
                            left: 16.0,
                            right: 16.0,
                            top: 4.0,
                            bottom: 8.0,
                        }),
                )
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    // Slim seek line across the top of the bar
                    let frac = if self.duration > 0.0 {
                        (self.time_pos / self.duration) as f32
                    } else {
                        0.0
                    };
                    let seek_w = ui.available_width();
                    if let Some(f) = kit::bar(ui, seek_w, frac, self.loaded, None) {
                        let t = f as f64 * self.duration;
                        self.time_pos = t;
                        self.hold_until = Instant::now() + Duration::from_millis(400);
                        acts.push(Act::SeekAbs(t));
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if kit::button(ui, Icon::Prev, 30.0, "Previous (P)", false).clicked() {
                            acts.push(Act::Prev);
                        }
                        let pi = if self.loaded && !self.paused {
                            Icon::Pause
                        } else {
                            Icon::Play
                        };
                        if kit::round_button(ui, pi, 36.0, "Play / Pause (Space)").clicked() {
                            acts.push(Act::PlayPause);
                        }
                        if kit::button(ui, Icon::Stop, 30.0, "Stop", false).clicked() {
                            acts.push(Act::Stop);
                        }
                        if kit::button(ui, Icon::Next, 30.0, "Next (N)", false).clicked() {
                            acts.push(Act::Next);
                        }
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(format!(
                                "{} / {}",
                                fmt_time(self.time_pos),
                                fmt_time(self.duration)
                            ))
                            .monospace()
                            .size(12.5)
                            .color(theme::TEXT_SOFT),
                        );
                        ui.add_space(14.0);

                        let vi = if self.muted || self.volume <= 0.0 {
                            Icon::Mute
                        } else {
                            Icon::Volume
                        };
                        if kit::button(ui, vi, 30.0, "Mute (M)", false).clicked() {
                            acts.push(Act::Mute);
                        }
                        let vf = (self.volume / MAX_VOLUME) as f32;
                        if let Some(f) =
                            kit::bar(ui, 84.0, vf, true, Some((100.0 / MAX_VOLUME) as f32))
                        {
                            acts.push(Act::Volume((f as f64 * MAX_VOLUME).round()));
                        }
                        let vcol = if self.volume > 100.0 {
                            theme::AMBER
                        } else {
                            theme::MUTED
                        };
                        ui.label(RichText::new(format!("{:.0}%", self.volume)).size(12.5).color(vcol));
                        let (bfill, bcol) = if self.boost {
                            (theme::ACCENT_SOFT, theme::ACCENT)
                        } else {
                            (Color32::TRANSPARENT, theme::MUTED)
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Boost").size(11.5).color(bcol))
                                    .fill(bfill)
                                    .rounding(4.0),
                            )
                            .on_hover_text("Loudness boost: makes quiet videos louder")
                            .clicked()
                        {
                            acts.push(Act::Boost);
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if kit::button(ui, Icon::Fullscreen, 30.0, "Fullscreen (F)", self.fullscreen)
                                .clicked()
                            {
                                acts.push(Act::Fullscreen);
                            }
                            if kit::button(ui, Icon::Playlist, 30.0, "Playlist", self.show_playlist)
                                .clicked()
                            {
                                acts.push(Act::TogglePlaylist);
                            }
                            let idx = SPEEDS
                                .iter()
                                .position(|s| (*s - self.speed).abs() < 0.01)
                                .unwrap_or(3);
                            if ui.add(egui::Button::new("+").frame(false)).clicked()
                                && idx + 1 < SPEEDS.len()
                            {
                                acts.push(Act::Speed(SPEEDS[idx + 1]));
                            }
                            ui.label(RichText::new(format!("{}×", self.speed)).monospace().size(12.5));
                            if ui.add(egui::Button::new("−").frame(false)).clicked() && idx > 0 {
                                acts.push(Act::Speed(SPEEDS[idx - 1]));
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&self.title).color(theme::TEXT_SOFT),
                                    )
                                    .truncate(),
                                );
                            });
                        });
                    });
                });
        }

        // ---------- playlist ----------
        if self.show_playlist && !self.fullscreen && self.view == View::Player {
            egui::SidePanel::right("playlist")
                .default_width(270.0)
                .frame(
                    egui::Frame::none()
                        .fill(theme::SURFACE)
                        .inner_margin(egui::Margin::same(12.0)),
                )
                .show(ctx, |ui| {
                    ui.label(RichText::new("Playlist").size(16.0).strong());
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if self.playlist.is_empty() {
                            ui.label(RichText::new("Empty").color(theme::MUTED));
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

        // ---------- network stream dialog ----------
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
                        egui::TextEdit::singleline(&mut self.url_text).desired_width(400.0),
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
                self.view = View::Player;
                open = false;
            }
            self.url_dialog = open;
        }

        // ---------- main area ----------
        let fill = if self.view == View::Player {
            Color32::BLACK
        } else {
            theme::BG
        };
        let outs = egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(fill))
            .show(ctx, |ui| {
                if self.view == View::Library {
                    let playing = self.cur_path.clone().unwrap_or_default();
                    return self.browser.show(ui, &self.cfg, &playing);
                }

                let rect = ui.max_rect();
                if let Some(err) = &self.error {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        err,
                        egui::FontId::proportional(16.0),
                        theme::DANGER,
                    );
                } else if self.loaded {
                    if let Some(v) = &self.video {
                        // click = play/pause, double-click = fullscreen
                        let resp = ui.allocate_rect(rect, Sense::click());
                        video::paint(ui.painter(), rect, v.clone());
                        if resp.clicked() {
                            acts.push(Act::PlayPause);
                        }
                        if resp.double_clicked() {
                            acts.push(Act::Fullscreen);
                        }
                    }
                } else {
                    let box_rect =
                        egui::Rect::from_center_size(rect.center(), egui::vec2(420.0, 200.0));
                    ui.allocate_ui_at_rect(box_rect, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("BitPlay").size(34.0).strong());
                            ui.label(
                                RichText::new("Drop a video here, or pick something to play")
                                    .color(theme::MUTED),
                            );
                            ui.add_space(18.0);
                            ui.horizontal(|ui| {
                                ui.add_space(70.0);
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Browse library")
                                                .color(Color32::from_rgb(12, 14, 22))
                                                .strong(),
                                        )
                                        .fill(theme::ACCENT),
                                    )
                                    .clicked()
                                {
                                    acts.push(Act::SetView(View::Library));
                                }
                                if ui.button("Open file…").clicked() {
                                    acts.push(Act::OpenFiles);
                                }
                            });
                        });
                    });
                }
                Vec::new()
            })
            .inner;

        self.handle_browser(outs);
        for a in acts {
            self.apply(ctx, a);
        }

        // Don't let buttons keep keyboard focus, otherwise Space and the
        // arrow keys would trigger them a second time.
        if !ctx.wants_keyboard_input() {
            if let Some(id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        }
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.cfg.volume = self.volume;
        self.cfg.last_dir = Some(self.browser.current_dir());
        self.cfg.save();
        // Order matters: render context first (needs the GL context), then the mpv core.
        if let Some(v) = self.video.take() {
            v.shutdown(gl);
        }
        self.mpv = None;
    }
}

fn main() -> eframe::Result<()> {
    // A windowed app has no console, so report crashes in a dialog and a log file.
    std::panic::set_hook(Box::new(|info| {
        let msg = info.to_string();
        if let Some(d) = config::dir() {
            let _ = std::fs::create_dir_all(&d);
            let _ = std::fs::write(d.join("crash.log"), &msg);
        }
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("BitPlay")
            .set_description(format!("BitPlay hit an unexpected error and must close.\n\n{msg}"))
            .show();
    }));

    let icon = egui::IconData {
        rgba: include_bytes!("../assets/icon128.rgba").to_vec(),
        width: 128,
        height: 128,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("BitPlay")
            .with_inner_size([1120.0, 700.0])
            .with_min_inner_size([760.0, 460.0])
            .with_icon(Arc::new(icon))
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "BitPlay",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            Ok(Box::new(App::new(cc)))
        }),
    )
}
