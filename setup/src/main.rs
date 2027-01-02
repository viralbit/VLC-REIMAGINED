#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! BitPlay Setup: a custom-designed installer / uninstaller.
//! The player (BitPlay.exe) is embedded in this file. The same exe, copied to the install
//! folder as Uninstall.exe, acts as the uninstaller.

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, FontId, Layout, Rect, RichText, Rounding, Sense,
    Stroke, TextureHandle, TextureOptions,
};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

static PAYLOAD: &[u8] = include_bytes!("../payload/BitPlay.exe");
const VERSION: &str = env!("CARGO_PKG_VERSION");
const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\BitPlay";
const EXTS: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "m4v", "mpg", "mpeg", "ts", "m2ts", "3gp",
    "ogv", "mp3", "flac", "wav", "aac", "ogg", "opus", "m4a", "wma",
];

// ---- colours (same family as the player) ----
const BG: Color32 = Color32::from_rgb(31, 34, 43);
const PANEL: Color32 = Color32::from_rgb(43, 47, 59);
const FIELD: Color32 = Color32::from_rgb(58, 63, 78);
const HOVER: Color32 = Color32::from_rgb(72, 78, 96);
const BORDER: Color32 = Color32::from_rgb(76, 82, 101);
const TEXT: Color32 = Color32::from_rgb(241, 243, 248);
const SOFT: Color32 = Color32::from_rgb(199, 204, 217);
const MUTED: Color32 = Color32::from_rgb(148, 155, 172);
const ACCENT: Color32 = Color32::from_rgb(122, 152, 255);
const DANGER: Color32 = Color32::from_rgb(255, 120, 120);
const ON_ACCENT: Color32 = Color32::from_rgb(12, 14, 22);

#[derive(Clone, Default)]
struct Progress {
    frac: f32,
    msg: String,
    done: bool,
    error: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Install,
    Uninstall,
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Welcome,
    Working,
    Done,
}

struct Setup {
    mode: Mode,
    page: Page,
    dir: String,
    desktop: bool,
    start_menu: bool,
    assoc: bool,
    launch: bool,
    delete_settings: bool,
    progress: Arc<Mutex<Progress>>,
    icon: TextureHandle,
}

// ---------------------------------------------------------------- system helpers

fn hidden(program: &str) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

fn esc(p: &Path) -> String {
    p.to_string_lossy().replace('\'', "''")
}

fn special_folder(name: &str) -> Option<PathBuf> {
    let out = hidden("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &format!("[Environment]::GetFolderPath('{name}')"),
        ])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s))
    }
}

fn make_shortcut(lnk: &Path, exe: &Path, dir: &Path) -> bool {
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';\
         $s.WorkingDirectory='{}';$s.IconLocation='{},0';$s.Save()",
        esc(lnk),
        esc(exe),
        esc(dir),
        esc(exe)
    );
    hidden("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn reg_add(key: &str, name: Option<&str>, kind: &str, data: &str) -> bool {
    let mut c = hidden("reg");
    c.args(["add", key]);
    match name {
        Some(n) => {
            c.args(["/v", n]);
        }
        None => {
            c.arg("/ve");
        }
    }
    c.args(["/t", kind, "/d", data, "/f"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn reg_delete(key: &str, value: Option<&str>) {
    let mut c = hidden("reg");
    c.args(["delete", key]);
    if let Some(v) = value {
        c.args(["/v", v]);
    }
    let _ = c.arg("/f").status();
}

fn kill_player() {
    let _ = hidden("taskkill").args(["/F", "/IM", "BitPlay.exe"]).status();
    std::thread::sleep(Duration::from_millis(400));
}

fn default_dir() -> String {
    std::env::var_os("LOCALAPPDATA")
        .map(|b| PathBuf::from(b).join("Programs").join("BitPlay"))
        .unwrap_or_else(|| PathBuf::from("C:\\BitPlay"))
        .to_string_lossy()
        .to_string()
}

fn step(p: &Arc<Mutex<Progress>>, ctx: &egui::Context, frac: f32, msg: &str) {
    {
        let mut g = p.lock().unwrap();
        g.frac = frac;
        g.msg = msg.to_string();
    }
    ctx.request_repaint();
    std::thread::sleep(Duration::from_millis(180));
}

// ---------------------------------------------------------------- install / uninstall

fn do_install(
    dir: PathBuf,
    desktop: bool,
    start_menu: bool,
    assoc: bool,
    p: Arc<Mutex<Progress>>,
    ctx: egui::Context,
) -> Result<(), String> {
    step(&p, &ctx, 0.05, "Closing any running copy of BitPlay…");
    kill_player();

    step(&p, &ctx, 0.15, "Creating the install folder…");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;

    step(&p, &ctx, 0.3, "Copying BitPlay…");
    let exe = dir.join("BitPlay.exe");
    if std::fs::write(&exe, PAYLOAD).is_err() {
        std::thread::sleep(Duration::from_secs(1));
        std::fs::write(&exe, PAYLOAD).map_err(|e| format!("Could not write BitPlay.exe: {e}"))?;
    }

    step(&p, &ctx, 0.55, "Adding the uninstaller…");
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let un = dir.join("Uninstall.exe");
    if me != un {
        let _ = std::fs::copy(&me, &un);
    }

    step(&p, &ctx, 0.7, "Creating shortcuts…");
    if start_menu {
        if let Some(programs) = special_folder("Programs") {
            make_shortcut(&programs.join("BitPlay.lnk"), &exe, &dir);
        }
    }
    if desktop {
        if let Some(d) = special_folder("Desktop") {
            make_shortcut(&d.join("BitPlay.lnk"), &exe, &dir);
        }
    }

    step(&p, &ctx, 0.85, "Registering with Windows…");
    let exe_s = exe.to_string_lossy().to_string();
    let un_s = un.to_string_lossy().to_string();
    reg_add(UNINSTALL_KEY, Some("DisplayName"), "REG_SZ", "BitPlay");
    reg_add(UNINSTALL_KEY, Some("DisplayVersion"), "REG_SZ", VERSION);
    reg_add(UNINSTALL_KEY, Some("Publisher"), "REG_SZ", "ViralBit");
    reg_add(UNINSTALL_KEY, Some("DisplayIcon"), "REG_SZ", &format!("{exe_s},0"));
    reg_add(UNINSTALL_KEY, Some("InstallLocation"), "REG_SZ", &dir.to_string_lossy());
    reg_add(UNINSTALL_KEY, Some("UninstallString"), "REG_SZ", &format!("\"{un_s}\""));
    reg_add(UNINSTALL_KEY, Some("NoModify"), "REG_DWORD", "1");
    reg_add(UNINSTALL_KEY, Some("NoRepair"), "REG_DWORD", "1");
    reg_add(
        UNINSTALL_KEY,
        Some("EstimatedSize"),
        "REG_DWORD",
        &(PAYLOAD.len() / 1024).to_string(),
    );

    let cmd = format!("\"{exe_s}\" \"%1\"");
    reg_add(
        r"HKCU\Software\Classes\Applications\BitPlay.exe\shell\open\command",
        None,
        "REG_SZ",
        &cmd,
    );
    if assoc {
        let base = r"HKCU\Software\Classes\BitPlay.Media";
        reg_add(base, None, "REG_SZ", "Media file");
        reg_add(&format!("{base}\\DefaultIcon"), None, "REG_SZ", &format!("{exe_s},0"));
        reg_add(&format!("{base}\\shell\\open\\command"), None, "REG_SZ", &cmd);
        for e in EXTS {
            reg_add(
                &format!("HKCU\\Software\\Classes\\.{e}\\OpenWithProgids"),
                Some("BitPlay.Media"),
                "REG_SZ",
                "",
            );
        }
    }
    step(&p, &ctx, 1.0, "Done");
    Ok(())
}

fn do_uninstall(
    dir: PathBuf,
    delete_settings: bool,
    p: Arc<Mutex<Progress>>,
    ctx: egui::Context,
) -> Result<(), String> {
    step(&p, &ctx, 0.1, "Closing BitPlay…");
    kill_player();

    step(&p, &ctx, 0.3, "Removing shortcuts…");
    if let Some(programs) = special_folder("Programs") {
        let _ = std::fs::remove_file(programs.join("BitPlay.lnk"));
    }
    if let Some(d) = special_folder("Desktop") {
        let _ = std::fs::remove_file(d.join("BitPlay.lnk"));
    }

    step(&p, &ctx, 0.5, "Cleaning up Windows registration…");
    reg_delete(UNINSTALL_KEY, None);
    reg_delete(r"HKCU\Software\Classes\BitPlay.Media", None);
    reg_delete(r"HKCU\Software\Classes\Applications\BitPlay.exe", None);
    for e in EXTS {
        reg_delete(
            &format!("HKCU\\Software\\Classes\\.{e}\\OpenWithProgids"),
            Some("BitPlay.Media"),
        );
    }

    step(&p, &ctx, 0.7, "Removing files…");
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let _ = std::fs::remove_dir_all(PathBuf::from(&local).join("BitPlay").join("runtime"));
        if delete_settings {
            let _ = std::fs::remove_dir_all(PathBuf::from(local).join("BitPlay"));
        }
    }
    if delete_settings {
        if let Some(roaming) = std::env::var_os("APPDATA") {
            let _ = std::fs::remove_dir_all(PathBuf::from(roaming).join("BitPlay"));
        }
    }
    let _ = std::fs::remove_file(dir.join("BitPlay.exe"));

    // This exe is running from the install folder, so the folder is removed just after we quit.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("cmd")
            .arg("/C")
            .raw_arg(format!(
                "ping 127.0.0.1 -n 4 >nul & rmdir /s /q \"{}\"",
                dir.display()
            ))
            .creation_flags(0x0800_0008)
            .spawn();
    }
    step(&p, &ctx, 1.0, "Done");
    Ok(())
}

// ---------------------------------------------------------------- UI

fn primary_button(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(ON_ACCENT).strong().size(15.0))
            .fill(color)
            .rounding(8.0)
            .min_size(vec2(120.0, 38.0)),
    )
}

fn secondary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(SOFT).size(15.0))
            .fill(FIELD)
            .rounding(8.0)
            .min_size(vec2(100.0, 38.0)),
    )
}

impl Setup {
    fn new(cc: &eframe::CreationContext<'_>, mode: Mode, dir: String) -> Self {
        let mut v = egui::Visuals::dark();
        v.widgets.inactive.bg_fill = FIELD;
        v.widgets.inactive.weak_bg_fill = FIELD;
        v.widgets.hovered.bg_fill = HOVER;
        v.widgets.hovered.weak_bg_fill = HOVER;
        v.widgets.active.bg_fill = HOVER;
        v.widgets.active.weak_bg_fill = HOVER;
        v.extreme_bg_color = FIELD;
        v.selection.bg_fill = ACCENT;
        v.selection.stroke = Stroke::new(1.0, ON_ACCENT);
        cc.egui_ctx.set_visuals(v);
        cc.egui_ctx.style_mut(|s| {
            s.spacing.item_spacing = vec2(8.0, 8.0);
            s.spacing.button_padding = vec2(12.0, 6.0);
            s.spacing.interact_size.y = 24.0;
        });

        let rgba = include_bytes!("../../assets/icon128.rgba");
        let img = egui::ColorImage::from_rgba_unmultiplied([128, 128], rgba);
        let icon = cc.egui_ctx.load_texture("icon", img, TextureOptions::LINEAR);

        Setup {
            mode,
            page: Page::Welcome,
            dir,
            desktop: true,
            start_menu: true,
            assoc: true,
            launch: true,
            delete_settings: false,
            progress: Arc::new(Mutex::new(Progress::default())),
            icon,
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.page = Page::Working;
        *self.progress.lock().unwrap() = Progress::default();
        let p = self.progress.clone();
        let ctx = ctx.clone();
        let dir = PathBuf::from(&self.dir);
        match self.mode {
            Mode::Install => {
                let (d, s, a) = (self.desktop, self.start_menu, self.assoc);
                std::thread::spawn(move || {
                    let r = do_install(dir, d, s, a, p.clone(), ctx.clone());
                    let mut g = p.lock().unwrap();
                    match r {
                        Ok(()) => g.done = true,
                        Err(e) => g.error = Some(e),
                    }
                    ctx.request_repaint();
                });
            }
            Mode::Uninstall => {
                let del = self.delete_settings;
                std::thread::spawn(move || {
                    let r = do_uninstall(dir, del, p.clone(), ctx.clone());
                    let mut g = p.lock().unwrap();
                    match r {
                        Ok(()) => g.done = true,
                        Err(e) => g.error = Some(e),
                    }
                    ctx.request_repaint();
                });
            }
        }
    }

    fn brand_panel(&self, ui: &mut egui::Ui, left: Rect) {
        let p = ui.painter().with_clip_rect(left);
        p.rect_filled(
            left,
            Rounding {
                nw: 14.0,
                sw: 14.0,
                ne: 0.0,
                se: 0.0,
            },
            PANEL,
        );
        // soft accent glow
        p.circle_filled(
            pos2(left.center().x, left.min.y + 140.0),
            150.0,
            Color32::from_rgba_unmultiplied(122, 152, 255, 22),
        );
        p.circle_filled(
            pos2(left.center().x, left.min.y + 140.0),
            90.0,
            Color32::from_rgba_unmultiplied(122, 152, 255, 26),
        );
        let icon_rect = Rect::from_center_size(pos2(left.center().x, left.min.y + 120.0), vec2(96.0, 96.0));
        p.image(
            self.icon.id(),
            icon_rect,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        p.text(
            pos2(left.center().x, left.min.y + 205.0),
            Align2::CENTER_CENTER,
            "BitPlay",
            FontId::proportional(30.0),
            TEXT,
        );
        p.text(
            pos2(left.center().x, left.min.y + 236.0),
            Align2::CENTER_CENTER,
            "Media player",
            FontId::proportional(14.0),
            MUTED,
        );
        for (i, line) in ["Plays almost everything", "Built-in media library", "Volume boost up to 300%"]
            .iter()
            .enumerate()
        {
            let y = left.min.y + 290.0 + i as f32 * 26.0;
            p.circle_filled(pos2(left.min.x + 40.0, y), 3.0, ACCENT);
            p.text(
                pos2(left.min.x + 54.0, y),
                Align2::LEFT_CENTER,
                *line,
                FontId::proportional(13.5),
                SOFT,
            );
        }
        p.text(
            pos2(left.center().x, left.max.y - 22.0),
            Align2::CENTER_CENTER,
            format!("Version {VERSION}"),
            FontId::proportional(12.0),
            MUTED,
        );
    }

    fn content(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let prog = self.progress.lock().unwrap().clone();
        if self.page == Page::Working && (prog.done || prog.error.is_some()) {
            self.page = Page::Done;
        }
        let installing = self.mode == Mode::Install;

        match self.page {
            Page::Welcome => {
                let title = if installing { "Install BitPlay" } else { "Uninstall BitPlay" };
                ui.label(RichText::new(title).size(27.0).strong().color(TEXT));
                let sub = if installing {
                    "A fast, clean media player. Setup takes a few seconds."
                } else {
                    "This removes BitPlay and its shortcuts from this PC."
                };
                ui.label(RichText::new(sub).color(MUTED));
                ui.add_space(14.0);

                if installing {
                    ui.label(RichText::new("Install location").size(12.5).color(MUTED));
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.dir)
                                .desired_width(ui.available_width() - 100.0)
                                .margin(vec2(8.0, 6.0)),
                        );
                        if secondary_button(ui, "Browse…").clicked() {
                            if let Some(d) = rfd::FileDialog::new().pick_folder() {
                                let name_ok = d
                                    .file_name()
                                    .map(|n| n.to_string_lossy().eq_ignore_ascii_case("BitPlay"))
                                    .unwrap_or(false);
                                let d = if name_ok { d } else { d.join("BitPlay") };
                                self.dir = d.to_string_lossy().to_string();
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.checkbox(&mut self.desktop, "Create a desktop shortcut");
                    ui.checkbox(&mut self.start_menu, "Add BitPlay to the Start menu");
                    ui.checkbox(
                        &mut self.assoc,
                        "Show BitPlay in \"Open with\" for video and audio files",
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(format!(
                            "Needs about {} MB. No administrator rights required.",
                            PAYLOAD.len() / (1024 * 1024) + 1
                        ))
                        .size(12.5)
                        .color(MUTED),
                    );
                } else {
                    ui.label(RichText::new(format!("Folder: {}", self.dir)).color(SOFT));
                    ui.add_space(6.0);
                    ui.checkbox(
                        &mut self.delete_settings,
                        "Also delete my settings, recent files and pinned folders",
                    );
                }

                ui.add_space((ui.available_height() - 46.0).max(8.0));
                ui.horizontal(|ui| {
                    let (label, color) = if installing {
                        ("Install", ACCENT)
                    } else {
                        ("Uninstall", DANGER)
                    };
                    if primary_button(ui, label, color).clicked() {
                        self.start(ctx);
                    }
                    if secondary_button(ui, "Cancel").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            }
            Page::Working => {
                let t = if installing { "Installing…" } else { "Uninstalling…" };
                ui.label(RichText::new(t).size(27.0).strong().color(TEXT));
                ui.add_space(24.0);
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 10.0), Sense::hover());
                ui.painter().rect_filled(rect, 5.0, FIELD);
                let fill = Rect::from_min_max(
                    rect.min,
                    pos2(rect.min.x + rect.width() * prog.frac.clamp(0.0, 1.0), rect.max.y),
                );
                ui.painter().rect_filled(fill, 5.0, ACCENT);
                ui.add_space(10.0);
                ui.label(RichText::new(&prog.msg).color(SOFT));
            }
            Page::Done => {
                if let Some(err) = &prog.error {
                    ui.label(RichText::new("Something went wrong").size(27.0).strong().color(DANGER));
                    ui.add_space(8.0);
                    ui.label(RichText::new(err).color(SOFT));
                    ui.add_space((ui.available_height() - 46.0).max(8.0));
                    if primary_button(ui, "Close", ACCENT).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                } else {
                    // green-ish success mark drawn with the painter
                    let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 28.0, ACCENT);
                    let st = Stroke::new(4.0, ON_ACCENT);
                    ui.painter().line_segment([pos2(r.min.x + 16.0, r.min.y + 29.0), pos2(r.min.x + 25.0, r.min.y + 38.0)], st);
                    ui.painter().line_segment([pos2(r.min.x + 25.0, r.min.y + 38.0), pos2(r.min.x + 41.0, r.min.y + 19.0)], st);
                    ui.add_space(6.0);
                    let t = if installing { "BitPlay is ready" } else { "BitPlay was removed" };
                    ui.label(RichText::new(t).size(27.0).strong().color(TEXT));
                    if installing {
                        ui.label(RichText::new("Find it in your Start menu, or launch it now.").color(MUTED));
                        ui.add_space(10.0);
                        ui.checkbox(&mut self.launch, "Launch BitPlay");
                    } else {
                        ui.label(RichText::new("Thanks for trying it.").color(MUTED));
                    }
                    ui.add_space((ui.available_height() - 46.0).max(8.0));
                    if primary_button(ui, "Finish", ACCENT).clicked() {
                        if installing && self.launch {
                            let exe = PathBuf::from(&self.dir).join("BitPlay.exe");
                            let _ = Command::new(exe).spawn();
                        }
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }
    }
}

impl eframe::App for Setup {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                let full = ui.max_rect();
                ui.painter().rect_filled(full, 14.0, BG);
                ui.painter()
                    .rect_stroke(full.shrink(0.5), 14.0, Stroke::new(1.0, BORDER));

                let left = Rect::from_min_max(full.min, pos2(full.min.x + 230.0, full.max.y));
                self.brand_panel(ui, left);

                // drag the window by the top strip
                let drag = Rect::from_min_max(pos2(full.min.x, full.min.y), pos2(full.max.x - 50.0, full.min.y + 44.0));
                let dr = ui.interact(drag, egui::Id::new("drag"), Sense::click_and_drag());
                if dr.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                // close button
                let cr = Rect::from_center_size(pos2(full.max.x - 30.0, full.min.y + 28.0), vec2(30.0, 30.0));
                let cresp = ui.interact(cr, egui::Id::new("close"), Sense::click());
                if cresp.hovered() {
                    ui.painter().rect_filled(cr, 6.0, HOVER);
                }
                let c = cr.center();
                let st = Stroke::new(1.6, if cresp.hovered() { TEXT } else { MUTED });
                ui.painter().line_segment([pos2(c.x - 5.0, c.y - 5.0), pos2(c.x + 5.0, c.y + 5.0)], st);
                ui.painter().line_segment([pos2(c.x - 5.0, c.y + 5.0), pos2(c.x + 5.0, c.y - 5.0)], st);
                if cresp.clicked() && self.page != Page::Working {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }

                let body = Rect::from_min_max(
                    pos2(left.max.x + 32.0, full.min.y + 62.0),
                    pos2(full.max.x - 32.0, full.max.y - 26.0),
                );
                ui.allocate_ui_at_rect(body, |ui| {
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        self.content(ui, ctx);
                    });
                });
            });
    }
}

fn main() -> eframe::Result<()> {
    let exe = std::env::current_exe().unwrap_or_default();
    let stem = exe
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let uninstall = stem.contains("uninstall") || std::env::args().any(|a| a == "--uninstall");
    let (mode, dir) = if uninstall {
        let d = exe
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(default_dir);
        (Mode::Uninstall, d)
    } else {
        (Mode::Install, default_dir())
    };

    let icon = egui::IconData {
        rgba: include_bytes!("../../assets/icon128.rgba").to_vec(),
        width: 128,
        height: 128,
    };
    let title = if uninstall { "BitPlay Uninstall" } else { "BitPlay Setup" };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size([700.0, 460.0])
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_icon(Arc::new(icon)),
        ..Default::default()
    };
    eframe::run_native(
        title,
        options,
        Box::new(move |cc| Ok(Box::new(Setup::new(cc, mode, dir)))),
    )
}
