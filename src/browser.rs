//! In-app media browser: sidebar (quick access, pinned, drives) + folder view
//! showing only sub-folders and playable media, with search, sorting and "recent".

use crate::config::Config;
use crate::kit::{self, Icon};
use crate::theme;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, CursorIcon, FontId, Layout, Rect, Response, RichText, Sense,
    Ui,
};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const VIDEO_EXT: &[&str] = &[
    "mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "m4v", "mpg", "mpeg", "ts", "m2ts", "3gp",
    "ogv",
];
pub const AUDIO_EXT: &[&str] = &["mp3", "flac", "wav", "aac", "ogg", "opus", "m4a", "wma"];

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Dir,
    Video,
    Audio,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Folder,
    Recent,
}

#[derive(Clone, Copy, PartialEq)]
enum SortBy {
    Name,
    Size,
    Modified,
}

pub enum Out {
    Play(Vec<String>),
    Add(String),
    PlayFolder(PathBuf),
    Pin(String),
    Unpin(String),
}

struct Entry {
    path: PathBuf,
    name: String,
    kind: Kind,
    size: u64,
    modified: Option<SystemTime>,
}

struct Place {
    icon: Icon,
    label: String,
    path: PathBuf,
}

pub struct Browser {
    mode: Mode,
    dir: PathBuf,
    entries: Vec<Entry>,
    filter: String,
    sort: SortBy,
    asc: bool,
    selected: Option<PathBuf>,
    error: Option<String>,
    places: Vec<Place>,
    drives: Vec<Place>,
}

const ROW_H: f32 = 32.0;

pub fn media_kind(p: &Path) -> Option<Kind> {
    let ext = p.extension()?.to_str()?.to_lowercase();
    if VIDEO_EXT.contains(&ext.as_str()) {
        Some(Kind::Video)
    } else if AUDIO_EXT.contains(&ext.as_str()) {
        Some(Kind::Audio)
    } else {
        None
    }
}

#[cfg(windows)]
fn is_hidden(md: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    md.file_attributes() & 0x6 != 0 // hidden | system
}
#[cfg(not(windows))]
fn is_hidden(_: &std::fs::Metadata) -> bool {
    false
}

#[cfg(windows)]
fn drive_letters() -> Vec<char> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLogicalDrives() -> u32;
    }
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| (b'A' + i) as char)
        .collect()
}
#[cfg(not(windows))]
fn drive_letters() -> Vec<char> {
    vec![]
}

fn read_dir(dir: &Path) -> Result<Vec<Entry>, String> {
    let rd = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    let mut v = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let Ok(md) = e.metadata() else { continue };
        if is_hidden(&md) {
            continue;
        }
        let path = e.path();
        let kind = if md.is_dir() {
            Kind::Dir
        } else if let Some(k) = media_kind(&path) {
            k
        } else {
            continue;
        };
        v.push(Entry {
            path,
            name,
            kind,
            size: if md.is_dir() { 0 } else { md.len() },
            modified: md.modified().ok(),
        });
    }
    Ok(v)
}

/// All media files directly inside `dir`, sorted by name.
pub fn media_in_dir(dir: &Path) -> Vec<String> {
    let mut files: Vec<String> = read_dir(dir)
        .map(|v| {
            v.into_iter()
                .filter(|e| e.kind != Kind::Dir)
                .map(|e| e.path.to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    files.sort_by_key(|s| s.to_lowercase());
    files
}

pub fn fmt_size(b: u64) -> String {
    const U: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < 3 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{b} B")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

fn fmt_date(t: SystemTime) -> String {
    let secs = t
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let z = secs.div_euclid(86400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn side_item(ui: &mut Ui, icon: Icon, label: &str, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
    let p = ui.painter().clone();
    if selected {
        p.rect_filled(rect, 6.0, theme::ACCENT_SOFT);
    } else if resp.hovered() {
        p.rect_filled(rect, 6.0, theme::HOVER);
    }
    let col = if selected { theme::ACCENT } else { theme::TEXT_SOFT };
    kit::draw(
        &p,
        icon,
        Rect::from_center_size(pos2(rect.min.x + 18.0, rect.center().y), vec2(16.0, 16.0)),
        col,
    );
    p.with_clip_rect(rect).text(
        pos2(rect.min.x + 36.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        if selected { theme::TEXT } else { theme::TEXT_SOFT },
    );
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn section(ui: &mut Ui, text: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(text).size(11.0).color(theme::MUTED).strong());
    ui.add_space(2.0);
}

fn row(ui: &mut Ui, e: &Entry, playing: bool, selected: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let p = ui.painter().clone();
    let inner = rect.shrink2(vec2(0.0, 1.0));
    if playing {
        p.rect_filled(inner, 6.0, theme::ACCENT_SOFT);
    } else if selected {
        p.rect_filled(inner, 6.0, theme::SURFACE2);
    } else if resp.hovered() {
        p.rect_filled(inner, 6.0, theme::SURFACE);
    }
    let (icon, col) = match e.kind {
        Kind::Dir => (Icon::Folder, theme::ACCENT),
        Kind::Video => (Icon::Video, theme::TEXT_SOFT),
        Kind::Audio => (Icon::Audio, theme::TEXT_SOFT),
    };
    kit::draw(
        &p,
        icon,
        Rect::from_center_size(pos2(rect.min.x + 22.0, rect.center().y), vec2(18.0, 18.0)),
        if playing { theme::ACCENT } else { col },
    );
    let name_clip = Rect::from_min_max(
        pos2(rect.min.x + 42.0, rect.min.y),
        pos2(rect.right() - 250.0, rect.max.y),
    );
    p.with_clip_rect(name_clip).text(
        pos2(rect.min.x + 42.0, rect.center().y),
        Align2::LEFT_CENTER,
        &e.name,
        FontId::proportional(14.5),
        if playing { theme::ACCENT } else { theme::TEXT },
    );
    if e.kind != Kind::Dir && e.size > 0 {
        p.text(
            pos2(rect.right() - 140.0, rect.center().y),
            Align2::RIGHT_CENTER,
            fmt_size(e.size),
            FontId::proportional(13.0),
            theme::MUTED,
        );
    }
    if let Some(t) = e.modified {
        p.text(
            pos2(rect.right() - 16.0, rect.center().y),
            Align2::RIGHT_CENTER,
            fmt_date(t),
            FontId::proportional(13.0),
            theme::MUTED,
        );
    }
    resp
}

fn header(ui: &mut Ui, sort: &mut SortBy, asc: &mut bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    let p = ui.painter().clone();
    let cols = [
        (
            "Name",
            SortBy::Name,
            Rect::from_min_max(pos2(rect.min.x + 42.0, rect.min.y), pos2(rect.right() - 260.0, rect.max.y)),
            Align2::LEFT_CENTER,
            pos2(rect.min.x + 42.0, rect.center().y),
        ),
        (
            "Size",
            SortBy::Size,
            Rect::from_min_max(pos2(rect.right() - 250.0, rect.min.y), pos2(rect.right() - 130.0, rect.max.y)),
            Align2::RIGHT_CENTER,
            pos2(rect.right() - 140.0, rect.center().y),
        ),
        (
            "Modified",
            SortBy::Modified,
            Rect::from_min_max(pos2(rect.right() - 120.0, rect.min.y), pos2(rect.right() - 8.0, rect.max.y)),
            Align2::RIGHT_CENTER,
            pos2(rect.right() - 16.0, rect.center().y),
        ),
    ];
    for (label, s, hit, align, at) in cols {
        let r = ui.interact(hit, ui.id().with(label), Sense::click());
        let active = *sort == s;
        let col = if active { theme::TEXT } else { theme::MUTED };
        let text_rect = p.text(at, align, label, FontId::proportional(12.0), col);
        if active {
            let c = pos2(text_rect.right() + 9.0, text_rect.center().y);
            let d = if *asc { -3.0 } else { 3.0 };
            p.add(egui::Shape::convex_polygon(
                vec![pos2(c.x - 4.0, c.y - d), pos2(c.x + 4.0, c.y - d), pos2(c.x, c.y + d)],
                col,
                egui::Stroke::NONE,
            ));
        }
        if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            if active {
                *asc = !*asc;
            } else {
                *sort = s;
                *asc = true;
            }
        }
    }
    p.line_segment(
        [pos2(rect.min.x, rect.max.y), pos2(rect.max.x, rect.max.y)],
        egui::Stroke::new(1.0, theme::BORDER),
    );
}

impl Browser {
    pub fn new(cfg: &Config) -> Self {
        let mut b = Browser {
            mode: Mode::Folder,
            dir: PathBuf::new(),
            entries: vec![],
            filter: String::new(),
            sort: SortBy::Name,
            asc: true,
            selected: None,
            error: None,
            places: vec![],
            drives: vec![],
        };
        b.refresh_places();
        let start = cfg
            .last_dir
            .as_ref()
            .map(PathBuf::from)
            .filter(|p| p.is_dir())
            .or_else(|| b.places.iter().find(|p| p.label == "Videos").map(|p| p.path.clone()))
            .unwrap_or_else(home);
        b.go(start);
        b
    }

    pub fn current_dir(&self) -> String {
        self.dir.to_string_lossy().to_string()
    }

    pub fn refresh_places(&mut self) {
        let h = home();
        self.places = [
            (Icon::Folder, "Videos", "Videos"),
            (Icon::Folder, "Music", "Music"),
            (Icon::Folder, "Downloads", "Downloads"),
            (Icon::Folder, "Desktop", "Desktop"),
            (Icon::Folder, "Documents", "Documents"),
        ]
        .into_iter()
        .filter_map(|(icon, label, sub)| {
            let path = h.join(sub);
            path.is_dir().then(|| Place {
                icon,
                label: label.to_string(),
                path,
            })
        })
        .collect();
        if self.places.is_empty() {
            self.places.push(Place {
                icon: Icon::Folder,
                label: "Home".into(),
                path: h,
            });
        }
        self.drives = drive_letters()
            .into_iter()
            .map(|c| Place {
                icon: Icon::Drive,
                label: format!("Local disk ({c}:)"),
                path: PathBuf::from(format!("{c}:\\")),
            })
            .collect();
    }

    fn go(&mut self, p: PathBuf) {
        match read_dir(&p) {
            Ok(v) => {
                self.entries = v;
                self.error = None;
            }
            Err(e) => {
                self.entries.clear();
                self.error = Some(format!("Can't open this folder: {e}"));
            }
        }
        self.dir = p;
        self.mode = Mode::Folder;
        self.filter.clear();
        self.selected = None;
    }

    fn load_recent(&mut self, cfg: &Config) {
        self.entries = cfg
            .recent
            .iter()
            .filter(|r| r.contains("://") || Path::new(r).exists())
            .map(|r| {
                let path = PathBuf::from(r);
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| r.clone());
                Entry {
                    kind: media_kind(&path).unwrap_or(Kind::Video),
                    path,
                    name,
                    size: 0,
                    modified: None,
                }
            })
            .collect();
        self.mode = Mode::Recent;
        self.filter.clear();
        self.error = None;
        self.selected = None;
    }

    fn visible(&self) -> Vec<usize> {
        let f = self.filter.to_lowercase();
        let mut v: Vec<usize> = (0..self.entries.len())
            .filter(|&i| f.is_empty() || self.entries[i].name.to_lowercase().contains(&f))
            .collect();
        if self.mode == Mode::Folder {
            v.sort_by(|&a, &b| {
                let (x, y) = (&self.entries[a], &self.entries[b]);
                (y.kind == Kind::Dir)
                    .cmp(&(x.kind == Kind::Dir))
                    .then_with(|| {
                        let o = match self.sort {
                            SortBy::Name => x.name.to_lowercase().cmp(&y.name.to_lowercase()),
                            SortBy::Size => x.size.cmp(&y.size),
                            SortBy::Modified => x.modified.cmp(&y.modified),
                        };
                        if self.asc {
                            o
                        } else {
                            o.reverse()
                        }
                    })
            });
        }
        v
    }

    pub fn show(&mut self, ui: &mut Ui, cfg: &Config, playing: &str) -> Vec<Out> {
        let mut outs: Vec<Out> = Vec::new();
        let mut goto: Option<PathBuf> = None;
        let mut want_recent = false;

        // ---------- sidebar ----------
        egui::SidePanel::left("lib_side")
            .resizable(false)
            .exact_width(220.0)
            .frame(
                egui::Frame::none()
                    .fill(theme::SURFACE)
                    .inner_margin(egui::Margin::same(12.0)),
            )
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    section(ui, "LIBRARY");
                    if side_item(ui, Icon::Clock, "Recently played", self.mode == Mode::Recent)
                        .clicked()
                    {
                        want_recent = true;
                    }
                    section(ui, "QUICK ACCESS");
                    for pl in &self.places {
                        let sel = self.mode == Mode::Folder && self.dir == pl.path;
                        if side_item(ui, pl.icon, &pl.label, sel).clicked() {
                            goto = Some(pl.path.clone());
                        }
                    }
                    if !cfg.pinned.is_empty() {
                        section(ui, "PINNED");
                        for p in &cfg.pinned {
                            let pb = PathBuf::from(p);
                            let name = pb
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| p.clone());
                            let sel = self.mode == Mode::Folder && self.dir == pb;
                            let r = side_item(ui, Icon::Pin, &name, sel);
                            if r.clicked() {
                                goto = Some(pb.clone());
                            }
                            r.context_menu(|ui| {
                                if ui.button("Unpin").clicked() {
                                    outs.push(Out::Unpin(p.clone()));
                                    ui.close_menu();
                                }
                            });
                        }
                    }
                    if !self.drives.is_empty() {
                        section(ui, "DRIVES");
                        for d in &self.drives {
                            let sel = self.mode == Mode::Folder && self.dir == d.path;
                            if side_item(ui, d.icon, &d.label, sel).clicked() {
                                goto = Some(d.path.clone());
                            }
                        }
                    }
                });
            });

        // ---------- main area ----------
        let recent = self.mode == Mode::Recent;
        let idxs = self.visible();
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(theme::BG)
                    .inner_margin(egui::Margin::symmetric(16.0, 12.0)),
            )
            .show_inside(ui, |ui| {
                ui.horizontal(|ui| {
                    if recent {
                        ui.label(RichText::new("Recently played").size(18.0).strong());
                    } else {
                        if kit::button(ui, Icon::Up, 28.0, "Up one folder", false).clicked() {
                            if let Some(par) = self.dir.parent() {
                                goto = Some(par.to_path_buf());
                            }
                        }
                        let mut crumbs: Vec<PathBuf> =
                            self.dir.ancestors().map(|a| a.to_path_buf()).collect();
                        crumbs.reverse();
                        let skip = crumbs.len().saturating_sub(3);
                        if skip > 0 {
                            ui.label(RichText::new("…").color(theme::MUTED));
                        }
                        for (i, c) in crumbs.iter().enumerate().skip(skip) {
                            let label = c
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| c.to_string_lossy().to_string());
                            if label.is_empty() {
                                continue;
                            }
                            if i > skip || skip > 0 {
                                ui.label(RichText::new("›").color(theme::MUTED));
                            }
                            if ui
                                .add(egui::Button::new(RichText::new(label).size(15.0)).frame(false))
                                .clicked()
                            {
                                goto = Some(c.clone());
                            }
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if !recent {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.filter)
                                    .hint_text("Search this folder")
                                    .desired_width(190.0),
                            );
                            let here = self.dir.to_string_lossy().to_string();
                            let pinned = cfg.pinned.contains(&here);
                            let icon = if pinned { Icon::PinFilled } else { Icon::Pin };
                            let tip = if pinned { "Unpin folder" } else { "Pin folder to sidebar" };
                            if kit::button(ui, icon, 28.0, tip, pinned).clicked() {
                                outs.push(if pinned { Out::Unpin(here) } else { Out::Pin(here) });
                            }
                            if ui.button("Play folder").clicked() {
                                outs.push(Out::PlayFolder(self.dir.clone()));
                            }
                        }
                    });
                });
                ui.add_space(8.0);

                if let Some(err) = &self.error {
                    ui.colored_label(theme::DANGER, err);
                }
                if !recent {
                    header(ui, &mut self.sort, &mut self.asc);
                }

                if idxs.is_empty() && self.error.is_none() {
                    ui.add_space(48.0);
                    ui.vertical_centered(|ui| {
                        let msg = if recent {
                            "Nothing played yet"
                        } else if self.filter.is_empty() {
                            "No folders or media files here"
                        } else {
                            "No matches"
                        };
                        ui.label(RichText::new(msg).size(15.0).color(theme::MUTED));
                    });
                    return;
                }

                ui.spacing_mut().item_spacing.y = 0.0;
                let entries = &self.entries;
                let selected = &mut self.selected;
                let play_from = |k: usize| -> Vec<String> {
                    idxs[k..]
                        .iter()
                        .map(|&i| &entries[i])
                        .filter(|x| x.kind != Kind::Dir)
                        .map(|x| x.path.to_string_lossy().to_string())
                        .collect()
                };
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show_rows(ui, ROW_H, idxs.len(), |ui, range| {
                        for k in range {
                            let e = &entries[idxs[k]];
                            let is_playing = e.kind != Kind::Dir
                                && !playing.is_empty()
                                && e.path.to_string_lossy() == playing;
                            let is_sel = selected.as_ref() == Some(&e.path);
                            let resp = row(ui, e, is_playing, is_sel);
                            if resp.clicked() {
                                if e.kind == Kind::Dir {
                                    goto = Some(e.path.clone());
                                } else {
                                    *selected = Some(e.path.clone());
                                }
                            }
                            if resp.double_clicked() && e.kind != Kind::Dir {
                                outs.push(Out::Play(play_from(k)));
                            }
                            resp.context_menu(|ui| {
                                if e.kind == Kind::Dir {
                                    if ui.button("Open").clicked() {
                                        goto = Some(e.path.clone());
                                        ui.close_menu();
                                    }
                                    if ui.button("Play all in folder").clicked() {
                                        outs.push(Out::PlayFolder(e.path.clone()));
                                        ui.close_menu();
                                    }
                                    if ui.button("Pin to sidebar").clicked() {
                                        outs.push(Out::Pin(e.path.to_string_lossy().to_string()));
                                        ui.close_menu();
                                    }
                                } else {
                                    if ui.button("Play").clicked() {
                                        outs.push(Out::Play(play_from(k)));
                                        ui.close_menu();
                                    }
                                    if ui.button("Add to playlist").clicked() {
                                        outs.push(Out::Add(e.path.to_string_lossy().to_string()));
                                        ui.close_menu();
                                    }
                                }
                            });
                        }
                    });
            });

        if want_recent {
            self.load_recent(cfg);
        } else if let Some(p) = goto {
            self.go(p);
        }
        outs
    }
}
