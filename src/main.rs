//! 뚝딱 압축 (`dduk-zip`): macOS archive utility producing Windows-safe filenames.
//!
//! Usage:
//!   dduk-zip                                          Open GUI window
//!   dduk-zip --compress <files...>                    Headless compression (Quick Action)
//!   dduk-zip --extract <files...>                     Headless extraction (Quick Action)
//!   dduk-zip --screenshot <out.png> [--tab <name>]    Capture a window screenshot and exit
//!   dduk-zip --make-icon <out.png>                    Render 1024 px PNG app icon

mod archive;
mod jobs;
mod platform;
mod settings;
mod ui;

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut screenshot: Option<PathBuf> = None;
    let mut initial_tab = ui::Tab::Compress;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--compress" => std::process::exit(jobs::run_headless(true, paths(&args[i + 1..]))),
            "--extract" => std::process::exit(jobs::run_headless(false, paths(&args[i + 1..]))),
            "--make-icon" => {
                let out = args.get(i + 1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("icon.png"));
                let code = match ui::icon::draw(1024).save(&out) {
                    Ok(()) => 0,
                    Err(e) => {
                        eprintln!("could not save the icon: {e}");
                        1
                    }
                };
                std::process::exit(code);
            }
            "--screenshot" => {
                let Some(p) = args.get(i + 1) else {
                    eprintln!("--screenshot requires an output file path");
                    std::process::exit(2);
                };
                screenshot = Some(PathBuf::from(p));
                i += 2;
                continue;
            }
            "--tab" => {
                let Some(name) = args.get(i + 1) else {
                    eprintln!("--tab requires one of: compress, extract, settings");
                    std::process::exit(2);
                };
                initial_tab = ui::Tab::from_arg(name).unwrap_or_else(|| {
                    eprintln!("unknown tab '{name}' (expected: compress, extract, settings)");
                    std::process::exit(2);
                });
                i += 2;
                continue;
            }
            _ => i += 1,
        }
    }

    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title(platform::APP_NAME)
        .with_inner_size([480.0, 780.0])
        .with_min_inner_size([400.0, 520.0])
        .with_drag_and_drop(true);
    let mut options = eframe::NativeOptions::default();
    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(eframe::egui::WindowLevel::AlwaysOnBottom);
        }
        #[cfg(target_os = "macos")]
        {
            options.event_loop_builder = Some(Box::new(|builder| {
                use winit::platform::macos::EventLoopBuilderExtMacOS;
                builder.with_activate_ignoring_other_apps(false);
            }));
        }
        options.run_and_return = true;
    }
    options.viewport = viewport;

    let result = eframe::run_native(
        platform::APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(cc, initial_tab, screenshot)))),
    );
    if let Err(e) = result {
        eprintln!("could not open the window: {e}");
        std::process::exit(1);
    }
}

fn paths(args: &[String]) -> Vec<PathBuf> {
    args.iter().map(PathBuf::from).collect()
}
