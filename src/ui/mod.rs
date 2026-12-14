//! Main application window: drag-and-drop tabs, options, settings, and active job list.

pub mod icon;
mod widgets;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use eframe::egui::{
    self, vec2, Align, Align2, Color32, CornerRadius, Frame, Layout, Margin, RichText, Sense, Ui,
};

use crate::archive;
use crate::jobs::{self, Job, State};
use crate::platform::{self, services};
use crate::settings::{Format, SaveLocation, Settings, LEVELS};
use widgets::{
    app_icon, badge, bold, card, chip, divider, drop_zone, palette, primary_button, progress_bar,
    secondary_button, section_title, segmented, setup_fonts, toggle_row, Palette, ACCENT, GREEN, RED,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Compress,
    Extract,
    Settings,
}

impl Tab {
    pub fn from_arg(s: &str) -> Option<Self> {
        match s {
            "compress" => Some(Self::Compress),
            "extract" => Some(Self::Extract),
            "settings" => Some(Self::Settings),
            _ => None,
        }
    }
}

pub struct App {
    settings: Settings,
    saved_json: String,
    tab: Tab,
    password: String,
    show_password: bool,
    jobs: Vec<Job>,
    registered: bool,
    menu_message: Option<(bool, String)>,
    screenshot: Option<ScreenshotState>,
}

struct ScreenshotState {
    path: PathBuf,
    frames: u32,
    requested: bool,
    saved: Arc<AtomicBool>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, initial_tab: Tab, screenshot: Option<PathBuf>) -> Self {
        setup_fonts(&cc.egui_ctx);
        let settings = Settings::load();
        let saved_json = serde_json::to_string(&settings).unwrap_or_default();
        App {
            settings,
            saved_json,
            tab: initial_tab,
            password: String::new(),
            show_password: false,
            jobs: Vec::new(),
            registered: {
                if screenshot.is_none() {
                    services::repair_if_needed();
                }
                services::is_registered()
            },
            menu_message: None,
            screenshot: screenshot.map(|path| ScreenshotState {
                path,
                frames: 0,
                requested: false,
                saved: Arc::new(AtomicBool::new(false)),
            }),
        }
    }

    fn save_settings_if_changed(&mut self) {
        let now = serde_json::to_string(&self.settings).unwrap_or_default();
        if now != self.saved_json {
            self.settings.save();
            self.saved_json = now;
        }
    }

    fn ask_dir_if_needed(&self, near: &[PathBuf]) -> Result<Option<PathBuf>, ()> {
        if self.settings.save_location != SaveLocation::AskEachTime {
            return Ok(None);
        }
        let mut dialog = rfd::FileDialog::new().set_title("어디에 저장할까요?");
        if let Some(dir) = near.first().and_then(|p| p.parent()) {
            dialog = dialog.set_directory(dir);
        }
        dialog.pick_folder().map(Some).ok_or(())
    }

    fn start_compress(&mut self, ctx: &egui::Context, inputs: Vec<PathBuf>) {
        if inputs.is_empty() {
            return;
        }
        let Ok(dir) = self.ask_dir_if_needed(&inputs) else { return };
        let password = Some(self.password.clone()).filter(|p| !p.is_empty());
        for work in jobs::plan_compress(&inputs, &self.settings, dir.as_deref()) {
            let c = ctx.clone();
            self.jobs.push(jobs::spawn(work, self.settings.clone(), password.clone(), move || c.request_repaint()));
        }
    }

    fn start_extract(&mut self, ctx: &egui::Context, archives: Vec<PathBuf>) {
        if archives.is_empty() {
            return;
        }
        let Ok(dir) = self.ask_dir_if_needed(&archives) else { return };
        let password = Some(self.password.clone()).filter(|p| !p.is_empty());
        for work in jobs::plan_extract(&archives, &self.settings, dir.as_deref()) {
            let c = ctx.clone();
            self.jobs.push(jobs::spawn(work, self.settings.clone(), password.clone(), move || c.request_repaint()));
        }
    }

    fn handle_drop(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if dropped.is_empty() {
            return;
        }
        match self.tab {
            Tab::Extract => self.start_extract(ctx, dropped),
            Tab::Compress => self.start_compress(ctx, dropped),
            Tab::Settings => {
                let (archives, others): (Vec<_>, Vec<_>) = dropped.into_iter().partition(|p| archive::looks_like_archive(p));
                self.start_extract(ctx, archives);
                self.start_compress(ctx, others);
            }
        }
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.screenshot else { return };
        ctx.request_repaint();
        shot.frames += 1;
        if shot.saved.load(Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if shot.frames >= 120 && !shot.requested {
            shot.requested = true;
            let path = shot.path.clone();
            let saved = shot.saved.clone();
            let c = ctx.clone();
            ctx.request_screenshot(move |image| {
                let [w, h] = image.size;
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Some(img) = image::RgbaImage::from_raw(w as u32, h as u32, image.as_raw().to_vec()) {
                    if let Err(e) = img.save(&path) {
                        eprintln!("could not save screenshot: {e}");
                    }
                }
                saved.store(true, Ordering::SeqCst);
                c.request_repaint();
            });
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_screenshot(ctx);
        self.handle_drop(ctx);
        if self.jobs.iter().any(|j| matches!(j.state(), State::Running)) {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        self.save_settings_if_changed();
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let dark = ui.visuals().dark_mode;
        let pal = palette(dark);
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default()
            .frame(Frame::new().fill(pal.bg).inner_margin(Margin::symmetric(22, 18)))
            .show(ui, |ui| {
                ui.visuals_mut().override_text_color = Some(pal.text);
                self.header(ui, &pal);
                ui.add_space(10.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    match self.tab {
                        Tab::Compress => self.compress_tab(ui, &ctx, &pal),
                        Tab::Extract => self.extract_tab(ui, &ctx, &pal),
                        Tab::Settings => self.settings_tab(ui, &pal),
                    }
                    self.jobs_list(ui, &ctx, &pal);
                    ui.add_space(8.0);
                });
            });
    }
}

impl App {
    fn header(&mut self, ui: &mut Ui, pal: &Palette) {
        ui.horizontal(|ui| {
            app_icon(ui, 40.0);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(platform::APP_NAME).font(bold(21.0)).color(pal.text));
                ui.label(RichText::new("끌어다 놓으면 바로 압축하고 풀어요").size(12.5).color(pal.sub));
            });
        });
        ui.add_space(12.0);
        let tabs = [(Tab::Compress, "압축하기"), (Tab::Extract, "풀기"), (Tab::Settings, "설정")];
        let mut chosen = self.tab;
        segmented(ui, pal, &tabs, &mut chosen, 32.0, 14.0);
        self.tab = chosen;
    }

    fn compress_tab(&mut self, ui: &mut Ui, ctx: &egui::Context, pal: &Palette) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if drop_zone(ui, pal, hovering, "파일이나 폴더를 여기에 끌어다 놓으세요", "또는 눌러서 파일 고르기").clicked() {
            if let Some(files) = rfd::FileDialog::new().set_title("압축할 파일 고르기").pick_files() {
                self.start_compress(ctx, files);
            }
        }
        ui.add_space(12.0);
        card(ui, pal, |ui| {
            section_title(ui, pal, "형식");
            ui.horizontal_wrapped(|ui| {
                for f in Format::ALL {
                    if chip(ui, pal, f.label(), self.settings.format == f).clicked() {
                        self.settings.format = f;
                    }
                }
            });
            ui.label(RichText::new(self.settings.format.hint()).size(12.0).color(pal.sub));
            ui.add_space(6.0);
            section_title(ui, pal, "압축 정도");
            let levels: Vec<(usize, &str)> = LEVELS.iter().enumerate().map(|(i, l)| (i, l.0)).collect();
            let mut level = self.settings.level;
            segmented(ui, pal, &levels, &mut level, 28.0, 12.0);
            self.settings.level = level;
            ui.add_space(6.0);
            section_title(ui, pal, "비밀번호 (선택)");
            if self.settings.format.supports_password() {
                self.password_row(ui, pal, "비워 두면 비밀번호 없이 만들어요");
                if !self.password.is_empty() {
                    match self.settings.format {
                        Format::Zip => {
                            toggle_row(
                                ui,
                                pal,
                                "AES-256 강한 암호 쓰기",
                                "윈도우 기본 탐색기에서는 열리지 않아요",
                                &mut self.settings.zip_aes,
                            );
                        }
                        Format::SevenZ => {
                            toggle_row(
                                ui,
                                pal,
                                "파일 이름까지 숨기기",
                                "비밀번호 없이는 안에 든 이름도 안 보여요",
                                &mut self.settings.encrypt_file_names,
                            );
                        }
                        _ => {}
                    }
                }
            } else {
                ui.label(RichText::new("이 형식은 비밀번호를 걸 수 없어요 (ZIP이나 7Z를 고르세요)").size(12.0).color(pal.sub));
            }
        });
        ui.add_space(10.0);
        card(ui, pal, |ui| {
            toggle_row(
                ui,
                pal,
                "윈도우에서 이름 안 깨지게",
                "한글 이름을 윈도우 방식으로 저장하고, 못 쓰는 글자는 바꿔요",
                &mut self.settings.windows_safe_names,
            );
            divider(ui, pal);
            toggle_row(
                ui,
                pal,
                "맥 전용 숨김 파일 빼기",
                ".DS_Store, ._파일, __MACOSX 를 넣지 않아요",
                &mut self.settings.exclude_mac_junk,
            );
            divider(ui, pal);
            toggle_row(ui, pal, "항목마다 따로 압축", "여러 개를 놓으면 하나씩 따로 만들어요", &mut self.settings.separate_items);
        });
    }

    fn extract_tab(&mut self, ui: &mut Ui, ctx: &egui::Context, pal: &Palette) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if drop_zone(ui, pal, hovering, "압축 파일을 여기에 끌어다 놓으세요", "또는 눌러서 압축 파일 고르기").clicked() {
            if let Some(files) = rfd::FileDialog::new()
                .set_title("풀 압축 파일 고르기")
                .add_filter("압축 파일", &["zip", "7z", "rar", "tar", "gz", "tgz", "bz2", "tbz", "tbz2", "xz", "txz", "zipx", "cbz"])
                .pick_files()
            {
                self.start_extract(ctx, files);
            }
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for f in ["ZIP", "7Z", "RAR", "TAR", "GZ", "BZ2", "XZ"] {
                badge(ui, pal, f);
            }
        });
        ui.add_space(10.0);
        card(ui, pal, |ui| {
            section_title(ui, pal, "비밀번호 (선택)");
            self.password_row(ui, pal, "필요하면 풀 때 다시 물어봐요");
            ui.add_space(4.0);
            toggle_row(ui, pal, "다 풀면 Finder에서 보여 주기", "", &mut self.settings.show_after_extract);
            divider(ui, pal);
            toggle_row(ui, pal, "다 풀면 압축 파일은 휴지통으로", "", &mut self.settings.trash_after_extract);
        });
        ui.add_space(4.0);
        ui.label(
            RichText::new("윈도우에서 만든 압축 파일의 한글 이름도 바르게 풀어요. __MACOSX 폴더는 풀지 않아요.")
                .size(12.0)
                .color(pal.sub),
        );
    }

    fn settings_tab(&mut self, ui: &mut Ui, pal: &Palette) {
        card(ui, pal, |ui| {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                let color = if self.registered { GREEN } else { pal.sub };
                ui.painter().circle_filled(dot.center(), 5.0, color);
                ui.label(RichText::new("마우스 오른쪽 클릭 메뉴").font(bold(15.0)));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let text = if self.registered { "등록됨" } else { "등록 안 됨" };
                    ui.label(RichText::new(text).size(12.5).color(color));
                });
            });
            ui.label(
                RichText::new("Finder에서 파일을 오른쪽 클릭하고 [빠른 동작] 안을 보면 \"뚝딱 압축하기\", \"뚝딱 여기에 풀기\"가 보여요. 처음 등록한 뒤에는 [Finder 다시 시작]을 한 번 눌러야 보여요.")
                    .size(12.5)
                    .color(pal.sub),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if self.registered {
                    if secondary_button(ui, pal, "메뉴에서 빼기").clicked() {
                        self.menu_message = Some(match services::unregister() {
                            Ok(()) => (true, "오른쪽 클릭 메뉴에서 뺐어요".into()),
                            Err(e) => (false, format!("빼지 못했어요: {e}")),
                        });
                    }
                    if secondary_button(ui, pal, "다시 등록").clicked() {
                        self.menu_message = Some(register_message());
                    }
                    if secondary_button(ui, pal, "Finder 다시 시작").clicked() {
                        services::restart_finder();
                        self.menu_message = Some((true, "Finder를 다시 시작했어요. 이제 오른쪽 클릭해 보세요".into()));
                    }
                } else if primary_button(ui, "오른쪽 클릭 메뉴에 등록").clicked() {
                    self.menu_message = Some(register_message());
                }
            });
            self.registered = services::is_registered();
            if let Some((ok, msg)) = &self.menu_message {
                ui.label(RichText::new(msg).size(12.5).color(if *ok { GREEN } else { RED }));
            }
        });
        ui.add_space(10.0);
        card(ui, pal, |ui| {
            section_title(ui, pal, "저장할 곳");
            let loc = self.settings.save_location.clone();
            if ui.radio(loc == SaveLocation::NextToOriginal, "원래 파일 옆").clicked() {
                self.settings.save_location = SaveLocation::NextToOriginal;
            }
            if ui.radio(loc == SaveLocation::AskEachTime, "매번 물어보기").clicked() {
                self.settings.save_location = SaveLocation::AskEachTime;
            }
            ui.horizontal(|ui| {
                let label = match &loc {
                    SaveLocation::Folder(p) => format!("정한 폴더: {}", p.file_name().unwrap_or_default().to_string_lossy()),
                    _ => "정한 폴더".to_string(),
                };
                if ui.radio(matches!(loc, SaveLocation::Folder(_)), label).clicked() {
                    if let Some(dir) = rfd::FileDialog::new().set_title("저장할 폴더 고르기").pick_folder() {
                        self.settings.save_location = SaveLocation::Folder(dir);
                    }
                }
            });
        });
        ui.add_space(10.0);
        card(ui, pal, |ui| {
            section_title(ui, pal, "압축한 뒤");
            toggle_row(ui, pal, "Finder에서 보여 주기", "", &mut self.settings.show_after_compress);
            divider(ui, pal);
            toggle_row(ui, pal, "원래 파일은 휴지통으로", "", &mut self.settings.trash_after_compress);
            divider(ui, pal);
            toggle_row(ui, pal, "끝나면 소리 내기", "", &mut self.settings.play_sound);
        });
        ui.add_space(10.0);
        card(ui, pal, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for f in ["광고 없음", "업데이트 확인 없음", "인터넷 연결 안 함"] {
                    badge(ui, pal, f);
                }
            });
            ui.label(
                RichText::new("설정 탭에 파일을 놓으면 압축 파일은 풀고, 나머지는 압축해요.").size(12.0).color(pal.sub),
            );
        });
    }

    fn password_row(&mut self, ui: &mut Ui, pal: &Palette, hint: &str) {
        ui.horizontal(|ui| {
            let w = ui.available_width() - 44.0;
            Frame::new()
                .fill(pal.bg)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.password)
                            .password(!self.show_password)
                            .hint_text(hint)
                            .frame(egui::Frame::NONE)
                            .desired_width(w - 20.0),
                    );
                });
            let eye = if self.show_password { "숨김" } else { "보기" };
            if ui.add(egui::Button::new(RichText::new(eye).size(12.0)).frame(false)).clicked() {
                self.show_password = !self.show_password;
            }
        });
    }

    fn jobs_list(&mut self, ui: &mut Ui, ctx: &egui::Context, pal: &Palette) {
        if self.jobs.is_empty() {
            return;
        }
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("작업").font(bold(15.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let finished = self.jobs.iter().any(|j| !matches!(j.state(), State::Running | State::NeedPassword { .. }));
                if finished && ui.add(egui::Button::new(RichText::new("끝난 작업 지우기").size(12.0)).frame(false)).clicked() {
                    self.jobs.retain(|j| matches!(j.state(), State::Running | State::NeedPassword { .. }));
                }
            });
        });
        let mut retry: Option<(usize, String)> = None;
        for (index, job) in self.jobs.iter_mut().enumerate().rev() {
            card(ui, pal, |ui| {
                let state = job.state();
                ui.horizontal(|ui| {
                    let (icon_rect, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                    let color = match state {
                        State::Done(_) => GREEN,
                        State::Failed(_) => RED,
                        State::NeedPassword { .. } => Color32::from_rgb(0xF5, 0xA6, 0x23),
                        State::Running => ACCENT,
                    };
                    ui.painter().rect_filled(icon_rect, CornerRadius::same(7), color);
                    let mark = if job.is_compress() { "↓" } else { "↑" };
                    ui.painter().text(icon_rect.center(), Align2::CENTER_CENTER, mark, bold(15.0), Color32::WHITE);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(RichText::new(job.file_name()).font(bold(13.5)));
                        let (line, color) = match &state {
                            State::Running => {
                                let current = job.progress.current.lock().map(|c| c.clone()).unwrap_or_default();
                                let verb = if job.is_compress() { "압축하는 중" } else { "푸는 중" };
                                (format!("{verb} · {current}"), pal.sub)
                            }
                            State::Done(p) => (
                                format!("완료 · {}", p.file_name().unwrap_or_default().to_string_lossy()),
                                GREEN,
                            ),
                            State::Failed(m) => (m.clone(), RED),
                            State::NeedPassword { wrong: true } => ("비밀번호가 맞지 않아요. 다시 입력하세요".into(), RED),
                            State::NeedPassword { wrong: false } => ("비밀번호가 걸려 있어요. 입력하세요".into(), pal.sub),
                        };
                        ui.add(egui::Label::new(RichText::new(line).size(12.0).color(color)).truncate());
                    });
                });
                match &state {
                    State::Running => {
                        ui.horizontal(|ui| {
                            let w = ui.available_width() - 50.0;
                            progress_bar(ui, pal, job.progress.fraction(), w);
                            if ui.add(egui::Button::new(RichText::new("취소").size(12.0)).frame(false)).clicked() {
                                job.progress.cancel.store(true, Ordering::Relaxed);
                            }
                        });
                    }
                    State::Done(p) => {
                        if secondary_button(ui, pal, "Finder에서 보기").clicked() {
                            platform::reveal_in_finder(p);
                        }
                    }
                    State::NeedPassword { .. } => {
                        ui.horizontal(|ui| {
                            let edit = ui.add(
                                egui::TextEdit::singleline(&mut job.password_input)
                                    .password(true)
                                    .hint_text("비밀번호")
                                    .desired_width(ui.available_width() - 80.0),
                            );
                            let go = primary_button(ui, "풀기").clicked()
                                || (edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                            if go && !job.password_input.is_empty() {
                                retry = Some((index, job.password_input.clone()));
                            }
                        });
                    }
                    State::Failed(_) => {}
                }
            });
            ui.add_space(6.0);
        }
        if let Some((index, pw)) = retry {
            let work = self.jobs[index].work.clone();
            let c = ctx.clone();
            self.jobs[index] = jobs::spawn(work, self.settings.clone(), Some(pw), move || c.request_repaint());
        }
    }
}

fn register_message() -> (bool, String) {
    match services::register() {
        Ok(()) => (true, "등록했어요. Finder에서 파일을 오른쪽 클릭해 보세요".into()),
        Err(e) => (false, format!("등록하지 못했어요: {e}")),
    }
}
