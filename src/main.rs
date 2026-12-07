//! Rust GUI launcher for the Fight Night Round 3 Xbox 360 recomp. Work: djultra64.

mod cheats;
mod hotkey;
mod install;
mod payload;
mod settings;
mod update;

use eframe::egui;
use install::{extract_payload, install_iso, launch_game, default_user_data, Paths, Shared};
use settings::{Settings, ACTION_NAMES, FAMILIES, FIXED_FRAME_RATE, FILTERS, FXAA, RESOLUTIONS};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const FNR3_BODY_TTF: &[u8] = include_bytes!("../assets/fnr3_body.ttf");
const FNR3_TITLE_TTF: &[u8] = include_bytes!("../assets/fnr3_title.ttf");
const FNR3_BACKGROUND_RGBA: &[u8] = include_bytes!("../assets/fnr3_menu_bg.rgba");
const FNR3_BACKGROUND_SIZE: [usize; 2] = [1280, 720];

const FNR3_PANEL: egui::Color32 = egui::Color32::from_rgba_premultiplied(15, 10, 9, 228);
const FNR3_FIELD: egui::Color32 = egui::Color32::from_rgb(0x21, 0x16, 0x11);
const FNR3_TEXT: egui::Color32 = egui::Color32::from_rgb(0xCF, 0xBA, 0x91);
const FNR3_BRIGHT: egui::Color32 = egui::Color32::from_rgb(0xF2, 0xE6, 0xCB);
const FNR3_GOLD: egui::Color32 = egui::Color32::from_rgb(0xC2, 0x96, 0x30);
const FNR3_GOLD_DIM: egui::Color32 = egui::Color32::from_rgb(0x54, 0x44, 0x2E);
const FNR3_EMBER: egui::Color32 = egui::Color32::from_rgb(0x3E, 0x19, 0x07);
const FNR3_EMBER_HOT: egui::Color32 = egui::Color32::from_rgb(0x6A, 0x1B, 0x06);

fn title_font(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("FNR3 Title".into()))
}

fn fnr3_font_definitions() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "FNR3 Body".to_owned(),
        egui::FontData::from_static(FNR3_BODY_TTF),
    );
    fonts.font_data.insert(
        "FNR3 Title".to_owned(),
        egui::FontData::from_static(FNR3_TITLE_TTF),
    );
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        if let Some(list) = fonts.families.get_mut(&family) {
            list.insert(0, "FNR3 Body".to_owned());
        }
    }
    fonts.families.insert(
        egui::FontFamily::Name("FNR3 Title".into()),
        vec!["FNR3 Title".to_owned(), "FNR3 Body".to_owned()],
    );
    fonts
}

fn fnr3_visuals() -> egui::Visuals {
    use egui::style::WidgetVisuals;
    use egui::{Color32, Rounding, Stroke, Visuals};

    let widget = |bg: Color32, weak: Color32, stroke: Color32, fg: Color32| WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: weak,
        bg_stroke: Stroke::new(1.0_f32, stroke),
        fg_stroke: Stroke::new(1.0_f32, fg),
        rounding: Rounding::same(2.0_f32),
        expansion: 0.0,
    };

    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.override_text_color = None;
    visuals.window_fill = FNR3_PANEL;
    visuals.panel_fill = FNR3_PANEL;
    visuals.faint_bg_color = FNR3_FIELD;
    visuals.extreme_bg_color = Color32::from_rgb(0x07, 0x05, 0x06);
    visuals.code_bg_color = FNR3_FIELD;
    visuals.hyperlink_color = FNR3_GOLD;
    visuals.warn_fg_color = FNR3_GOLD;
    visuals.error_fg_color = Color32::from_rgb(0xB5, 0x36, 0x1E);
    visuals.window_rounding = Rounding::same(2.0_f32);
    visuals.menu_rounding = Rounding::same(2.0_f32);
    visuals.window_stroke = Stroke::new(1.0_f32, FNR3_GOLD_DIM);
    visuals.selection.bg_fill = FNR3_EMBER_HOT;
    visuals.selection.stroke = Stroke::new(1.0_f32, FNR3_GOLD);
    visuals.widgets.noninteractive = widget(FNR3_FIELD, FNR3_FIELD, FNR3_GOLD_DIM, FNR3_TEXT);
    visuals.widgets.inactive = widget(FNR3_FIELD, FNR3_FIELD, FNR3_GOLD_DIM, FNR3_TEXT);
    visuals.widgets.hovered = widget(
        FNR3_EMBER,
        Color32::from_rgb(0x56, 0x29, 0x09),
        FNR3_GOLD,
        FNR3_BRIGHT,
    );
    visuals.widgets.active = widget(
        FNR3_EMBER_HOT,
        Color32::from_rgb(0x91, 0x39, 0x0B),
        FNR3_GOLD,
        FNR3_BRIGHT,
    );
    visuals.widgets.open = visuals.widgets.hovered;
    visuals
}

fn apply_fnr3_theme(ctx: &egui::Context) {
    ctx.set_fonts(fnr3_font_definitions());
    ctx.set_visuals(fnr3_visuals());
    let mut style = (*ctx.style()).clone();
    style
        .text_styles
        .insert(egui::TextStyle::Small, egui::FontId::new(12.0_f32, egui::FontFamily::Proportional));
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::new(14.0_f32, egui::FontFamily::Proportional));
    style.text_styles.insert(
        egui::TextStyle::Button,
        egui::FontId::new(15.0_f32, egui::FontFamily::Proportional),
    );
    style.text_styles.insert(egui::TextStyle::Heading, title_font(22.0_f32));
    ctx.set_style(style);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuTab {
    Game,
    Graphics,
    Controls,
    Fixes,
}

impl MenuTab {
    fn title(self) -> &'static str {
        match self {
            Self::Game => "DISC / GAME DATA",
            Self::Graphics => "GRAPHICS",
            Self::Controls => "CONTROLS",
            Self::Fixes => "LAUNCHER FIXES",
        }
    }

    fn subtitle(self) -> &'static str {
        match self {
            Self::Game => "ISO verification and extracted game files",
            Self::Graphics => "720p only · 30 FPS · safe filtering",
            Self::Controls => "Controller family and button mapping",
            Self::Fixes => "CachyOS / KDE compatibility options",
        }
    }
}

fn paint_panel(ui: &egui::Ui, rect: egui::Rect, accent: bool) {
    let painter = ui.painter();
    let rounding = egui::Rounding::same(2.0_f32);
    painter.rect_filled(rect, rounding, FNR3_PANEL);
    painter.rect_stroke(rect, rounding, egui::Stroke::new(1.0_f32, FNR3_GOLD_DIM));
    if accent {
        let accent_rect = egui::Rect::from_min_size(
            rect.min,
            egui::vec2(rect.width().min(220.0_f32), 3.0_f32),
        );
        painter.rect_filled(accent_rect, egui::Rounding::same(0.0_f32), FNR3_GOLD);
    }
}

fn subheading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(6.0_f32);
    ui.label(egui::RichText::new(text).size(13.0_f32).color(FNR3_GOLD));
    ui.add_space(2.0_f32);
}

fn menu_button(ui: &mut egui::Ui, label: &str, selected: bool, width: f32) -> bool {
    let fill = if selected {
        FNR3_EMBER_HOT
    } else {
        egui::Color32::from_rgba_premultiplied(0, 0, 0, 0)
    };
    let stroke = egui::Stroke::new(
        1.0_f32,
        if selected {
            FNR3_GOLD
        } else {
            FNR3_GOLD_DIM
        },
    );
    let button = egui::Button::new(
        egui::RichText::new(label)
            .size(15.0_f32)
            .color(if selected { FNR3_BRIGHT } else { FNR3_TEXT }),
    )
    .fill(fill)
    .stroke(stroke)
    .min_size(egui::vec2(width, 42.0_f32));
    ui.add(button).clicked()
}

#[derive(Clone, Debug, Default)]
struct UpdateState {
    checking: bool,
    available: Option<update::UpdateInfo>,
    message: Option<String>,
    error: Option<String>,
    installing: bool,
}

#[derive(Clone, Debug, Default)]
struct CheatState {
    message: Option<String>,
    error: Option<String>,
    selected_backup: Option<usize>,
    selected_save: Option<usize>,
    diff_text: Option<String>,
}

struct LauncherApp {
    settings: Settings,
    shared: Shared,
    iso_text: String,
    data_text: String,
    tab: MenuTab,
    background: Option<egui::TextureHandle>,
    update: Arc<Mutex<UpdateState>>,
    cheats: CheatState,
}

impl LauncherApp {
    fn new() -> Self {
        let settings = Settings::load(&default_user_data());
        let paths = Paths::resolve(&settings);
        if let Err(error) = extract_payload(&paths) {
            eprintln!("payload extraction failed: {error}");
        }
        let iso_text = settings
            .iso_path
            .as_deref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let data_text = settings
            .game_data_root
            .as_deref()
            .unwrap_or(&paths.game_data)
            .to_string_lossy()
            .to_string();
        let app = Self {
            settings,
            shared: Shared::new(),
            iso_text,
            data_text,
            tab: MenuTab::Game,
            background: None,
            update: Arc::new(Mutex::new(UpdateState::default())),
            cheats: CheatState::default(),
        };
        app.check_for_update(false);
        app
    }

    fn check_for_update(&self, manual: bool) {
        let update = self.update.clone();
        if let Ok(mut st) = update.lock() {
            if st.checking || st.installing { return; }
            st.checking = true;
            st.error = None;
            if manual { st.message = Some("Checking for updates...".into()); }
        }
        std::thread::spawn(move || {
            let result = update::check_latest();
            if let Ok(mut st) = update.lock() {
                st.checking = false;
                match result {
                    Ok(Some(info)) => {
                        st.message = Some(format!("Update available: {}", info.tag));
                        st.error = None;
                        st.available = Some(info);
                    }
                    Ok(None) => {
                        st.available = None;
                        st.message = if manual { Some("You have the latest version.".into()) } else { st.message.clone() };
                        st.error = None;
                    }
                    Err(err) => {
                        st.error = Some(err);
                        if manual { st.message = None; }
                    }
                }
            }
        });
    }

    fn install_update(&self) {
        let info = {
            let Ok(st) = self.update.lock() else { return; };
            st.available.clone()
        };
        let Some(info) = info else { return; };
        let update = self.update.clone();
        let shared = self.shared.clone();
        if let Ok(mut st) = update.lock() {
            if st.installing { return; }
            st.installing = true;
            st.error = None;
            st.message = Some(format!("Downloading {}...", info.tag));
        }
        std::thread::spawn(move || {
            let tmp = std::env::temp_dir().join(format!("fnr3-launcher-{}", info.tag));
            let result = update::download_update(&info, &tmp).and_then(|_| update::apply_update(&tmp));
            match result {
                Ok(()) => {
                    if let Ok(mut st) = update.lock() {
                        st.message = Some("Update downloaded. Restarting...".into());
                    }
                    std::process::exit(0);
                }
                Err(err) => {
                    if let Ok(mut st) = update.lock() {
                        st.installing = false;
                        st.error = Some(err);
                        st.message = None;
                    }
                    shared.fail("Update failed.".to_string());
                }
            }
        });
    }

    fn sync_paths_from_text(&mut self) {
        if self.iso_text.trim().is_empty() {
            self.settings.iso_path = None;
        } else {
            self.settings.iso_path = Some(PathBuf::from(self.iso_text.trim()));
        }
        if self.data_text.trim().is_empty() {
            self.settings.game_data_root = None;
        } else {
            self.settings.game_data_root = Some(PathBuf::from(self.data_text.trim()));
        }
    }

    fn save(&mut self) {
        self.sync_paths_from_text();
        if let Err(error) = self.settings.save(&default_user_data()) {
            self.shared.fail(error);
        }
    }

    fn open_folder(path: PathBuf) {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }



    fn run_max_money_cheat_for_selected(&mut self, saves: &[cheats::SaveFile]) {
        self.cheats.message = None;
        self.cheats.error = None;
        let Some(index) = self.cheats.selected_save else {
            self.cheats.error = Some("Select a save file first (or use the NIX-only button).".into());
            return;
        };
        let Some(save) = saves.get(index) else {
            self.cheats.error = Some("Selected save no longer exists.".into());
            return;
        };
        match cheats::max_career_money(&save.path) {
            Ok(result) => {
                self.cheats.message = Some(format!(
                    "Set career money from {} to {} at 0x{:X} in {}. Backup: {}",
                    result.old_value,
                    result.new_value,
                    result.offset,
                    save.path.display(),
                    result.backup.display()
                ));
            }
            Err(err) => self.cheats.error = Some(err),
        }
    }

    fn run_max_money_cheat_auto_career(&mut self) {
        self.cheats.message = None;
        self.cheats.error = None;
        let saves = cheats::find_save_files();
        // Auto-detect career save (any boxer name): prefer selected MC02 non-profile save,
        // else largest MC02 non-profile save.
        let selected = self.cheats.selected_save.and_then(|i| saves.get(i).cloned());
        let save = selected
            .filter(|s| s.name != "EA SPORTS FN 3")
            .or_else(|| {
                saves.into_iter()
                    .filter(|s| s.name != "EA SPORTS FN 3" && s.name != "PROFILES")
                    .max_by_key(|s| s.size)
            });
        let Some(save) = save else {
            self.cheats.error = Some("No career save found. Create/load a career boxer save first.".into());
            return;
        };
        match cheats::max_career_money(&save.path) {
            Ok(result) => {
                self.cheats.message = Some(format!(
                    "Set career money from {} to {} at 0x{:X} in {}. Backup: {}",
                    result.old_value,
                    result.new_value,
                    result.offset,
                    save.path.display(),
                    result.backup.display()
                ));
            }
            Err(err) => self.cheats.error = Some(err),
        }
    }

    fn run_restore_backup(&mut self, backups: &[cheats::BackupEntry]) {
        self.cheats.message = None;
        self.cheats.error = None;
        let Some(index) = self.cheats.selected_backup else {
            self.cheats.error = Some("Select a backup to restore first.".into());
            return;
        };
        let Some(entry) = backups.get(index) else {
            self.cheats.error = Some("Selected backup no longer exists. Re-open the tab or pick another backup.".into());
            return;
        };
        match cheats::restore_backup(entry) {
            Ok(()) => {
                self.cheats.message = Some(format!(
                    "Restored {} from backup {}",
                    entry.original_path.display(),
                    entry.backup_path.display()
                ));
            }
            Err(err) => self.cheats.error = Some(err),
        }
    }

    fn run_restore_latest(&mut self, save_name: &str) {
        self.cheats.message = None;
        self.cheats.error = None;
        let backups = cheats::list_backups();
        let entry = backups.into_iter().find(|b| b.backup_path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n == save_name || n.starts_with(&format!("{save_name}."))));
        let Some(entry) = entry else {
            self.cheats.error = Some(format!("No backup found for {save_name}. Put a backup in the save's backups/ folder."));
            return;
        };
        match cheats::restore_backup(&entry) {
            Ok(()) => {
                self.cheats.message = Some(format!(
                    "Restored backup {} -> {}",
                    entry.backup_path.display(),
                    entry.original_path.display()
                ));
            }
            Err(err) => self.cheats.error = Some(err),
        }
    }

    fn run_snapshot_save(&mut self, saves: &[cheats::SaveFile]) {
        self.cheats.message = None;
        self.cheats.error = None;
        self.cheats.diff_text = None;
        let Some(index) = self.cheats.selected_save else {
            self.cheats.error = Some("Select a save file first.".into());
            return;
        };
        let Some(save) = saves.get(index) else {
            self.cheats.error = Some("Selected save no longer exists.".into());
            return;
        };
        match cheats::snapshot_save(&save.path) {
            Ok(p) => self.cheats.message = Some(format!("Snapshot saved: {}", p.display())),
            Err(err) => self.cheats.error = Some(err),
        }
    }

    fn run_diff_save(&mut self, saves: &[cheats::SaveFile]) {
        self.cheats.message = None;
        self.cheats.error = None;
        let Some(index) = self.cheats.selected_save else {
            self.cheats.error = Some("Select a save file first.".into());
            return;
        };
        let Some(save) = saves.get(index) else {
            self.cheats.error = Some("Selected save no longer exists.".into());
            return;
        };
        let snapshots = cheats::list_snapshots_for(&save.path);
        let Some(snap) = snapshots.first() else {
            self.cheats.error = Some("No snapshot found for this save. Click 'Snapshot selected save' before making an in-game change.".into());
            return;
        };
        match cheats::diff_snapshot(snap, &save.path, 64) {
            Ok(diffs) => {
                if diffs.is_empty() {
                    self.cheats.diff_text = Some("No differences (save is identical to snapshot).".into());
                } else {
                    let mut lines = Vec::new();
                    lines.push(format!("Snapshot: {}", snap.display()));
                    lines.push(format!("Current:  {}", save.path.display()));
                    lines.push(format!("Changed regions: {}", diffs.len()));
                    for d in &diffs {
                        let before = d.before.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" ");
                        let after = d.after.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" ");
                        lines.push(format!("@0x{:X} ({} bytes)", d.offset, d.before.len().max(d.after.len())));
                        lines.push(format!("  before: {}", before));
                        lines.push(format!("  after:  {}", after));
                        if d.before.len() == 4 && d.after.len() == 4 {
                            let bv = u32::from_be_bytes([d.before[0],d.before[1],d.before[2],d.before[3]]);
                            let av = u32::from_be_bytes([d.after[0],d.after[1],d.after[2],d.after[3]]);
                            lines.push(format!("  BE u32: {} -> {}", bv, av));
                        }
                    }
                    self.cheats.diff_text = Some(lines.join("\n"));
                }
                self.cheats.message = Some("Diff complete.".into());
            }
            Err(err) => self.cheats.error = Some(err),
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let runtime = self
            .shared
            .runtime
            .lock()
            .map(|r| r.clone())
            .unwrap_or_default();
        if runtime.busy || runtime.game_running {
            ctx.request_repaint();
        }
        if self.background.is_none() {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                FNR3_BACKGROUND_SIZE,
                FNR3_BACKGROUND_RGBA,
            );
            self.background = Some(ctx.load_texture(
                "fnr3-menu-background",
                image,
                egui::TextureOptions::LINEAR,
            ));
        }

        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            let rect = ui.max_rect();
            let background = self.background.as_ref().map(|texture| texture.id());
            if let Some(texture) = background {
                ui.painter().image(
                    texture,
                    rect,
                    egui::Rect::from_min_max(
                        egui::pos2(0.0_f32, 0.0_f32),
                        egui::pos2(1.0_f32, 1.0_f32),
                    ),
                    egui::Color32::WHITE,
                );
            }
            ui.painter().rect_filled(
                rect,
                egui::Rounding::same(0.0_f32),
                egui::Color32::from_rgba_premultiplied(0, 0, 0, 118),
            );

            let pad = 18.0_f32;
            let area = rect.shrink(pad);
            let header_height = 94.0_f32;
            let footer_height = 58.0_f32;
            let gap = 12.0_f32;
            let body_height = (area.height() - header_height - footer_height - gap * 2.0).max(120.0_f32);
            let header = egui::Rect::from_min_size(area.min, egui::vec2(area.width(), header_height));
            let body = egui::Rect::from_min_size(
                egui::pos2(area.min.x, header.max.y + gap),
                egui::vec2(area.width(), body_height),
            );
            let footer = egui::Rect::from_min_size(
                egui::pos2(area.min.x, body.max.y + gap),
                egui::vec2(area.width(), footer_height),
            );

            paint_panel(ui, header, true);
            paint_panel(ui, body, false);
            paint_panel(ui, footer, true);

            ui.allocate_new_ui(
                egui::UiBuilder::new().max_rect(header.shrink2(egui::vec2(18.0, 10.0))),
                |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new("FIGHT NIGHT ROUND 3")
                                .font(title_font(26.0_f32))
                                .color(FNR3_BRIGHT),
                        );
                        ui.label(
                            egui::RichText::new("RECOMP LAUNCHER  /  CACHYOS EDITION")
                                .size(11.0_f32)
                                .color(FNR3_GOLD)
                                .extra_letter_spacing(1.5_f32),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if runtime.busy || runtime.game_running {
                            ui.spinner();
                        }
                        ui.label(
                            egui::RichText::new(&runtime.status)
                                .size(13.0_f32)
                                .color(FNR3_BRIGHT),
                        );
                        ui.label(
                            egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .size(11.0_f32)
                                .color(FNR3_GOLD),
                        );
                    });
                });
                {
                    let (checking, installing, available, msg, err) = {
                        let st = self.update.lock().unwrap();
                        (st.checking, st.installing, st.available.clone(), st.message.clone(), st.error.clone())
                    };
                    if available.is_some() || msg.is_some() || err.is_some() || checking || installing {
                        ui.horizontal(|ui| {
                            if let Some(info) = &available {
                                ui.colored_label(FNR3_GOLD, format!("Update available: {} (current v{})", info.tag, env!("CARGO_PKG_VERSION")));
                                if ui.add_enabled(!installing && !runtime.busy && !runtime.game_running, egui::Button::new("Update now")).clicked() {
                                    self.install_update();
                                }
                                if ui.small_button("Release page").clicked() {
                                    let _ = std::process::Command::new("xdg-open").arg(&info.url).spawn();
                                }
                            } else if checking {
                                ui.label(egui::RichText::new("Checking for updates...").size(11.0).color(FNR3_TEXT));
                            }
                            if let Some(msg) = &msg {
                                if available.is_none() { ui.label(egui::RichText::new(msg).size(11.0).color(FNR3_TEXT)); }
                            }
                            if let Some(err) = &err {
                                ui.colored_label(egui::Color32::from_rgb(0xE1, 0x55, 0x3C), err);
                            }
                            if !checking && !installing && available.is_none() {
                                if ui.small_button("Check for updates").clicked() {
                                    self.check_for_update(true);
                                }
                            }
                        });
                    } else {
                        ui.horizontal(|ui| {
                            if ui.small_button("Check for updates").clicked() {
                                self.check_for_update(true);
                            }
                        });
                    }
                }
                if runtime.busy {
                    ui.add(
                        egui::ProgressBar::new(runtime.progress.clamp(0.0, 1.0))
                            .show_percentage()
                            .animate(true),
                    );
                }
                if let Some(error) = &runtime.last_error {
                    ui.colored_label(egui::Color32::from_rgb(0xE1, 0x55, 0x3C), format!("Error: {error}"));
                }
            });

            ui.allocate_new_ui(
                egui::UiBuilder::new().max_rect(body.shrink2(egui::vec2(12.0, 12.0))),
                |ui| {
                ui.horizontal(|ui| {
                    let rail_width = 170.0_f32;
                    ui.allocate_ui_with_layout(
                        egui::vec2(rail_width, ui.available_height()),
                        egui::Layout::top_down(egui::Align::LEFT),
                        |ui| {
                            ui.set_width(rail_width);
                            ui.add_space(4.0_f32);
                            ui.label(
                                egui::RichText::new("MAIN MENU")
                                    .size(11.0_f32)
                                    .color(FNR3_GOLD)
                                    .extra_letter_spacing(1.5_f32),
                            );
                            ui.add_space(8.0_f32);
                            let entries = [
                                (MenuTab::Game, "GAME / ISO"),
                                (MenuTab::Graphics, "GRAPHICS"),
                                (MenuTab::Controls, "CONTROLS"),
                                (MenuTab::Fixes, "LAUNCHER FIXES"),
                            ];
                            for (tab, label) in entries {
                                if menu_button(ui, label, self.tab == tab, rail_width) {
                                    self.tab = tab;
                                }
                                ui.add_space(4.0_f32);
                            }
                            ui.add_space(6.0_f32);
                            ui.separator();
                            ui.label(
                                egui::RichText::new("720p  |  30 FPS")
                                    .size(11.0_f32)
                                    .color(FNR3_GOLD),
                            );
                            ui.label(
                                egui::RichText::new("X11 + RenderDoc fixes")
                                    .size(10.0_f32)
                                    .color(FNR3_TEXT),
                            );
                        },
                    );

                    ui.add_space(12.0_f32);
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(self.tab.title())
                                    .font(title_font(20.0_f32))
                                    .color(FNR3_BRIGHT),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    egui::RichText::new(self.tab.subtitle())
                                        .size(11.0_f32)
                                        .color(FNR3_TEXT),
                                );
                            });
                        });
                        ui.separator();
                        ui.add_space(4.0_f32);
                        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                            match self.tab {
                                MenuTab::Game => {
                                    subheading(ui, "DISC AND GAME DATA");
                                    ui.horizontal(|ui| {
                                        ui.label("ISO:");
                                        ui.text_edit_singleline(&mut self.iso_text);
                                        if ui.button("Browse…").clicked() {
                                            if let Some(path) = rfd::FileDialog::new()
                                                .add_filter("Xbox 360 ISO", &["iso"])
                                                .pick_file()
                                            {
                                                self.iso_text = path.to_string_lossy().to_string();
                                                self.sync_paths_from_text();
                                            }
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        ui.label("Game data:");
                                        ui.text_edit_singleline(&mut self.data_text);
                                        if ui.button("Browse…").clicked() {
                                            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                                self.data_text = path.to_string_lossy().to_string();
                                                self.sync_paths_from_text();
                                            }
                                        }
                                    });
                                    ui.horizontal(|ui| {
                                        let enabled = !runtime.busy && !runtime.game_running;
                                        if ui
                                            .add_enabled(enabled, egui::Button::new("Install / verify from ISO"))
                                            .clicked()
                                        {
                                            self.sync_paths_from_text();
                                            let settings = self.settings.clone();
                                            let paths = Paths::resolve(&settings);
                                            let shared = self.shared.clone();
                                            let iso = settings.iso_path.clone().unwrap_or_default();
                                            std::thread::spawn(move || {
                                                if let Err(error) = install_iso(&iso, &settings, &paths, &shared) {
                                                    shared.fail(error);
                                                }
                                            });
                                        }
                                        if ui.button("Open game-data folder").clicked() {
                                            Self::open_folder(Paths::resolve(&self.settings).game_data);
                                        }
                                    });
                                    ui.small("Supported: USA Xbox 360 disc, verified by SHA-256 before extraction.");
                                }
                                MenuTab::Graphics => {
                                    subheading(ui, "DISPLAY SETTINGS");
                                    egui::Grid::new("graphics_grid")
                                        .num_columns(2)
                                        .spacing([16.0, 6.0])
                                        .show(ui, |ui| {
                                            ui.label("Resolution");
                                            egui::ComboBox::from_id_salt("resolution")
                                                .selected_text(&self.settings.resolution)
                                                .show_ui(ui, |ui| {
                                                    for option in RESOLUTIONS {
                                                        ui.selectable_value(
                                                            &mut self.settings.resolution,
                                                            option.to_string(),
                                                            option,
                                                        );
                                                    }
                                                });
                                            ui.end_row();

                                            ui.label("Frame rate");
                                            {
                                                let unlocked = update::fps60_unlocked();
                                                if unlocked {
                                                    egui::ComboBox::from_id_salt("frame_rate")
                                                        .selected_text(format!("{} FPS", self.settings.frame_rate))
                                                        .show_ui(ui, |ui| {
                                                            for option in settings::FRAME_RATES {
                                                                ui.selectable_value(&mut self.settings.frame_rate, option.to_string(), format!("{option} FPS"));
                                                            }
                                                        });
                                                } else {
                                                    ui.label(format!("{FIXED_FRAME_RATE} FPS (60 FPS locked until main release marks it fixed)"));
                                                    self.settings.frame_rate = "30".into();
                                                }
                                            }
                                            ui.end_row();

                                            ui.label("FXAA");
                                            egui::ComboBox::from_id_salt("fxaa")
                                                .selected_text(&self.settings.fxaa)
                                                .show_ui(ui, |ui| {
                                                    for option in FXAA {
                                                        ui.selectable_value(
                                                            &mut self.settings.fxaa,
                                                            option.to_string(),
                                                            option,
                                                        );
                                                    }
                                                });
                                            ui.end_row();

                                            ui.label("Texture filtering");
                                            egui::ComboBox::from_id_salt("filter")
                                                .selected_text(&self.settings.texture_filter)
                                                .show_ui(ui, |ui| {
                                                    for option in FILTERS {
                                                        ui.selectable_value(
                                                            &mut self.settings.texture_filter,
                                                            option.to_string(),
                                                            option,
                                                        );
                                                    }
                                                });
                                            ui.end_row();

                                            ui.label("Fullscreen");
                                            ui.checkbox(&mut self.settings.fullscreen, "");
                                            ui.end_row();

                                            ui.label("VSync");
                                            ui.label("On (forced by the recomp)");
                                            ui.end_row();
                                        });
                                    ui.small("Graphics changes apply after the next launch.");
                                }
                                MenuTab::Controls => {
                                    subheading(ui, "CONTROLLER");
                                    ui.horizontal(|ui| {
                                        ui.label("Controller family");
                                        egui::ComboBox::from_id_salt("family")
                                            .selected_text(self.settings.input_family.clone())
                                            .show_ui(ui, |ui| {
                                                for option in FAMILIES {
                                                    ui.selectable_value(
                                                        &mut self.settings.input_family,
                                                        option.to_string(),
                                                        option,
                                                    );
                                                }
                                            });
                                    });
                                    subheading(ui, "BUTTON ASSIGNMENTS");
                                    let labels = self.settings.physical_labels().clone();
                                    egui::Grid::new("bindings_grid")
                                        .num_columns(2)
                                        .spacing([16.0, 4.0])
                                        .show(ui, |ui| {
                                            for (action, name) in ACTION_NAMES.iter().enumerate() {
                                                ui.label(*name);
                                                let current = self.settings.bindings[action] as usize;
                                                egui::ComboBox::from_id_salt(("binding", action))
                                                    .width(110.0)
                                                    .selected_text(labels[current])
                                                    .show_ui(ui, |ui| {
                                                        for (physical, label) in labels.iter().enumerate() {
                                                            if ui.selectable_label(current == physical, *label).clicked()
                                                                && current != physical
                                                            {
                                                                self.settings.swap_binding(action, physical);
                                                            }
                                                        }
                                                    });
                                                ui.end_row();
                                            }
                                        });
                                    ui.small("Changing a button swaps it with the action currently using it.");
                                }
                                MenuTab::Fixes => {
                                    subheading(ui, "COMPATIBILITY");
                                    ui.checkbox(
                                        &mut self.settings.force_x11,
                                        "Force X11/XWayland backend (fixes invisible Wayland window)",
                                    );
                                    ui.checkbox(
                                        &mut self.settings.disable_renderdoc,
                                        "Disable RenderDoc capture overlay",
                                    );
                                    ui.checkbox(
                                        &mut self.settings.auto_hide_cursor,
                                        "Auto-hide mouse cursor after 2 seconds idle",
                                    );
                                    ui.small("Python 3.12+ is still used for the project's verified asset preparation.");

                                    subheading(ui, "CAREER CHEATS (EXPERIMENTAL)");
                                    ui.small("Edits local FNR3 saves. Close the game before using. Always keep a backup.");
ui.small("Money cheat only (stable). Works with any save name/profile (save picker scans MC02 files). Xbox 360 MC02: money supported using confirmed layout (career MC02 @0x1A8, profile MC02 @0x168) + MC02 rehash + backup. PS3/RPCS3 raw PROFILES: money supported (confirmed offset).");
                                    if ui.button("Max career money (selected save / any profile name)").clicked() {
                                        let saves = cheats::find_save_files();
                                        self.run_max_money_cheat_for_selected(&saves);
                                    }
                                    if ui.button("Max career money (auto-detect career save)").clicked() {
                                        self.run_max_money_cheat_auto_career();
                                    }
                                    ui.small("Use Restore selected backup to undo a bad edit. Backups are also made automatically before edits.");
                                    let backups = cheats::list_backups();
                                    ui.small(format!("Backups found: {}", backups.len()));
                                    if ui.button("Restore latest NIX backup").clicked() {
                                        self.run_restore_latest("NIX");
                                    }
                                    if ui.button("Restore latest EA SPORTS FN 3 backup").clicked() {
                                        self.run_restore_latest("EA SPORTS FN 3");
                                    }
                                    if ui.button("Restore latest PROFILES backup").clicked() {
                                        self.run_restore_latest("PROFILES");
                                    }
                                    egui::ComboBox::from_id_salt("backup_select")
                                        .selected_text(self.cheats.selected_backup
                                            .and_then(|i| backups.get(i))
                                            .and_then(|b| b.backup_path.file_name().and_then(|n| n.to_str()))
                                            .unwrap_or("Select backup"))
                                        .show_ui(ui, |ui| {
                                            for (i, b) in backups.iter().enumerate() {
                                                let label = b.backup_path.file_name().and_then(|n| n.to_str()).unwrap_or("backup");
                                                if ui.selectable_label(self.cheats.selected_backup == Some(i), label).clicked() {
                                                    self.cheats.selected_backup = Some(i);
                                                }
                                            }
                                        });
                                    if ui.button("Restore selected backup").clicked() {
                                        self.run_restore_backup(&backups);
                                    }
                                    ui.small("Restore copies the selected backup over the current save (and makes a safety backup of the current file first).");

                                    ui.add_space(8.0);
                                    subheading(ui, "SAVE DIFF (for finding real Xbox offsets)");
                                    ui.small("No Xenia needed: 1) select save 2) Snapshot 3) change ONE thing in-game and save 4) Diff. Send me the diff text.");
                                    let saves = cheats::find_save_files();
                                    egui::ComboBox::from_id_salt("save_select_diff")
                                        .selected_text(self.cheats.selected_save
                                            .and_then(|i| saves.get(i))
                                            .map(|s| format!("{} ({})", s.name, s.path.display()))
                                            .unwrap_or_else(|| "Select save file".to_string()))
                                        .show_ui(ui, |ui| {
                                            for (i, save) in saves.iter().enumerate() {
                                                let label = format!("{} ({})", save.name, save.path.display());
                                                if ui.selectable_label(self.cheats.selected_save == Some(i), label).clicked() {
                                                    self.cheats.selected_save = Some(i);
                                                }
                                            }
                                        });
                                    ui.horizontal(|ui| {
                                        if ui.button("Snapshot selected save").clicked() {
                                            self.run_snapshot_save(&saves);
                                        }
                                        if ui.button("Diff selected save vs snapshot").clicked() {
                                            self.run_diff_save(&saves);
                                        }
                                    });
                                    if let Some(diff) = &self.cheats.diff_text {
                                        ui.add_space(4.0);
                                        egui::ScrollArea::vertical().max_height(180.0).id_salt("diff_scroll").show(ui, |ui| {
                                            ui.add(egui::TextEdit::multiline(&mut diff.as_str()).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
                                        });
                                        ui.small("Tip: copy this text and send it to me.");
                                    }

                                    if let Some(msg) = &self.cheats.message {
                                        ui.colored_label(FNR3_GOLD, msg);
                                    }
                                    if let Some(err) = &self.cheats.error {
                                        ui.colored_label(egui::Color32::from_rgb(0xE1, 0x55, 0x3C), err);
                                    }
                                    if ui.button("Open save folder").clicked() {
                                        Self::open_folder(cheats::default_save_root().join("B13EBABEBABEBABE"));
                                    }
                                }
                            }
                        });
                    });
                });
            });

            ui.allocate_new_ui(
                egui::UiBuilder::new().max_rect(footer.shrink2(egui::vec2(18.0, 8.0))),
                |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("MAIN EVENT")
                            .size(11.0_f32)
                            .color(FNR3_GOLD)
                            .extra_letter_spacing(1.5_f32),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if runtime.game_running && ui.button("Stop game").clicked() {
                            self.shared.kill_children();
                        }
                        let can_launch = !runtime.busy && !runtime.game_running;
                        if ui
                            .add_enabled(can_launch, egui::Button::new("Launch game"))
                            .clicked()
                        {
                            self.save();
                            let settings = self.settings.clone();
                            let paths = Paths::resolve(&settings);
                            let shared = self.shared.clone();
                            std::thread::spawn(move || {
                                if let Err(error) = launch_game(settings, paths, shared.clone()) {
                                    shared.fail(error);
                                }
                            });
                        }
                        if ui.button("Save settings").clicked() {
                            self.save();
                        }
                    });
                });
            });
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save();
        self.shared.kill_children();
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        LauncherApp::update(self, ctx, frame);
    }
}

fn main() -> eframe::Result<()> {
    if std::env::args().any(|arg| arg == "--hotkey-test") {
        let shared = Shared::new();
        if let Ok(mut runtime) = shared.runtime.lock() {
            runtime.game_running = true;
            runtime.status = "Waiting for F12".into();
        }
        hotkey::spawn_f12_watcher(shared.clone());
        while shared
            .runtime
            .lock()
            .map(|runtime| runtime.game_running)
            .unwrap_or(false)
        {
            std::thread::sleep(Duration::from_millis(100));
        }
        println!("F12 detected");
        return Ok(());
    }

    if std::env::args().any(|arg| arg == "--game-test") {
        let settings = Settings::load(&default_user_data());
        let paths = Paths::resolve(&settings);
        let shared = Shared::new();
        println!("Launching game for F12 test…");
        if let Err(error) = launch_game(settings, paths, shared.clone()) {
            eprintln!("Game test failed: {error}");
        } else {
            println!("Game exited after F12");
        }
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([920.0, 780.0])
            .with_min_inner_size([700.0, 520.0]),
        ..Default::default()
    };
    eframe::run_native(
        "FNR3 Recomp Launcher",
        options,
        Box::new(|cc| {
            apply_fnr3_theme(&cc.egui_ctx);
            Ok(Box::new(LauncherApp::new()))
        }),
    )
}
